use std::{
    collections::BTreeSet,
    mem::take,
    sync::{Mutex, MutexGuard},
};

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State, async_runtime::spawn_blocking};
use ureq::Agent;
use uuid::Uuid;

use crate::{
    account::Accounts,
    measurements::Db,
    mhealth::{self, Entry, FOLDERS, compare_versions, to_data_point},
    nextcloud::{self, Credentials, User},
    webdav::{Error, Folder, Item, MAX_FILE, Written},
};

/// Per device, so a folder full of broken files can't keep the app from the other devices
const MAX_READS: u32 = 1000;

/// Needs ?1, the id of this phone. A row is uploaded when the server has this version of it.
const OWN_ROWS: &str =
    "SELECT m.*, u.path AS uploaded_path, u.changed_at IS m.changed_at AS uploaded
    FROM measurement m LEFT JOIN sync_upload u ON u.id = m.id WHERE m.device_id = ?1";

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
    skipped: usize,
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
        if changed == Some(true) {
            let _ = app.emit("measurements-changed", ());
        }
        if changed.is_some() {
            let _ = app.emit("sync-finished", &status);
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

impl Syncer {
    pub fn new(agent: Agent) -> Self {
        Self {
            agent,
            state: Mutex::default(),
        }
    }

    fn status(&self, db: &Mutex<Connection>) -> Result<Status, Error> {
        let last_success = db
            .lock()
            .unwrap()
            .query_row("SELECT last_success FROM sync_state", [], |row| row.get(0))
            .optional()?
            .flatten();
        let state = self.state.lock().unwrap();
        Ok(Status {
            running: state.running,
            last_success,
            last_error: state.last_error,
            skipped: state.skipped,
        })
    }

    /// Whether it changed local data, None when a sync was already running
    fn run(
        &self,
        db: &Mutex<Connection>,
        account: impl Fn() -> Result<(Credentials, User), nextcloud::Error>,
    ) -> Option<bool> {
        {
            let mut state = self.state.lock().unwrap();
            if state.running {
                state.again = true;
                return None;
            }
            state.running = true;
        }
        let mut changed = false;
        loop {
            let result = self.round(db, &account, &mut changed);
            let mut state = self.state.lock().unwrap();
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
        changed: &mut bool,
    ) -> Result<(), Error> {
        let (credentials, user) = account()?;
        let device = db
            .lock()
            .unwrap()
            .query_row("SELECT id FROM device", [], |row| row.get(0))?;
        let mut round = Round {
            db,
            server: Folder::new(&self.agent, &credentials, &user),
            account: format!("{} {}", credentials.server, user.id),
            device,
            reads: 0,
            skipped: 0,
            changed,
        };
        round.read()?;
        let uploaded = round.upload();
        self.state.lock().unwrap().skipped = round.skipped;
        uploaded?;
        db.lock().unwrap().execute(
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
    skipped: usize,
    changed: &'a mut bool,
}

struct OwnRow {
    entry: Entry,
    uploaded: bool,
    uploaded_path: Option<String>,
}

impl OwnRow {
    fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(Self {
            entry: Entry::from_row(row)?,
            uploaded: row.get("uploaded")?,
            uploaded_path: row.get("uploaded_path")?,
        })
    }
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
             DELETE FROM sync_upload;
             UPDATE measurement SET device_id = (SELECT id FROM device);",
        )?;
        tx.execute(
            "INSERT INTO sync_state (account) VALUES (?1)",
            [&self.account],
        )?;
        Ok(tx.commit()?)
    }

    /// True when everything in it was read, so it can be skipped until its ETag changes.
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
                Ok(true) => save_known(&self.db(), &path, item.etag.as_deref(), item.size)?,
                Ok(false) => {
                    complete = false;
                    self.skipped += usize::from(is_file);
                }
                Err(error) if error.stops_sync() => return Err(error),
                Err(_) => {
                    complete = false;
                    self.skipped += 1;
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

    /// False when it is too large, broken or has a broken entry. The good entries still count.
    fn read_file(&mut self, path: &str, item: &Item) -> Result<bool, Error> {
        let file = if item.size > MAX_FILE {
            None
        } else {
            self.server.read(path)?
        };
        let entries = file.and_then(|file| mhealth::read_file(&file).ok());
        let complete = entries
            .as_ref()
            .is_some_and(|entries| entries.iter().all(Result::is_ok));

        let mut db = self.db();
        let tx = db.transaction()?;
        let mut changed = false;
        for entry in entries.into_iter().flatten().flatten() {
            changed |= merge(&tx, &entry)?;
        }
        if complete {
            save_known(&tx, path, item.etag.as_deref(), item.size)?;
        } else {
            // Makes this phone write a broken file of its own again
            tx.execute(
                "UPDATE sync_upload SET changed_at = '' WHERE path = ?1",
                [path],
            )?;
        }
        tx.commit()?;
        drop(db);
        *self.changed |= changed;
        Ok(complete)
    }

    fn upload(&mut self) -> Result<(), Error> {
        let paths: BTreeSet<String> = self
            .db()
            .prepare(&format!("{OWN_ROWS} AND u.changed_at IS NOT m.changed_at"))?
            .query_map([&self.device], Entry::from_row)?
            .map(|entry| Ok(join(&self.device, &entry?.file())))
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
            let found = rows.len();
            let (points, rows): (Vec<_>, Vec<_>) = rows
                .into_iter()
                .filter_map(|row| Some((to_data_point(&row.entry).ok()?, row)))
                .unzip();
            let file = serde_json::to_vec(&points).map_err(|_| Error::Storage)?;
            match self.server.write(path, etag.as_deref(), &file)? {
                Written::Saved(etag) => {
                    self.skipped += found - rows.len();
                    return self.save_upload(path, etag.as_deref(), file.len() as u64, &rows);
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
        let mut rows: Vec<OwnRow> = self
            .db()
            .prepare(&format!(
                "{OWN_ROWS} AND (instr(?2, substr(m.measured_at, 1, 7)) OR u.path = ?2)
                 ORDER BY m.measured_at, m.id"
            ))?
            .query_map([&self.device, path], OwnRow::from_row)?
            .collect::<rusqlite::Result<_>>()?;
        rows.retain(|row| {
            join(&self.device, &row.entry.file()) == path
                || (!row.uploaded && row.uploaded_path.as_deref() == Some(path))
        });
        Ok(rows)
    }

    fn save_upload(
        &self,
        path: &str,
        etag: Option<&str>,
        size: u64,
        rows: &[OwnRow],
    ) -> Result<(), Error> {
        let mut db = self.db();
        let tx = db.transaction()?;
        save_known(&tx, path, etag, size)?;
        for OwnRow { entry, .. } in rows {
            if join(&self.device, &entry.file()) == path {
                tx.execute(
                    "INSERT OR REPLACE INTO sync_upload (id, changed_at, path) VALUES (?1, ?2, ?3)",
                    [&entry.id, &entry.changed_at, path],
                )?;
            }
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
        self.db.lock().unwrap()
    }
}

/// Names come from the server, so only the ones this app makes are used in a request.
fn is_ours(folder: &str, name: &str) -> bool {
    match folder.split('/').filter(|part| !part.is_empty()).count() {
        0 => Uuid::parse_str(name).is_ok_and(|id| id.to_string().eq_ignore_ascii_case(name)),
        1 => FOLDERS.contains(&name),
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

fn save_known(db: &Connection, path: &str, etag: Option<&str>, size: u64) -> rusqlite::Result<()> {
    match etag {
        Some(etag) => db.execute(
            "INSERT OR REPLACE INTO sync_remote (path, etag, size) VALUES (?1, ?2, ?3)",
            params![path, etag, size as i64],
        ),
        None => db.execute("DELETE FROM sync_remote WHERE path = ?1", [path]),
    }?;
    Ok(())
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
