use std::{
    collections::BTreeSet,
    mem::take,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Mutex, MutexGuard, PoisonError},
};

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State, async_runtime::spawn_blocking};
use ureq::Agent;
use uuid::Uuid;

use crate::{
    account::Accounts,
    db::lock,
    measurements::{self, Db},
    mhealth::{self, Entry, compare_versions, to_data_point},
    nextcloud::{self, Credentials, User},
    plan::check_slug,
    records::{KINDS, Kind, Record},
    webdav::{Error, Folder, Item, MAX_FILE, Written},
    workouts,
};

/// Next to the ones for measurements. After adding a folder or accepting more in a file, empty
/// sync_remote in a migration, or what is already known is not read again.
const FOLDERS: [&str; 3] = ["plans", "workouts", "settings"];

/// Per device, so a folder full of broken files can't keep the app from the other devices
const MAX_READS: u32 = 1000;

/// Every row this phone writes and the file it belongs in. Needs ?1, the id of this phone. The
/// server has it in uploaded_path, and in this version when uploaded is true.
const OWN_ROWS: &str = "SELECT tbl, row, key, ?1 || '/' || file AS path, own.changed_at,
        u.path AS uploaded_path, u.changed_at IS own.changed_at AS uploaded
    FROM (
        SELECT 'measurement' AS tbl, rowid AS row, id AS key, device_id, changed_at,
            CASE metric WHEN 'weight' THEN 'body-weight' WHEN 'body_fat' THEN 'body-fat-percentage'
            ELSE 'body-circumference' END || '/' || substr(measured_at, 1, 7) || '.json' AS file
        FROM measurement
        UNION ALL SELECT 'plan', rowid, 'plan ' || id, device_id, changed_at,
            'plans/' || id || '.json' FROM plan
        UNION ALL SELECT 'plan_round', rowid, id, device_id, changed_at,
            'workouts/' || substr(created_at, 1, 7) || '.json' FROM plan_round
        UNION ALL SELECT 'logged_set', rowid, id, device_id, changed_at,
            'workouts/' || substr(done_at, 1, 7) || '.json' FROM logged_set
        UNION ALL SELECT 'finished_workout', rowid, id, device_id, changed_at,
            'workouts/' || substr(created_at, 1, 7) || '.json' FROM finished_workout
        UNION ALL SELECT 'workout_change', rowid,
            format('change %s %d %d %d', round_id, week, day, item), device_id, changed_at,
            'workouts/' || substr(created_at, 1, 7) || '.json' FROM workout_change
        UNION ALL SELECT 'exercise_settings', rowid, 'exercise ' || exercise, device_id, changed_at,
            'settings/current.json' FROM exercise_settings
        UNION ALL SELECT 'goal', rowid, id, device_id, changed_at,
            'settings/current.json' FROM goal
    ) own LEFT JOIN sync_upload u ON u.id = own.key WHERE own.device_id = ?1";

/// The events that tell the screens what to load again
type Changes = BTreeSet<&'static str>;

pub struct Syncer {
    agent: Agent,
    state: Mutex<Progress>,
}

#[derive(Default)]
struct Progress {
    running: bool,
    /// Asked for while running, so it runs once more to include the latest changes
    again: bool,
    last_error: Option<Error>,
    /// Files that could not be read in the last sync. The broken ones are in sync_remote.
    unreadable: usize,
    /// Of the last sync, empty when there was none on this phone. None before the first sync.
    account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    running: bool,
    last_success: Option<String>,
    last_error: Option<Error>,
    skipped: usize,
}

#[tauri::command]
pub async fn sync_now(app: AppHandle) -> Result<Status, Error> {
    spawn_blocking(move || {
        let (syncer, db) = (app.state::<Syncer>(), app.state::<Mutex<Connection>>());
        let changed = syncer.run(&db, || app.state::<Accounts>().credentials());
        let status = syncer.status(&db)?;
        for event in changed.unwrap_or_default() {
            let _ = app.emit(event, ());
        }
        Ok(status)
    })
    .await
    .unwrap_or(Err(Error::Storage))
}

#[tauri::command(async)]
pub fn sync_status(syncer: State<Syncer>, db: Db) -> Result<Status, Error> {
    syncer.status(&db)
}

/// The account that this phone synced with before, when that is another one than now and there is
/// data on this phone. A sync uploads all of it to the account of now, so ask first.
#[tauri::command(async)]
pub fn other_account(accounts: State<Accounts>, db: Db) -> Result<Option<OtherAccount>, Error> {
    let (credentials, user) = accounts.credentials()?;
    Ok(find_other_account(&lock(&db), &credentials, &user)?)
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OtherAccount {
    server: String,
    user_id: String,
}

fn find_other_account(
    db: &Connection,
    credentials: &Credentials,
    user: &User,
) -> rusqlite::Result<Option<OtherAccount>> {
    let has_rows: Vec<_> = tables()
        .map(|table| format!("EXISTS (SELECT 1 FROM {table} WHERE NOT deleted)"))
        .collect();
    let other: Option<String> = db
        .query_row(
            &format!(
                "SELECT account FROM sync_state WHERE account != ?1 AND ({})",
                has_rows.join(" OR ")
            ),
            [account_name(credentials, user)],
            |row| row.get(0),
        )
        .optional()?;
    Ok(other.as_deref().and_then(|account| {
        let (server, user_id) = account.split_once(' ')?;
        Some(OtherAccount {
            server: server.into(),
            user_id: user_id.into(),
        })
    }))
}

fn account_name(credentials: &Credentials, user: &User) -> String {
    format!("{} {}", credentials.server, user.id)
}

/// Every table that is synced
fn tables() -> impl Iterator<Item = &'static str> {
    KINDS.iter().map(|kind| kind.table).chain(["measurement"])
}

impl Syncer {
    pub fn new(agent: Agent) -> Self {
        Self {
            agent,
            state: Mutex::default(),
        }
    }

    fn status(&self, db: &Mutex<Connection>) -> Result<Status, Error> {
        let account = self.state().account.clone();
        // Without a row for this account nothing was synced with it yet.
        let (last_success, broken) = lock(db)
            .query_row(
                "SELECT last_success, (SELECT count(*) FROM sync_remote WHERE broken)
                 FROM sync_state WHERE ?1 IS NULL OR account = ?1",
                [account],
                |row| Ok((row.get(0)?, row.get::<_, u32>(1)?)),
            )
            .optional()?
            .unwrap_or_default();
        let state = self.state();
        Ok(Status {
            running: state.running,
            last_success,
            last_error: state.last_error,
            skipped: state.unreadable + broken as usize,
        })
    }

    fn state(&self) -> MutexGuard<'_, Progress> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What it changed on this phone, None when a sync was already running
    fn run(
        &self,
        db: &Mutex<Connection>,
        account: impl Fn() -> Result<(Credentials, User), nextcloud::Error>,
    ) -> Option<Changes> {
        {
            let mut state = self.state();
            if state.running {
                state.again = true;
                return None;
            }
            state.running = true;
        }
        let mut changed = Changes::new();
        loop {
            // Only for debug builds. Without it `running` would stay on after a panic, and no sync
            // would start again. A panic in a release build ends the app.
            let round = AssertUnwindSafe(|| self.round(db, &account, &mut changed));
            let result = catch_unwind(round).unwrap_or(Err(Error::Storage));
            let mut state = self.state();
            state.last_error = result.err();
            if !take(&mut state.again) {
                state.running = false;
                return Some(changed);
            }
        }
    }

    fn round(
        &self,
        db: &Mutex<Connection>,
        account: impl Fn() -> Result<(Credentials, User), nextcloud::Error>,
        changed: &mut Changes,
    ) -> Result<(), Error> {
        {
            let mut state = self.state();
            state.unreadable = 0;
            state.account = Some(String::new());
        }
        let (credentials, user) = account()?;
        let account = account_name(&credentials, &user);
        self.state().account = Some(account.clone());
        let device = lock(db).query_row("SELECT id FROM device", [], |row| row.get(0))?;
        let mut round = Round {
            db,
            server: Folder::new(&self.agent, &credentials, &user),
            account,
            device,
            reads: 0,
            unreadable: 0,
            changed,
        };
        let read = round.read();
        self.state().unreadable = round.unreadable;
        read?;
        round.upload()?;
        lock(db).execute(
            "UPDATE sync_state SET last_success = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
            [],
        )?;
        Ok(())
    }
}

/// Never holds the database lock during a request
struct Round<'a> {
    db: &'a Mutex<Connection>,
    server: Folder<'a>,
    account: String,
    device: String,
    reads: u32,
    unreadable: usize,
    changed: &'a mut Changes,
}

/// One row to upload
struct OwnRow {
    key: String,
    changed_at: String,
    /// False when it belongs in another file by now
    in_place: bool,
    point: Value,
}

impl Round<'_> {
    fn read(&mut self) -> Result<(), Error> {
        let account: Option<String> = self
            .db()
            .query_row("SELECT account FROM sync_state", [], |row| row.get(0))
            .optional()?;
        if account.as_ref() != Some(&self.account) {
            self.start_over()?;
        }
        self.read_folder("")?;
        Ok(())
    }

    /// For another account, or when the whole folder is gone. What other phones entered is only
    /// uploaded by them, so this phone takes over everything it knows.
    fn start_over(&self) -> Result<(), Error> {
        let mut db = self.db();
        let tx = db.transaction()?;
        tx.execute_batch(
            "DELETE FROM sync_state;
             DELETE FROM sync_remote;
             DELETE FROM sync_upload;",
        )?;
        for table in tables() {
            let take_over = format!("UPDATE {table} SET device_id = (SELECT id FROM device)");
            tx.execute(&take_over, [])?;
        }
        tx.execute(
            "INSERT INTO sync_state (account) VALUES (?1)",
            [&self.account],
        )?;
        Ok(tx.commit()?)
    }

    /// True when nothing in it has to be tried again, so it can be skipped until its ETag changes.
    /// Nextcloud changes the ETag of a folder with everything below it.
    fn read_folder(&mut self, folder: &str) -> Result<bool, Error> {
        let Some(mut items) = self.server.list(folder)? else {
            if folder.is_empty() {
                self.start_over()?;
            }
            return Ok(false);
        };
        items.retain(|item| is_ours(folder, &item.name));
        self.forget_missing(folder, &items)?;
        let mut complete = true;
        for item in items {
            if folder.is_empty() {
                self.reads = 0;
            }
            let path = join(folder, &item.name);
            // shortcut: Nextcloud repeats the ETag of a file within a second, so a second change with
            // an equal size can be missed, compare checksums when phones sync all the time
            if item.etag.is_some() && self.known(&path)? == (item.etag.clone(), item.size) {
                continue;
            }
            let is_file = path.ends_with(".json");
            let result = if self.reads == MAX_READS {
                Err(Error::Server)
            } else if is_file {
                self.read_file(&path, &item)
            } else {
                self.read_folder(&path)
            };
            self.reads = (self.reads + 1).min(MAX_READS);
            match result {
                Ok(true) if is_file => {}
                Ok(true) => save_known(&self.db(), &path, &item, false)?,
                Ok(false) => complete = false,
                Err(error) if error.stops_sync() => return Err(error),
                Err(_) => {
                    complete = false;
                    self.unreadable += 1;
                }
            }
        }
        Ok(complete)
    }

    /// A file of this phone that is gone from the server has to be uploaded again.
    fn forget_missing(&self, folder: &str, items: &[Item]) -> Result<(), Error> {
        let db = self.db();
        let paths: Vec<String> = db
            .prepare("SELECT path FROM sync_upload UNION SELECT path FROM sync_remote")?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for path in paths {
            let below = match folder {
                "" => Some(path.as_str()),
                _ => path
                    .strip_prefix(folder)
                    .and_then(|rest| rest.strip_prefix('/')),
            };
            let name = below.and_then(|below| below.split('/').next());
            if name.is_some_and(|name| items.iter().all(|item| item.name != name)) {
                db.execute("DELETE FROM sync_upload WHERE path = ?1", [&path])?;
                db.execute("DELETE FROM sync_remote WHERE path = ?1", [&path])?;
            }
        }
        Ok(())
    }

    /// A file that is too large, broken or has a broken entry is not read again until it changes.
    /// Its good entries still count. False when the server gives no ETag to remember.
    fn read_file(&mut self, path: &str, item: &Item) -> Result<bool, Error> {
        let file = if item.size > MAX_FILE {
            None
        } else {
            self.server.read(path)?
        };
        let points = file.as_deref().map(mhealth::read_file);

        let mut db = lock(self.db);
        let tx = db.transaction()?;
        let mut changed = Changes::new();
        let mut broken = true;
        if let Some(Ok(points)) = points {
            broken = false;
            for point in points {
                match point.and_then(|point| Parsed::from_data_point(&point)) {
                    Ok(parsed) => changed.extend(parsed.merge(&tx)?),
                    Err(_) => broken = true,
                }
            }
        }
        if changed.contains(WORKOUTS) {
            workouts::restore_trained_plans(&tx)?;
        }
        save_known(&tx, path, item, broken)?;
        if broken {
            // Makes this phone write a broken file of its own again
            tx.execute(
                "UPDATE sync_upload SET changed_at = '' WHERE path = ?1",
                [path],
            )?;
        }
        tx.commit()?;
        drop(db);
        self.changed.append(&mut changed);
        Ok(item.etag.is_some())
    }

    fn upload(&mut self) -> Result<(), Error> {
        let paths: BTreeSet<String> = self
            .db()
            .prepare(&format!(
                "SELECT DISTINCT path FROM ({OWN_ROWS}) WHERE NOT uploaded"
            ))?
            .query_map([&self.device], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut result = Ok(());
        for path in paths {
            match self.upload_file(&path) {
                Err(error) if error.stops_sync() => return Err(error),
                Err(error) => result = Err(error),
                Ok(()) => {}
            }
        }
        result
    }

    fn upload_file(&mut self, path: &str) -> Result<(), Error> {
        let (mut etag, _) = self.known(path)?;
        for _ in 0..3 {
            let rows = self.rows_for(path)?;
            let points: Vec<_> = rows.iter().map(|row| &row.point).collect();
            let file = serde_json::to_vec(&points).map_err(|_| Error::Storage)?;
            match self.server.write(path, etag.as_deref(), &file)? {
                Written::Saved(etag) => {
                    let item = Item {
                        name: path.into(),
                        etag,
                        size: file.len() as u64,
                    };
                    return self.save_upload(path, &item, &rows);
                }
                Written::Changed => {}
            }
            // Read what is there before replacing it: this phone may have been restored from a
            // backup, or it missed the answer to an earlier upload.
            let name = path.rsplit('/').next();
            let items = self.server.list(path)?.unwrap_or_default();
            let item = items.into_iter().find(|item| Some(&*item.name) == name);
            if let Some(item) = &item {
                self.read_file(path, item)?;
            }
            etag = item.and_then(|item| item.etag);
        }
        Err(Error::Server)
    }

    /// The entries of this file, and those that moved to another month but are not uploaded there
    /// yet. Without them the server would have no copy when the upload stops in between.
    fn rows_for(&self, path: &str) -> Result<Vec<OwnRow>, Error> {
        let db = self.db();
        let mut query = db.prepare(&format!(
            "SELECT * FROM ({OWN_ROWS})
             WHERE path = ?2 OR (uploaded_path = ?2 AND NOT uploaded) ORDER BY tbl, row"
        ))?;
        let mut found = query.query([&self.device, path])?;
        let mut rows = Vec::new();
        while let Some(row) = found.next()? {
            let table: String = row.get("tbl")?;
            let point = db.query_row(
                &format!("SELECT * FROM {table} WHERE rowid = ?1"),
                [row.get::<_, i64>("row")?],
                |row| {
                    Ok(match KINDS.iter().find(|kind| kind.table == table) {
                        Some(kind) => kind.read_row(row).map(|record| kind.to_data_point(record)),
                        None => to_data_point(&Entry::from_row(row)?),
                    })
                },
            )?;
            rows.push(OwnRow {
                key: row.get("key")?,
                changed_at: row.get("changed_at")?,
                in_place: row.get::<_, String>("path")? == path,
                // The app checks every row before it stores it.
                point: point.map_err(|_| Error::Storage)?,
            });
        }
        Ok(rows)
    }

    fn save_upload(&self, path: &str, item: &Item, rows: &[OwnRow]) -> Result<(), Error> {
        let mut db = self.db();
        let tx = db.transaction()?;
        save_known(&tx, path, item, false)?;
        for row in rows.iter().filter(|row| row.in_place) {
            tx.execute(
                "INSERT OR REPLACE INTO sync_upload (id, changed_at, path) VALUES (?1, ?2, ?3)",
                [&row.key, &row.changed_at, path],
            )?;
        }
        Ok(tx.commit()?)
    }

    /// The ETag and size of the version that was read or written last
    fn known(&self, path: &str) -> Result<(Option<String>, u64), Error> {
        let query = "SELECT etag, size FROM sync_remote WHERE path = ?1";
        let known = self
            .db()
            .query_row(query, [path], |row| {
                Ok((row.get(0)?, row.get::<_, i64>(1)? as u64))
            })
            .optional()?;
        Ok(known.unwrap_or_default())
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        lock(self.db)
    }
}

/// Names come from the server, so only the ones this app makes are used in a request.
fn is_ours(folder: &str, name: &str) -> bool {
    match folder.split('/').filter(|part| !part.is_empty()).count() {
        0 => Uuid::parse_str(name).is_ok_and(|id| id.to_string().eq_ignore_ascii_case(name)),
        1 => FOLDERS.contains(&name) || mhealth::FOLDERS.contains(&name),
        _ if folder.ends_with("/settings") => name == "current.json",
        _ if folder.ends_with("/plans") => name
            .strip_suffix(".json")
            .is_some_and(|id| check_slug(id).is_ok()),
        _ => {
            let digits = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
            name.strip_suffix(".json")
                .and_then(|date| date.split_once('-'))
                .is_some_and(|(year, month)| {
                    year.len() == 4
                        && digits(year)
                        && ("01"..="12").contains(&month)
                        && month.len() == 2
                        && digits(month)
                })
        }
    }
}

fn join(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.into()
    } else {
        format!("{folder}/{name}")
    }
}

fn save_known(db: &Connection, path: &str, item: &Item, broken: bool) -> rusqlite::Result<()> {
    match &item.etag {
        Some(etag) => db.execute(
            "INSERT OR REPLACE INTO sync_remote (path, etag, size, broken) VALUES (?1, ?2, ?3, ?4)",
            params![path, etag, item.size as i64, broken],
        ),
        None => db.execute("DELETE FROM sync_remote WHERE path = ?1", [path]),
    }?;
    Ok(())
}

const MEASUREMENTS: &str = "measurements-changed";
const WORKOUTS: &str = "workouts-changed";
const GOAL: &str = "goal-changed";

enum Parsed {
    Measurement(Entry),
    Other(&'static Kind, Record),
}

impl Parsed {
    fn from_data_point(point: &Value) -> measurements::Result<Self> {
        Ok(match Kind::of(point) {
            Some(kind) => Self::Other(kind, kind.read_point(point)?),
            None => Self::Measurement(mhealth::from_data_point(point)?),
        })
    }

    /// What it changed, None when the local version is as new
    fn merge(&self, db: &Connection) -> Result<Option<&'static str>, Error> {
        let (changed, event) = match self {
            Self::Measurement(entry) => (merge(db, entry)?, MEASUREMENTS),
            Self::Other(kind, record) => (
                kind.merge(db, record).map_err(|_| Error::Storage)?,
                if kind.table == "goal" { GOAL } else { WORKOUTS },
            ),
        };
        Ok(changed.then_some(event))
    }
}

/// Whether the entry won from the local version
fn merge(db: &Connection, entry: &Entry) -> rusqlite::Result<bool> {
    let local = db
        .query_row(
            "SELECT * FROM measurement WHERE id = ?1",
            [&entry.id],
            Entry::from_row,
        )
        .optional()?;
    if local.is_some_and(|local| compare_versions(entry, &local).is_le()) {
        return Ok(false);
    }
    db.execute(
        "INSERT OR REPLACE INTO measurement
         (id, metric, value, measured_at, created_at, changed_at, deleted, device_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            entry.id,
            entry.metric,
            entry.value,
            entry.measured_at,
            entry.created_at,
            entry.changed_at,
            entry.deleted,
            entry.device_id
        ],
    )?;
    Ok(true)
}

#[cfg(test)]
mod tests;
