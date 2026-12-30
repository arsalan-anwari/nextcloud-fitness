use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Write,
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use base64::prelude::{BASE64_STANDARD, Engine};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager, State, Url, async_runtime::spawn_blocking};
use ureq::Agent;
use uuid::Uuid;

use crate::{
    db::lock,
    measurements::{self, Db},
    plan::{Asset, Level, Plan, check_length, check_range, check_slug},
    records, workouts,
};

const REPO: &str = "https://huggingface.co/datasets/arsalan-anwari/fitness-plans/resolve/main/";
const CATALOG: &str = "catalog.json";
const EXERCISES: &str = "exercises.json";
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const MAX_JSON: u64 = 1024 * 1024;
const MAX_ASSETS: usize = 200;
const MAX_ASSETS_SIZE: u64 = 50 * 1024 * 1024;
const MAX_REDIRECTS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Error {
    /// No connection, or it broke
    Offline,
    /// The file is not there, the server has a problem or it sent us to another host
    Server,
    /// Breaks the plan format or a limit, has a wrong hash, or is not what the catalog says
    Invalid,
    /// The plan is being followed, so it can't be updated now
    Following,
    /// The database or files on this phone
    Storage,
}

impl From<rusqlite::Error> for Error {
    fn from(_: rusqlite::Error) -> Self {
        Self::Storage
    }
}

impl From<std::io::Error> for Error {
    fn from(_: std::io::Error) -> Self {
        Self::Storage
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Summary {
    id: String,
    version: u32,
    title: String,
    summary: String,
    level: Level,
    weeks: u32,
    days_per_week: u32,
    #[serde(skip_serializing)]
    path: String,
}

#[derive(Debug, Serialize)]
pub struct LibraryPlan {
    #[serde(flatten)]
    summary: Summary,
    installed: Option<Installed>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Installed {
    version: u32,
    edited: bool,
    following: bool,
}

#[derive(Debug, Serialize)]
pub struct Overview {
    plans: Vec<LibraryPlan>,
    /// Why the catalog could not be refreshed. The plans are then from the last time it worked.
    error: Option<Error>,
}

/// What can change about an exercise without a new version of the app
#[derive(Debug, Deserialize, Serialize)]
pub struct ExerciseUpdate {
    id: String,
    description: Option<String>,
    steps: Option<Vec<String>>,
    mistakes: Option<Vec<String>>,
    youtube_id: Option<String>,
    youtube_channel: Option<String>,
}

/// The public plans on Hugging Face, with the drawings of the installed ones
pub struct Library {
    agent: Agent,
    base: Url,
    dir: PathBuf,
    /// Held during a download, so two never write the same file
    busy: Mutex<()>,
    /// Hashes the server does not have (any more). Not asked again until the app restarts.
    unavailable: Mutex<HashSet<String>>,
}

#[tauri::command]
pub async fn get_library(app: AppHandle, refresh: bool) -> Result<Overview, Error> {
    blocking(app, move |library, db| library.overview(db, refresh)).await
}

#[tauri::command]
pub async fn get_exercises(app: AppHandle, refresh: bool) -> Result<Vec<ExerciseUpdate>, Error> {
    blocking(app, move |library, _| {
        if refresh {
            library.refresh_exercises()?;
        }
        Ok(library.exercises())
    })
    .await
}

#[tauri::command]
pub async fn preview_plan(app: AppHandle, id: String) -> Result<Plan, Error> {
    blocking(app, move |library, _| {
        let mut plan = library.plan(&library.find(&id)?)?;
        plan.fill();
        Ok(plan)
    })
    .await
}

#[tauri::command]
pub async fn install_plan(app: AppHandle, id: String) -> Result<(), Error> {
    blocking(app, move |library, db| library.install(db, &id)).await
}

#[tauri::command]
pub async fn fetch_drawings(app: AppHandle) -> Result<bool, Error> {
    blocking(app, |library, db| library.fetch_drawings(db)).await
}

#[tauri::command(async)]
pub fn get_drawing(library: State<Library>, db: Db, plan: &str, exercise: &str) -> Vec<String> {
    library.drawing(&db, plan, exercise).unwrap_or_default()
}

async fn blocking<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(&Library, &Mutex<Connection>) -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    spawn_blocking(move || work(&app.state::<Library>(), &app.state::<Mutex<Connection>>()))
        .await
        .unwrap_or(Err(Error::Storage))
}

/// The user's own plans have a UUID as id
pub fn is_library(id: &str) -> bool {
    Uuid::parse_str(id).is_err()
}

impl Library {
    /// Also removes drawings that no plan uses, such as those of an interrupted download
    pub fn new(dir: PathBuf, db: &Connection) -> Self {
        let library = Self {
            agent: Agent::config_builder()
                .https_only(!cfg!(test))
                // Followed in download, which checks the host
                .max_redirects(0)
                .http_status_as_error(false)
                .timeout_global(Some(Duration::from_secs(60)))
                .user_agent("nextcloud-fitness")
                .build()
                .new_agent(),
            base: Url::parse(REPO).expect("a valid address"),
            dir,
            busy: Mutex::default(),
            unavailable: Mutex::default(),
        };
        // The app works with files left over, and the next start tries it again.
        let _ = library.clean(db);
        library
    }

    fn clean(&self, db: &Connection) -> Result<(), Error> {
        // A sync with a phone that was offline for a while can bring a deleted plan back.
        let used = db
            .prepare(
                "SELECT asset.value ->> 'sha256' FROM plan, json_each(plan.body, '$.assets') asset
                 WHERE NOT deleted OR changed_at > strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-30 days')",
            )?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<HashSet<String>>>()?;
        for file in fs::read_dir(self.dir.join("assets"))? {
            let path = file?.path();
            let hash = path.file_stem().and_then(|name| name.to_str());
            let is_part = path
                .extension()
                .is_some_and(|extension| extension == "part");
            if is_part || !hash.is_some_and(|hash| used.contains(hash)) {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }

    /// Downloads a file of the dataset. Check the path first when it comes from the server.
    pub fn download(&self, path: &str, limit: u64) -> Result<Vec<u8>, Error> {
        let mut url = self.base.join(path).map_err(|_| Error::Invalid)?;
        for _ in 0..=MAX_REDIRECTS {
            if !self.allows(&url) {
                return Err(Error::Server);
            }
            let response = self.agent.get(url.as_str()).call();
            let mut response = response.map_err(|_| Error::Offline)?;
            match response.status().as_u16() {
                200 => {
                    let body = response.body_mut().with_config().limit(limit);
                    return body.read_to_vec().map_err(|error| match error {
                        ureq::Error::BodyExceedsLimit(_) => Error::Invalid,
                        _ => Error::Offline,
                    });
                }
                301 | 302 | 303 | 307 | 308 => {
                    let location = response.headers().get("Location");
                    url = location
                        .and_then(|location| url.join(location.to_str().ok()?).ok())
                        .ok_or(Error::Server)?;
                }
                _ => return Err(Error::Server),
            }
        }
        Err(Error::Server)
    }

    /// Hugging Face sends large files from its own CDN, such as us.aws.cdn.hf.co.
    fn allows(&self, url: &Url) -> bool {
        let is_cdn = |host: &str| host.ends_with(".hf.co");
        url.origin() == self.base.origin()
            || (url.scheme() == "https"
                && url.port().is_none()
                && url.host_str().is_some_and(is_cdn))
    }

    /// The old version or the new one stays, also when the phone turns off halfway.
    pub fn save(&self, name: &str, file: &[u8]) -> Result<(), Error> {
        let path = self.dir.join(name);
        fs::create_dir_all(path.parent().unwrap_or(&self.dir))?;
        let part = path.with_added_extension("part");
        let _ = fs::remove_file(&part);
        let mut target = fs::File::create_new(&part)?;
        target.write_all(file)?;
        target.sync_all()?;
        Ok(fs::rename(part, path)?)
    }

    fn overview(&self, db: &Mutex<Connection>, refresh: bool) -> Result<Overview, Error> {
        let error = if refresh { self.refresh().err() } else { None };
        let summaries = self.catalog();
        let db = lock(db);
        let mut plans = Vec::new();
        for summary in summaries {
            let installed = installed(&db, &summary.id)?;
            plans.push(LibraryPlan { summary, installed });
        }
        Ok(Overview { plans, error })
    }

    fn refresh(&self) -> Result<(), Error> {
        let _busy = self.busy();
        let file = self.download(CATALOG, MAX_JSON)?;
        parse_catalog(&file)?;
        self.save(CATALOG, &file)
    }

    /// The last good one, empty before the first download
    fn catalog(&self) -> Vec<Summary> {
        fs::read(self.dir.join(CATALOG))
            .ok()
            .and_then(|file| parse_catalog(&file).ok())
            .unwrap_or_default()
    }

    /// Asks the server at most once a day
    fn refresh_exercises(&self) -> Result<(), Error> {
        let saved = fs::metadata(self.dir.join(EXERCISES)).and_then(|file| file.modified());
        let age = saved.ok().and_then(|time| time.elapsed().ok());
        if age.is_some_and(|age| age < DAY) {
            return Ok(());
        }
        let file = self.download(EXERCISES, MAX_JSON)?;
        parse_exercises(&file)?;
        let _busy = self.busy();
        self.save(EXERCISES, &file)
    }

    fn exercises(&self) -> Vec<ExerciseUpdate> {
        fs::read(self.dir.join(EXERCISES))
            .ok()
            .and_then(|file| parse_exercises(&file).ok())
            .unwrap_or_default()
    }

    fn find(&self, id: &str) -> Result<Summary, Error> {
        let mut plans = self.catalog().into_iter();
        plans.find(|plan| plan.id == id).ok_or(Error::Invalid)
    }

    fn plan(&self, summary: &Summary) -> Result<Plan, Error> {
        let file = self.download(&summary.path, MAX_JSON)?;
        let plan: Plan = serde_json::from_slice(&file).map_err(|_| Error::Invalid)?;
        let is_listed = |path: &String| plan.assets.iter().any(|asset| asset.path == *path);
        let valid = plan.check().is_ok()
            && (&plan.id, plan.version) == (&summary.id, summary.version)
            && fits(&plan)
            && plan
                .exercises
                .iter()
                .all(|own| own.frames.iter().all(is_listed));
        if valid { Ok(plan) } else { Err(Error::Invalid) }
    }

    /// Installs or updates. The plan only appears when all its drawings are there.
    fn install(&self, db: &Mutex<Connection>, id: &str) -> Result<(), Error> {
        let _busy = self.busy();
        let summary = self.find(id)?;
        if !can_install(&lock(db), &summary)? {
            return Ok(());
        }
        let plan = self.plan(&summary)?;
        for asset in &plan.assets {
            self.fetch(id, asset)?;
        }
        let mut db = lock(db);
        let tx = db.transaction()?;
        if can_install(&tx, &summary)? {
            records::install_plan(&tx, &plan).map_err(|_| Error::Storage)?;
        }
        Ok(tx.commit()?)
    }

    fn fetch(&self, plan: &str, asset: &Asset) -> Result<(), Error> {
        if self.has(asset) {
            return Ok(());
        }
        let file = self.download(&format!("plans/{plan}/{}", asset.path), asset.size.into())?;
        let hash: String = Sha256::digest(&file)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        if hash != asset.sha256 {
            return Err(Error::Invalid);
        }
        self.save(&asset_file(asset), &file)
    }

    fn has(&self, asset: &Asset) -> bool {
        fs::symlink_metadata(self.dir.join(asset_file(asset)))
            .is_ok_and(|file| file.is_file() && file.len() == u64::from(asset.size))
    }

    /// For plans that came from another phone, because a sync never has drawings. Makes no
    /// request when nothing is missing. True when there are new drawings.
    fn fetch_drawings(&self, db: &Mutex<Connection>) -> Result<bool, Error> {
        let _busy = self.busy();
        let plans: Vec<(bool, String)> = lock(db)
            .prepare("SELECT deleted, body FROM plan")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let plans: Vec<(bool, Plan)> = plans
            .into_iter()
            .filter_map(|(deleted, body)| Some((deleted, serde_json::from_str(&body).ok()?)))
            .collect();
        // A copy has the same drawings as the library plan it was made from.
        let sources: HashMap<_, _> = plans
            .iter()
            .filter(|(_, plan)| is_library(&plan.id))
            .flat_map(|(_, plan)| {
                plan.assets
                    .iter()
                    .map(|asset| (&asset.sha256, (&plan.id, asset)))
            })
            .collect();
        let mut added = false;
        let wanted = plans
            .iter()
            .filter(|(deleted, plan)| !deleted && fits(plan));
        for asset in wanted.flat_map(|(_, plan)| &plan.assets) {
            let mut unavailable = self
                .unavailable
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if self.has(asset) || unavailable.contains(&asset.sha256) {
                continue;
            }
            let Some((plan, asset)) = sources.get(&asset.sha256) else {
                continue;
            };
            match self.fetch(plan, asset) {
                Ok(()) => added = true,
                Err(Error::Server | Error::Invalid) => {
                    unavailable.insert(asset.sha256.clone());
                }
                Err(error) => return Err(error),
            }
        }
        Ok(added)
    }

    /// The frames as data URLs, for an img tag or CSS mask only: there an SVG can't run scripts or
    /// load anything. None when the plan has no drawing for it or it is not downloaded yet.
    // shortcut: whole images go through IPC, use the asset protocol when plans have large photos
    fn drawing(&self, db: &Mutex<Connection>, plan: &str, exercise: &str) -> Option<Vec<String>> {
        let plan = workouts::get(&lock(db), plan).ok()?;
        let exercise = plan.exercises.iter().find(|own| own.id == exercise)?;
        let frame = |path: &String| {
            let asset = plan.assets.iter().find(|asset| asset.path == *path)?;
            let file = fs::read(self.dir.join(asset_file(asset))).ok()?;
            let kind = if path.ends_with(".svg") {
                "svg+xml"
            } else {
                "webp"
            };
            Some(format!(
                "data:image/{kind};base64,{}",
                BASE64_STANDARD.encode(file)
            ))
        };
        exercise.frames.iter().map(frame).collect()
    }

    fn busy(&self) -> MutexGuard<'_, ()> {
        self.busy.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Named after the hash, which Plan::check allows only as hex, so no name comes from a server.
fn asset_file(asset: &Asset) -> String {
    let extension = if asset.path.ends_with(".svg") {
        "svg"
    } else {
        "webp"
    };
    format!("assets/{}.{extension}", asset.sha256)
}

fn fits(plan: &Plan) -> bool {
    let size: u64 = plan.assets.iter().map(|asset| u64::from(asset.size)).sum();
    plan.assets.len() <= MAX_ASSETS && size <= MAX_ASSETS_SIZE
}

/// Leaves out plans this version of the app can't use
fn parse_catalog(file: &[u8]) -> Result<Vec<Summary>, Error> {
    #[derive(Deserialize)]
    struct Catalog {
        schema: u32,
        plans: Vec<Value>,
    }
    let catalog: Catalog = serde_json::from_slice(file).map_err(|_| Error::Invalid)?;
    if catalog.schema != 1 {
        return Err(Error::Invalid);
    }
    let mut ids = HashSet::new();
    Ok(catalog
        .plans
        .into_iter()
        .filter_map(|plan| serde_json::from_value(plan).ok())
        .filter(|plan: &Summary| plan.check().is_ok() && ids.insert(plan.id.clone()))
        .collect())
}

/// Leaves out exercises this version of the app can't use
fn parse_exercises(file: &[u8]) -> Result<Vec<ExerciseUpdate>, Error> {
    #[derive(Deserialize)]
    struct List {
        schema: u32,
        exercises: Vec<Value>,
    }
    let list: List = serde_json::from_slice(file).map_err(|_| Error::Invalid)?;
    if list.schema != 1 {
        return Err(Error::Invalid);
    }
    let is_video = |id: &String| {
        id.len() == 11
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
    };
    Ok(list
        .exercises
        .into_iter()
        .filter_map(|exercise| serde_json::from_value(exercise).ok())
        .filter(|exercise: &ExerciseUpdate| exercise.youtube_id.iter().all(is_video))
        .collect())
}

impl Summary {
    fn check(&self) -> measurements::Result<()> {
        check_slug(&self.id)?;
        if !is_library(&self.id) || self.path != format!("plans/{}/plan.json", self.id) {
            return Err("invalid id or path".into());
        }
        check_range("version", self.version, 1..=u32::MAX)?;
        check_length("title", &self.title, 1..=60)?;
        check_length("summary", &self.summary, 1..=200)?;
        check_range("weeks", self.weeks, 1..=52)?;
        check_range("days_per_week", self.days_per_week, 1..=7)
    }
}

fn installed(db: &Connection, id: &str) -> Result<Option<Installed>, Error> {
    let following = workouts::followed(db).map_err(|_| Error::Storage)?;
    Ok(db
        .query_row(
            // See records::install_plan
            "SELECT body ->> 'version', changed_at != created_at FROM plan
             WHERE id = ?1 AND NOT deleted",
            [id],
            |row| {
                Ok(Installed {
                    version: row.get(0)?,
                    edited: row.get(1)?,
                    following: following.as_deref() == Some(id),
                })
            },
        )
        .optional()?)
}

/// False when this version or a newer one is installed
fn can_install(db: &Connection, summary: &Summary) -> Result<bool, Error> {
    match installed(db, &summary.id)? {
        Some(installed) if installed.version >= summary.version => Ok(false),
        // The finished days and sets of the round are places in the version it was started with.
        Some(installed) if installed.following => Err(Error::Following),
        _ => Ok(true),
    }
}

#[cfg(test)]
pub mod tests;
