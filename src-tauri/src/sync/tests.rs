use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

use serde_json::{Value, json};

use super::*;
use crate::{
    db, goal,
    library::tests::{Shelf, Shop, data_url},
    measurements,
    plan::tests::sample,
};

const USERS: [&str; 2] = ["two words", "me@example.com"];
const PASSWORD: &str = "hunter2-app-password";

/// Hangs up without doing anything
const LOST_REQUEST: u16 = 0;
/// Does what was asked but hangs up before the answer
const LOST_ANSWER: u16 = 1;

type Interfere = Box<dyn FnMut(&str, &str) -> Option<u16> + Send>;

#[derive(Default)]
struct Files {
    /// Path to ETag and content, folders have no content. The Fitness folder itself is "".
    nodes: BTreeMap<String, (String, Option<Vec<u8>>)>,
    uploads: BTreeMap<String, Vec<u8>>,
    version: u32,
    requests: Vec<String>,
}

impl Files {
    fn put(&mut self, path: &str, file: Option<Vec<u8>>) {
        self.version += 1;
        let etag = format!("\"{}\"", self.version);
        self.nodes.insert(path.into(), (etag, file));
        self.touch_parents(path);
    }

    fn touch_parents(&mut self, path: &str) {
        for (name, (etag, _)) in &mut self.nodes {
            if name.is_empty() || path.starts_with(&format!("{name}/")) {
                *etag = format!("\"{}-{}\"", self.version, name.len());
            }
        }
    }

    /// The chunked upload, where the last request puts the file in place
    fn upload(&mut self, method: &str, id: &str, path: &str, request: &str, body: &[u8]) -> u16 {
        match method {
            "MKCOL" => {
                self.uploads.insert(id.into(), Vec::new());
                201
            }
            "PUT" if !self.nodes.contains_key(path.rsplit_once('/').unwrap().0) => 404,
            "PUT" => {
                *self.uploads.get_mut(id).unwrap() = body.into();
                201
            }
            "MOVE" => {
                let Some((etag, _)) = self.nodes.get(path) else {
                    return 404;
                };
                if !request.contains(&format!("fitness/{path}> ([{etag}])\r\n")) {
                    return 412;
                }
                let file = self.uploads.remove(id).unwrap();
                self.put(path, Some(file));
                204
            }
            _ => panic!("{method}"),
        }
    }

    fn answer(&mut self, method: &str, path: &str, request: &str, body: &[u8]) -> (u16, String) {
        let header = |name: &str| {
            let line = request.lines().find(|line| line.starts_with(name))?;
            Some(line.split_once(": ")?.1.to_string())
        };
        let parent = path.rsplit_once('/').map_or("", |(parent, _)| parent);
        let node = self.nodes.get(path);
        match method {
            "PROPFIND" if node.is_none() => (404, String::new()),
            "PROPFIND" => {
                let below = |name: &str| {
                    let rest = match path {
                        "" => Some(name),
                        _ => name.strip_prefix(&format!("{path}/")),
                    };
                    rest.is_some_and(|rest| !rest.contains('/'))
                };
                let items = self
                    .nodes
                    .iter()
                    .filter(|(name, _)| *name == path || below(name));
                let items: String = items
                    .map(|(name, (etag, file))| {
                        let size = file.as_ref().map_or(0, Vec::len);
                        format!(
                            "<d:response><d:href>/x/{name}</d:href><d:propstat><d:prop>
                             <d:getetag>{}</d:getetag>
                             <d:getcontentlength>{size}</d:getcontentlength>
                             </d:prop></d:propstat></d:response>",
                            etag.replace('"', "&quot;")
                        )
                    })
                    .collect();
                let list = format!("<d:multistatus xmlns:d=\"DAV:\">{items}</d:multistatus>");
                (207, list)
            }
            "GET" => match node {
                Some((_, Some(file))) => (200, String::from_utf8(file.clone()).unwrap()),
                _ => (404, String::new()),
            },
            "PUT" => {
                let etag = node.map(|(etag, _)| etag.clone());
                assert_eq!(header("if-none-match").as_deref(), Some("*"));
                if etag.is_some() {
                    return (412, String::new());
                }
                if !self.nodes.contains_key(parent) {
                    return (409, String::new());
                }
                self.put(path, Some(body.into()));
                (201, String::new())
            }
            "MKCOL" if node.is_some() => (405, String::new()),
            "MKCOL" => {
                self.put(path, None);
                (201, String::new())
            }
            "DELETE" => {
                let below = format!("{path}/");
                self.nodes.retain(|name, _| {
                    !(path.is_empty() || name == path || name.starts_with(&below))
                });
                self.version += 1;
                self.touch_parents(path);
                (204, String::new())
            }
            _ => panic!("{method}"),
        }
    }
}

struct Server {
    agent: Agent,
    credentials: Credentials,
    user: User,
    files: Arc<Mutex<Files>>,
    interfere: Arc<Mutex<Interfere>>,
    /// It repeats the ETag of a file within a second
    is_real: bool,
}

impl Server {
    fn new(address: &str, user: &str, password: &str) -> Self {
        Self {
            agent: nextcloud::agent(false),
            credentials: serde_json::from_value(
                json!({ "server": address, "login_name": user, "password": password }),
            )
            .unwrap(),
            user: User {
                id: user.into(),
                display_name: user.into(),
            },
            files: Arc::default(),
            interfere: Arc::new(Mutex::new(Box::new(|_, _| None))),
            is_real: false,
        }
    }

    /// Started by `just test-sync`, with an empty Fitness folder
    fn nextcloud(user: usize) -> Self {
        let tokens = std::env::var("SYNC_TEST_TOKENS").expect("run just test-sync");
        let token = tokens.split(' ').nth(user).unwrap();
        let mut server = Self::new("http://127.0.0.1:8089/", USERS[user], token);
        server.is_real = true;
        server.delete("");
        server
    }

    fn small() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/cloud/", listener.local_addr().unwrap());
        let server = Self::new(&address, USERS[0], PASSWORD);
        let (files, interfere) = (server.files.clone(), server.interfere.clone());
        thread::spawn(move || {
            for stream in listener.incoming() {
                let _ = serve(stream.unwrap(), &files, &interfere);
            }
        });
        server
    }

    fn folder(&self) -> Folder<'_> {
        Folder::new(&self.agent, &self.credentials, &self.user)
    }

    fn next_second(&self) {
        if self.is_real {
            let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
            thread::sleep(Duration::from_millis(
                1020 - u64::from(now.unwrap().subsec_millis()),
            ));
        }
    }

    fn put(&self, path: &str, file: &[u8]) {
        let etag = self.etag(path);
        let written = self.folder().write(path, etag.as_deref(), file).unwrap();
        assert!(matches!(written, Written::Saved(_)), "{path}");
    }

    fn put_entries(&self, path: &str, entries: &[Entry]) {
        let points: Vec<_> = entries.iter().map(|e| to_data_point(e).unwrap()).collect();
        self.put(path, &serde_json::to_vec(&points).unwrap());
    }

    fn etag(&self, path: &str) -> Option<String> {
        self.folder().list(path).unwrap()?.remove(0).etag
    }

    fn delete(&self, path: &str) {
        let folder = self.folder();
        folder.send("DELETE", &folder.url(path), &[], &[]).unwrap();
    }

    fn put_points(&self, path: &str, points: &[Value]) {
        self.put(path, &serde_json::to_vec(points).unwrap());
    }

    fn points(&self, path: &str) -> Vec<Value> {
        let file = self.folder().read(path).unwrap().unwrap();
        serde_json::from_slice(&file).unwrap()
    }

    fn entries(&self, path: &str) -> Vec<Entry> {
        let points = self.points(path);
        let entries = points.iter().map(mhealth::from_data_point);
        entries.map(Result::unwrap).collect()
    }

    fn interfere(&self, interfere: impl FnMut(&str, &str) -> Option<u16> + Send + 'static) {
        *self.interfere.lock().unwrap() = Box::new(interfere);
    }

    /// The requests of one sync, without the header and body
    fn requests(&self, sync: impl FnOnce()) -> Vec<String> {
        self.files.lock().unwrap().requests.clear();
        sync();
        take(&mut self.files.lock().unwrap().requests)
    }
}

fn serve(
    stream: TcpStream,
    files: &Mutex<Files>,
    interfere: &Mutex<Interfere>,
) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream);
    let mut request = String::new();
    while !request.ends_with("\r\n\r\n") && reader.read_line(&mut request)? > 0 {}
    let request = request.to_lowercase();
    let length = request
        .lines()
        .find_map(|line| line.strip_prefix("content-length: ")?.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    assert!(request.contains("authorization: basic "));

    let mut line = request.split(' ');
    let method = line.next().unwrap().to_uppercase();
    let url = line.next().unwrap();
    let upload = url.strip_prefix("/cloud/remote.php/dav/uploads/two%20words/");
    let target = request
        .lines()
        .find_map(|line| line.strip_prefix("destination: "));
    let path = upload
        .map_or(url, |_| target.unwrap())
        .strip_prefix("/cloud/remote.php/dav/files/two%20words/fitness")
        .expect("left the folder of the user")
        .trim_matches('/');
    let seen = format!("{method} {path}");
    files.lock().unwrap().requests.push(seen);

    let status = interfere.lock().unwrap()(&method, path);
    let (status, body) = match status {
        Some(LOST_REQUEST) => return Ok(()),
        Some(status) if status != LOST_ANSWER => (status, "a text from the server".into()),
        _ => {
            let mut files = files.lock().unwrap();
            let answer = match upload.map(|url| url.split('/').next().unwrap()) {
                Some(id) => (
                    files.upload(&method, id, path, &request, &body),
                    String::new(),
                ),
                None => files.answer(&method, path, &request, &body),
            };
            if status == Some(LOST_ANSWER) {
                return Ok(());
            }
            answer
        }
    };
    let etag = files
        .lock()
        .unwrap()
        .nodes
        .get(path)
        .map(|node| node.0.clone());
    write!(
        reader.get_mut(),
        "HTTP/1.1 {status} Test\r\nETag: {}\r\nLocation: /elsewhere\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        etag.unwrap_or_default(),
        body.len()
    )
}

struct Phone {
    db: Mutex<Connection>,
    syncer: Syncer,
}

impl Phone {
    fn new() -> Self {
        Self::with(db::open(":memory:".as_ref()).unwrap())
    }

    fn with(db: Connection) -> Self {
        Self {
            db: Mutex::new(db),
            syncer: Syncer::new(nextcloud::agent(false)),
        }
    }

    /// Another phone with the same database, like after restoring a backup
    fn copy(&self) -> Self {
        let path = std::env::temp_dir().join(format!("{}.db", Uuid::new_v4()));
        let file = path.to_str().unwrap();
        self.db().execute("VACUUM INTO ?1", [file]).unwrap();
        let mut copy = db::open(":memory:".as_ref()).unwrap();
        copy.execute("ATTACH ?1 AS backup", [file]).unwrap();
        let tx = copy.transaction().unwrap();
        let tables = [
            "device",
            "measurement",
            "sync_state",
            "sync_remote",
            "sync_upload",
        ];
        for table in KINDS.iter().map(|kind| kind.table).chain(tables) {
            tx.execute_batch(&format!(
                "DELETE FROM {table}; INSERT INTO {table} SELECT * FROM backup.{table};"
            ))
            .unwrap();
        }
        tx.commit().unwrap();
        copy.execute_batch("DETACH backup").unwrap();
        std::fs::remove_file(path).unwrap();
        Self::with(copy)
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        lock(&self.db)
    }

    fn run(&self, server: &Server) -> (Changes, Status) {
        let account = || Ok((server.credentials.clone(), server.user.clone()));
        let uploaded = self.uploaded();
        let changed = self.syncer.run(&self.db, account).unwrap();
        let status = self.syncer.status(&self.db).unwrap();
        if status.last_error.is_some() || self.uploaded() != uploaded {
            server.next_second();
        }
        (changed, status)
    }

    fn uploaded(&self) -> Option<String> {
        let query = "SELECT group_concat(id || changed_at || path) FROM sync_upload";
        self.db().query_row(query, [], |row| row.get(0)).unwrap()
    }

    fn sync(&self, server: &Server) -> bool {
        let (changed, status) = self.run(server);
        assert_eq!((status.last_error, status.skipped), (None, 0));
        assert!(status.last_success.is_some() && !status.running);
        !changed.is_empty()
    }

    fn id(&self) -> String {
        let db = self.db();
        db.query_row("SELECT id FROM device", [], |row| row.get(0))
            .unwrap()
    }

    fn file(&self, name: &str) -> String {
        format!("{}/{name}", self.id())
    }

    fn add(&self, value: f64, date: &str) -> String {
        measurements::add(&self.db(), "weight", value, &time(date)).unwrap()
    }

    /// Later than every earlier change on any phone
    fn edit(&self, id: &str, value: f64, date: &str) {
        thread::sleep(Duration::from_millis(3));
        measurements::edit(&self.db(), id, value, &time(date)).unwrap();
    }

    fn delete(&self, id: &str) {
        thread::sleep(Duration::from_millis(3));
        measurements::delete(&self.db(), id).unwrap();
    }

    /// Also the deleted ones
    fn rows(&self) -> Vec<Entry> {
        let db = self.db();
        let mut query = db.prepare("SELECT * FROM measurement ORDER BY id").unwrap();
        let rows = query.query_map([], Entry::from_row).unwrap();
        rows.map(Result::unwrap).collect()
    }

    fn row(&self, id: &str) -> Entry {
        self.rows().into_iter().find(|row| row.id == id).unwrap()
    }

    fn save_plan(&self, id: &str, title: &str) {
        let mut plan = sample();
        plan["id"] = id.into();
        plan["title"] = title.into();
        self.save(plan);
    }

    fn save(&self, plan: Value) {
        thread::sleep(Duration::from_millis(3));
        workouts::save(&self.db(), serde_json::from_value(plan).unwrap()).unwrap();
    }

    fn start(&self, plan: &str) {
        thread::sleep(Duration::from_millis(3));
        workouts::start(&self.db(), plan).unwrap();
    }

    /// The workout as the screen gets it
    fn active(&self) -> Value {
        serde_json::to_value(workouts::active(&self.db()).unwrap()).unwrap()
    }

    fn place(&self) -> Value {
        let active = self.active();
        let workout = &active["workout"];
        json!({ "roundId": active["roundId"], "week": workout["week"], "day": workout["day"] })
    }

    fn log(&self, place: &Value, reps: u32) -> String {
        thread::sleep(Duration::from_millis(3));
        let mut set = place.clone();
        set["item"] = 0.into();
        set["exercise"] = "squat".into();
        set["reps"] = reps.into();
        set["weightKg"] = json!(60);
        set["doneAt"] = time("2026-12-29").into();
        workouts::log(&self.db(), serde_json::from_value(set).unwrap()).unwrap()
    }

    fn change(&self, item: u32, exercise: &str, skipped: bool) {
        thread::sleep(Duration::from_millis(3));
        let mut change = self.place();
        change["item"] = item.into();
        change["exercise"] = exercise.into();
        change["skipped"] = skipped.into();
        workouts::save_change(&self.db(), serde_json::from_value(change).unwrap()).unwrap();
    }

    fn finish(&self) {
        thread::sleep(Duration::from_millis(3));
        let place = self.place();
        let number = |name: &str| place[name].as_u64().unwrap() as u32;
        let round = place["roundId"].as_str().unwrap();
        workouts::finish(&self.db(), round, number("week"), number("day")).unwrap();
    }

    fn set_exercise(&self, reps: u32) {
        thread::sleep(Duration::from_millis(3));
        let own = workouts::Settings {
            reps: Some(reps),
            weight_kg: Some(65.0),
            rest_seconds: None,
        };
        workouts::save_settings(&self.db(), "squat", own).unwrap();
    }

    fn set_goal(&self, target: f64) {
        thread::sleep(Duration::from_millis(3));
        let goal = json!({ "kind": "cut", "targetKg": target, "weeklyRateKg": 0.5,
                           "startedAt": time("2026-12-01") });
        goal::save(&self.db(), serde_json::from_value(goal).unwrap()).unwrap();
    }

    fn goal(&self) -> Value {
        serde_json::to_value(goal::get(&self.db()).unwrap()).unwrap()
    }

    fn reps(&self) -> Vec<u64> {
        let active = self.active();
        let sets = active["workout"]["sets"].as_array().unwrap().iter();
        sets.map(|set| set["reps"].as_u64().unwrap()).collect()
    }

    fn plans(&self) -> Vec<Value> {
        let plans = workouts::list(&self.db()).unwrap();
        let plans = plans.iter().map(|plan| serde_json::to_value(plan).unwrap());
        plans.collect()
    }

    /// Every row that is synced, also the deleted ones, after loading every screen
    fn everything(&self) -> Vec<Value> {
        for plan in self.plans() {
            workouts::get(&self.db(), plan["id"].as_str().unwrap()).unwrap();
        }
        self.active();
        self.goal();
        measurements::list(&self.db()).unwrap();
        let mut all: Vec<_> = self
            .rows()
            .iter()
            .map(|row| to_data_point(row).unwrap())
            .collect();
        let db = self.db();
        for kind in &KINDS {
            let mut query = db
                .prepare(&format!("SELECT * FROM {}", kind.table))
                .unwrap();
            let rows = query
                .query_map([], |row| Ok(kind.read_row(row).unwrap()))
                .unwrap();
            all.extend(rows.map(|row| kind.to_data_point(row.unwrap())));
        }
        all.sort_by_key(|point| point["header"]["uuid"].to_string());
        all
    }

    fn values(&self) -> Vec<f64> {
        let mut rows = self.rows();
        rows.retain(|row| !row.deleted);
        rows.sort_by(|a, b| a.measured_at.cmp(&b.measured_at));
        rows.into_iter().map(|row| row.value).collect()
    }
}

fn time(date: &str) -> String {
    format!("{date}T08:00:00+01:00")
}

fn entry(value: f64, date: &str, device: &str) -> Entry {
    Entry {
        id: Uuid::new_v4().into(),
        metric: "weight".into(),
        value,
        measured_at: time(date),
        created_at: "2026-12-29T07:00:00.000Z".into(),
        changed_at: "2026-12-29T07:00:00.000Z".into(),
        deleted: false,
        device_id: device.into(),
    }
}

macro_rules! scenarios {
    ($($name:ident)*) => {
        mod small_server {
            $(#[test]
            fn $name() {
                super::$name(&super::Server::small());
            })*
        }

        mod real_nextcloud {
            $(#[test]
            #[ignore = "needs just test-sync"]
            fn $name() {
                for user in 0..super::USERS.len() {
                    super::$name(&super::Server::nextcloud(user));
                }
            })*
        }
    };
}

scenarios! {
    two_phones_end_up_the_same
    the_latest_edit_wins
    a_deletion_travels_and_is_kept
    an_interrupted_upload_leaves_the_old_file
    an_upload_without_an_answer_is_repeated
    broken_files_do_not_block_the_rest
    a_reinstalled_app_gets_everything_back
    an_entry_that_moves_is_never_lost
    a_restored_backup_does_not_overwrite_newer_data
    what_disappears_from_the_server_is_uploaded_again
    entries_in_the_folder_of_another_device_count
    a_workout_continues_on_another_phone
    the_plan_trained_with_last_is_active_everywhere
    the_same_set_on_two_phones_is_kept_twice
    training_brings_a_deleted_plan_back
    the_latest_version_of_a_plan_wins_as_a_whole
    changes_settings_and_goals_follow_the_latest_change
    a_reinstall_during_a_workout_continues_it
    an_interrupted_workout_upload_leaves_the_old_file
    files_of_a_newer_version_are_left_alone
    a_library_plan_on_two_phones
    an_update_on_one_phone_keeps_the_edit_of_the_other
    an_update_from_another_phone_keeps_the_running_round
}

fn a_library_plan_on_two_phones(server: &Server) {
    let (a, b, shelf) = (Phone::new(), Phone::new(), Shelf::new());
    let (shop_a, shop_b) = (Shop::new(&shelf), Shop::new(&shelf));
    shelf.publish(1, "First", "<svg/>");
    shop_a.install(&a.db).unwrap();
    sync_all(server, &[&a, &b]);
    shelf.requests();
    assert_eq!(b.plans()[0]["title"], "First");
    assert_eq!(
        shop_b.drawing(&b.db, "sample"),
        None,
        "not in the Nextcloud"
    );
    assert_eq!(shop_b.fetch(&b.db), Ok(true));
    assert_eq!(shelf.requests(), ["plans/sample/assets/my-row-1.svg"]);
    let drawing = Some(vec![data_url("<svg/>")]);
    assert_eq!(shop_b.drawing(&b.db, "sample"), drawing);
    let files = server.folder().list(&a.id()).unwrap().unwrap();
    assert_eq!(files.len(), 2, "its folder and plans");

    shelf.publish(2, "Second", "<svg />");
    shop_b.install(&b.db).unwrap();
    sync_all(server, &[&b, &a]);
    assert_eq!(a.plans().len(), 1, "nobody edited it");
    assert_eq!(a.plans()[0]["title"], "Second");
    assert_eq!(
        (shop_a.fetch(&a.db), shop_a.fetch(&a.db)),
        (Ok(true), Ok(false))
    );
}

fn an_update_from_another_phone_keeps_the_running_round(server: &Server) {
    let (a, b, shelf) = (Phone::new(), Phone::new(), Shelf::new());
    let shop = Shop::new(&shelf);
    shelf.publish(1, "First", "<svg/>");
    shop.install(&a.db).unwrap();
    sync_all(server, &[&a, &b]);
    a.start("sample");
    a.finish();
    a.start("sample");
    a.log(&a.place(), 8);
    let round = a.active()["roundId"].clone();
    shelf.publish(2, "Second", "<svg/>");
    thread::sleep(Duration::from_millis(3));
    shop.install(&b.db).unwrap();
    sync_all(server, &[&b, &a]);
    let active = a.active();
    assert_eq!(
        (&active["roundId"], &active["title"]),
        (&round, &json!("Second"))
    );
    assert_eq!(a.reps(), [8]);
}

fn an_update_on_one_phone_keeps_the_edit_of_the_other(server: &Server) {
    let (a, b, c, shelf) = (Phone::new(), Phone::new(), Phone::new(), Shelf::new());
    let (shop_a, shop_b) = (Shop::new(&shelf), Shop::new(&shelf));
    shelf.publish(1, "First", "<svg/>");
    shop_a.install(&a.db).unwrap();
    for phone in [&a, &b, &c] {
        phone.sync(server);
    }

    a.save_plan("sample", "Mine");
    a.sync(server);
    c.sync(server);
    shelf.publish(2, "Second", "<svg/>");
    thread::sleep(Duration::from_millis(3));
    shop_b.install(&b.db).unwrap();
    let new = Phone::new();
    for phone in [&b, &c, &a, &new, &b, &c, &a, &new] {
        phone.sync(server);
    }
    for phone in [&a, &b, &c, &new] {
        let plans = phone.plans();
        let titles = plans.iter().map(|plan| plan["title"].as_str().unwrap());
        assert_eq!(plans.len(), 2);
        assert_eq!(
            titles.collect::<BTreeSet<_>>(),
            ["Mine (my version)", "Second"].into()
        );
    }

    let copy = a
        .plans()
        .into_iter()
        .find(|plan| plan["title"] != "Second")
        .unwrap();
    thread::sleep(Duration::from_millis(3));
    workouts::delete(&a.db(), copy["id"].as_str().unwrap()).unwrap();
    let newest = Phone::new();
    for phone in [&a, &b, &c, &newest, &a] {
        phone.sync(server);
        assert_eq!(phone.plans().len(), 1, "it does not come back");
    }
}

/// Until both phones have what the other one has
fn sync_all(server: &Server, phones: &[&Phone]) {
    for phone in phones.iter().chain(phones) {
        phone.sync(server);
    }
    for phone in phones {
        assert_eq!(phone.everything(), phones[0].everything());
        assert_eq!(phone.active(), phones[0].active());
        assert_eq!(phone.goal(), phones[0].goal());
    }
}

fn a_workout_continues_on_another_phone(server: &Server) {
    let (a, b) = (Phone::new(), Phone::new());
    a.add(80.0, "2026-12-01");
    a.set_goal(75.0);
    a.save_plan("sample", "My plan");
    a.start("sample");
    a.log(&a.place(), 8);
    a.finish();
    a.finish();
    a.log(&a.place(), 9);
    a.change(0, "lunge", false);
    a.set_exercise(6);
    a.sync(server);

    let (changed, status) = b.run(server);
    assert_eq!((status.last_error, status.skipped), (None, 0));
    assert_eq!(changed, Changes::from([MEASUREMENTS, WORKOUTS, GOAL]));
    assert_eq!(b.everything(), a.everything());
    assert_eq!(b.everything().len(), 10);
    assert_eq!(b.active(), a.active());
    assert_eq!((b.active()["done"].clone(), b.reps()), (json!(2), vec![9]));
    assert_eq!(b.goal()["targetKg"], 75.0);
    assert_eq!(b.plans()[0]["title"], "My plan");

    b.log(&b.place(), 10);
    b.sync(server);
    assert_eq!(a.run(server).0, Changes::from([WORKOUTS]));
    assert_eq!(a.reps(), [9, 10]);
    b.finish();
    sync_all(server, &[&b, &a]);
    assert_eq!(a.active()["done"], 3);
    assert!(!a.sync(server) && !b.sync(server));
    assert_eq!(server.points(&a.file("plans/sample.json")).len(), 1);
    assert_eq!(server.points(&a.file("settings/current.json")).len(), 2);
}

fn the_plan_trained_with_last_is_active_everywhere(server: &Server) {
    let (a, b) = (Phone::new(), Phone::new());
    a.save_plan("sample", "Of a");
    a.start("sample");
    b.save_plan("other", "Of b");
    b.start("other");
    b.log(&b.place(), 7);
    a.log(&a.place(), 8);
    let expected = a.active();
    sync_all(server, &[&a, &b]);
    assert_eq!(b.active()["title"], "Of a");
    assert_eq!(b.active()["roundId"], expected["roundId"]);
    assert_eq!(b.reps(), [8]);
    let active: Vec<_> = b
        .plans()
        .iter()
        .map(|plan| plan["active"].clone())
        .collect();
    assert_eq!(active.iter().filter(|active| **active == true).count(), 1);
    let last = &b.active()["workout"]["items"][0]["last"];
    assert_eq!(last["reps"], 7, "the sets of b still count as history");

    b.start("other");
    sync_all(server, &[&b, &a]);
    assert_eq!(a.active()["title"], "Of b");
    assert_eq!(a.reps(), [0; 0]);
}

fn the_same_set_on_two_phones_is_kept_twice(server: &Server) {
    let (a, b) = (Phone::new(), Phone::new());
    a.save_plan("sample", "Plan");
    a.start("sample");
    a.log(&a.place(), 8);
    sync_all(server, &[&a, &b]);

    a.log(&a.place(), 9);
    let double = b.log(&b.place(), 10);
    sync_all(server, &[&a, &b]);
    assert_eq!(a.reps(), [8, 9, 10]);

    workouts::undo(&a.db(), &double).unwrap();
    a.finish();
    b.finish();
    sync_all(server, &[&a, &b]);
    assert_eq!(b.active()["done"], 1, "finished on both counts once");
    let undone = "SELECT count(*) FROM logged_set WHERE deleted";
    let undone: u32 = b.db().query_row(undone, [], |row| row.get(0)).unwrap();
    assert_eq!(undone, 1);
}

fn training_brings_a_deleted_plan_back(server: &Server) {
    let (a, b) = (Phone::new(), Phone::new());
    a.save_plan("sample", "Plan");
    a.start("sample");
    sync_all(server, &[&a, &b]);

    let place = b.place();
    workouts::delete(&a.db(), "sample").unwrap();
    b.log(&place, 8);
    sync_all(server, &[&a, &b]);
    assert_eq!((a.plans().len(), a.reps()), (1, vec![8]));

    b.log(&place, 9);
    thread::sleep(Duration::from_millis(3));
    workouts::delete(&a.db(), "sample").unwrap();
    sync_all(server, &[&b, &a]);
    assert_eq!((b.plans().len(), b.active()), (0, Value::Null));
    let sets = "SELECT count(*) FROM logged_set WHERE NOT deleted";
    let sets: u32 = b.db().query_row(sets, [], |row| row.get(0)).unwrap();
    assert_eq!(sets, 2);

    b.log(&place, 10);
    sync_all(server, &[&b, &a]);
    assert_eq!(a.reps(), [8, 9, 10], "the workout was still open on b");
}

fn the_latest_version_of_a_plan_wins_as_a_whole(server: &Server) {
    let (a, b) = (Phone::new(), Phone::new());
    a.save_plan("sample", "Plan");
    a.start("sample");
    a.log(&a.place(), 8);
    a.finish();
    a.log(&a.place(), 9);
    sync_all(server, &[&a, &b]);

    a.save_plan("sample", "Of a");
    let mut shorter = sample();
    shorter["title"] = "Of b".into();
    shorter["weeks"] = 1.into();
    shorter["schedule"] = json!([{ "days": [shorter["schedule"][0]["days"][0]] }]);
    b.save(shorter);
    sync_all(server, &[&b, &a]);
    assert_eq!(
        (a.plans().len(), a.active()["title"].clone()),
        (1, json!("Of b"))
    );
    assert_eq!(
        a.active()["workout"],
        Value::Null,
        "its only workout is finished"
    );

    a.save_plan("sample", "Long again");
    sync_all(server, &[&a, &b]);
    assert_eq!(b.reps(), [9], "the set of the removed day is still there");
}

fn changes_settings_and_goals_follow_the_latest_change(server: &Server) {
    let (a, b) = (Phone::new(), Phone::new());
    a.add(80.0, "2026-12-01");
    a.save_plan("sample", "Plan");
    a.start("sample");
    sync_all(server, &[&a, &b]);

    a.change(0, "lunge", false);
    b.change(0, "squat", true);
    b.change(1, "lunge", false);
    b.set_exercise(5);
    a.set_exercise(6);
    b.set_goal(76.0);
    a.set_goal(75.0);
    sync_all(server, &[&a, &b]);
    let items = b.active()["workout"]["items"].clone();
    assert_eq!(
        (&items[0]["skipped"], &items[0]["swappedFrom"]),
        (&json!(true), &Value::Null)
    );
    assert_eq!(items[1]["target"]["exercise"], "lunge");
    assert_eq!(items[0]["own"]["reps"], 6);
    assert_eq!(b.goal()["targetKg"], 75.0);

    thread::sleep(Duration::from_millis(3));
    goal::delete(&b.db()).unwrap();
    sync_all(server, &[&a, &b]);
    assert_eq!(
        a.goal(),
        Value::Null,
        "the older goal of b does not come back"
    );
}

fn a_reinstall_during_a_workout_continues_it(server: &Server) {
    let old = Phone::new();
    old.save_plan("sample", "Plan");
    old.start("sample");
    old.log(&old.place(), 8);
    old.sync(server);

    let new = Phone::new();
    new.sync(server);
    assert_eq!(new.everything(), old.everything());
    new.log(&new.place(), 9);
    new.finish();
    new.sync(server);
    let newest = Phone::new();
    newest.sync(server);
    assert_eq!(newest.everything(), new.everything());
    assert_eq!(newest.active()["done"], 1);
    let last = &newest.active()["workout"]["items"][0];
    assert_eq!(last["target"]["exercise"], "my-row");
}

fn an_interrupted_workout_upload_leaves_the_old_file(server: &Server) {
    let cut = Arc::new(AtomicBool::new(false));
    let proxy = proxy(server, cut.clone());
    let (a, b) = (Phone::new(), Phone::new());
    a.save_plan("sample", "Plan");
    a.start("sample");
    a.log(&a.place(), 8);
    a.sync(&proxy);

    a.log(&a.place(), 9);
    a.save_plan("sample", "Edited");
    cut.store(true, Ordering::Relaxed);
    assert_eq!(a.run(&proxy).1.last_error, Some(Error::Offline));
    b.sync(server);
    assert_eq!(
        (b.reps(), b.active()["title"].clone()),
        (vec![8], json!("Plan"))
    );

    cut.store(false, Ordering::Relaxed);
    a.sync(&proxy);
    b.sync(server);
    assert_eq!(b.everything(), a.everything());
    assert_eq!(b.reps(), [8, 9]);
}

fn files_of_a_newer_version_are_left_alone(server: &Server) {
    let (a, b) = (Phone::new(), Phone::new());
    a.save_plan("sample", "Plan");
    a.start("sample");
    a.sync(server);
    let month = a.active()["roundId"].as_str().map(|_| {
        let query = "SELECT substr(created_at, 1, 7) FROM plan_round";
        let month: String = a.db().query_row(query, [], |row| row.get(0)).unwrap();
        a.file(&format!("workouts/{month}.json"))
    });
    let mixed = month.unwrap();
    let mut points = server.points(&mixed);
    points.push(points[0].clone());
    points[1]["header"]["schema_id"]["version"] = "2.0".into();
    let other = Uuid::new_v4().to_string();
    let mixed = mixed.replace(&a.id(), &other);
    server.put_points(&mixed, &points);
    let unknown = format!("{other}/sleep/2026-12.json");
    server.put_points(&unknown, &points);

    for _ in 0..2 {
        assert_eq!(b.run(server).1.skipped, 1);
        assert_eq!(b.active()["title"], "Plan");
    }
    assert_eq!(server.points(&mixed), points);
    assert_eq!(server.points(&unknown), points);
}

fn two_phones_end_up_the_same(server: &Server) {
    let (a, b) = (Phone::new(), Phone::new());
    a.add(80.0, "2026-11-30");
    a.add(81.0, "2026-12-01");
    measurements::add(&a.db(), "waist", 90.5, &time("2026-12-01")).unwrap();
    measurements::add(&b.db(), "body_fat", 20.5, &time("2026-12-02")).unwrap();

    assert!(!a.sync(server));
    assert!(b.sync(server));
    assert!(a.sync(server));
    assert_eq!(a.rows().len(), 4);
    assert_eq!(a.rows(), b.rows());
    assert!(!a.sync(server) && !b.sync(server));

    for (phone, file) in [
        (&a, "body-weight/2026-11.json"),
        (&a, "body-weight/2026-12.json"),
        (&a, "body-circumference/2026-12.json"),
        (&b, "body-fat-percentage/2026-12.json"),
    ] {
        let entries = server.entries(&phone.file(file));
        assert_eq!(entries.len(), 1, "{file}");
        assert_eq!(entries[0].device_id, phone.id());
    }
}

fn the_latest_edit_wins(server: &Server) {
    let (a, b) = (Phone::new(), Phone::new());
    let id = a.add(80.0, "2026-12-01");
    a.sync(server);
    b.sync(server);

    a.edit(&id, 81.0, "2026-12-01");
    b.edit(&id, 82.0, "2026-12-02");
    b.sync(server);
    assert!(a.sync(server), "the edit on b is later");
    assert!(!b.sync(server));
    assert_eq!(a.values(), [82.0]);
    assert_eq!(a.rows(), b.rows());

    b.edit(&id, 83.0, "2026-12-02");
    a.edit(&id, 84.0, "2026-12-02");
    b.sync(server);
    assert!(!a.sync(server), "the edit on a is later");
    b.sync(server);
    assert_eq!(b.values(), [84.0]);
    assert_eq!(a.rows(), b.rows());
}

fn a_deletion_travels_and_is_kept(server: &Server) {
    let (a, b) = (Phone::new(), Phone::new());
    let id = a.add(80.0, "2026-12-01");
    a.sync(server);
    b.sync(server);
    a.edit(&id, 81.0, "2026-12-01");
    b.delete(&id);
    b.sync(server);
    assert!(a.sync(server));
    a.add(82.0, "2026-12-03");
    a.sync(server);
    b.sync(server);
    for phone in [&a, &b, &Phone::new()] {
        phone.sync(server);
        assert_eq!(phone.values(), [82.0]);
        assert!(phone.row(&id).deleted);
    }
    let kept = server.entries(&b.file("body-weight/2026-12.json"));
    assert!(kept.iter().any(|entry| entry.id == id && entry.deleted));
}

fn an_interrupted_upload_leaves_the_old_file(server: &Server) {
    let cut = Arc::new(AtomicBool::new(true));
    let proxy = proxy(server, cut.clone());
    let phone = Phone::new();
    let path = phone.file("body-weight/2026-12.json");
    let mut before = None;
    for value in [80.0, 81.0, 82.0] {
        phone.add(value, "2026-12-01");
        cut.store(true, Ordering::Relaxed);
        let (_, status) = phone.run(&proxy);
        assert_eq!(status.last_error, Some(Error::Offline));
        match &before {
            None => assert!(server.folder().list(&path).unwrap().is_none()),
            Some(before) => assert_eq!(&server.entries(&path), before),
        }

        cut.store(false, Ordering::Relaxed);
        phone.sync(&proxy);
        let after = server.entries(&path);
        assert_eq!(after.len(), phone.rows().len());
        before = Some(after);
    }
}

/// Passes everything on, but breaks the connection halfway the content of a PUT
fn proxy(server: &Server, cut: Arc<AtomicBool>) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut address = server.credentials.server.clone();
    let port = listener.local_addr().unwrap().port();
    address.set_port(Some(port)).unwrap();
    let target = server.credentials.server.socket_addrs(|| None).unwrap()[0];
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut client = BufReader::new(stream.unwrap());
            let mut head = String::new();
            while !head.ends_with("\r\n\r\n") && client.read_line(&mut head).unwrap() > 0 {}
            let length = head
                .to_lowercase()
                .lines()
                .find_map(|line| line.strip_prefix("content-length: ")?.parse().ok())
                .unwrap_or(0);
            let mut body = vec![0; length];
            client.read_exact(&mut body).unwrap();
            if cut.load(Ordering::Relaxed) && head.starts_with("PUT") {
                body.truncate(length / 2);
            }
            let mut target = TcpStream::connect(target).unwrap();
            let head = head.replacen("\r\n", "\r\nConnection: close\r\n", 1);
            target.write_all(head.as_bytes()).unwrap();
            target.write_all(&body).unwrap();
            if body.len() == length {
                let _ = std::io::copy(&mut target, client.get_mut());
            }
        }
    });
    let password = std::env::var("SYNC_TEST_TOKENS").unwrap_or_default();
    let user = USERS.iter().position(|id| *id == server.user.id).unwrap();
    let password = password.split(' ').nth(user).unwrap_or(PASSWORD);
    let mut proxy = Server::new(address.as_str(), &server.user.id, password);
    proxy.is_real = server.is_real;
    proxy
}

fn an_upload_without_an_answer_is_repeated(server: &Server) {
    let phone = Phone::new();
    let id = phone.add(80.0, "2026-12-01");
    let path = phone.file("body-weight/2026-12.json");
    server.put_entries(&path, &phone.rows());
    phone.edit(&id, 81.0, "2026-12-01");
    phone.sync(server);
    assert_eq!(server.entries(&path), phone.rows());

    phone.edit(&id, 82.0, "2026-12-01");
    server.put_entries(&path, &phone.rows());
    phone.edit(&id, 83.0, "2026-12-01");
    phone.sync(server);
    assert_eq!(phone.values(), [83.0]);
    assert_eq!(server.entries(&path), phone.rows());
}

fn broken_files_do_not_block_the_rest(server: &Server) {
    let phone = Phone::new();
    let own = phone.file("body-weight/2026-12.json");
    phone.add(80.0, "2026-12-01");
    phone.sync(server);

    let other = Uuid::new_v4().to_string();
    let good = to_data_point(&entry(70.0, "2026-10-01", &other)).unwrap();
    let bad = to_data_point(&entry(71.0, "2026-10-02", &other)).unwrap();
    let bad = bad.to_string().replace("71.0", "7100");
    server.put(
        &format!("{other}/body-weight/2026-08.json"),
        b"[{\"header\": {\"uu",
    );
    let huge = vec![b' '; MAX_FILE as usize + 1];
    server.put(&format!("{other}/body-weight/2026-09.json"), &huge);
    let mixed = format!("[{bad},{good}]");
    server.put(
        &format!("{other}/body-weight/2026-10.json"),
        mixed.as_bytes(),
    );
    let last = entry(72.0, "2026-11-01", &other);
    server.put_entries(&format!("{other}/body-weight/2026-11.json"), &[last]);
    for unknown in [
        format!("{other}/body-weight/notes.txt"),
        format!("{other}/body-weight/2026-13.json"),
        format!("{other}/sleep/2026-11.json"),
        "Photos/body-weight/2026-11.json".into(),
    ] {
        server.put(&unknown, b"nonsense");
    }

    for changed in [true, false] {
        let (did_change, status) = phone.run(server);
        assert_eq!(!did_change.is_empty(), changed);
        assert_eq!((status.last_error, status.skipped), (None, 3));
        assert_eq!(phone.values(), [70.0, 72.0, 80.0]);
    }

    server.put(&own, b"[{\"header\"");
    assert_eq!(phone.run(server).1.skipped, 3);
    assert_eq!(server.entries(&own).len(), 1, "written again");
}

fn a_reinstalled_app_gets_everything_back(server: &Server) {
    let old = Phone::new();
    let ids: Vec<_> = (1..=9)
        .map(|month| old.add(80.0 + f64::from(month), &format!("2026-0{month}-01")))
        .collect();
    old.delete(&ids[0]);
    old.sync(server);

    let new = Phone::new();
    new.add(75.0, "2026-12-01");
    assert!(new.sync(server));
    assert_eq!(new.rows().len(), 10);
    assert_eq!(new.values().len(), 9);
    new.edit(&ids[1], 60.0, "2026-02-01");
    new.sync(server);
    old.sync(server);
    assert_eq!(new.rows(), old.rows());
    assert_eq!(old.row(&ids[1]).value, 60.0);
    let own = server.folder().list(&new.file("body-weight")).unwrap();
    assert_eq!(own.unwrap().len(), 3, "the folder and its two months");
}

fn an_entry_that_moves_is_never_lost(server: &Server) {
    let (a, b) = (Phone::new(), Phone::new());
    let [november, december] = ["11", "12"].map(|m| a.file(&format!("body-weight/2026-{m}.json")));
    let id = a.add(80.0, "2026-11-30");
    a.add(81.0, "2026-11-29");
    a.sync(server);

    a.edit(&id, 80.5, "2026-12-01");
    a.sync(server);
    assert_eq!(server.entries(&november).len(), 2, "the old copy stays");
    assert_eq!(server.entries(&december), [a.row(&id)]);
    b.sync(server);
    assert_eq!(b.rows(), a.rows());

    a.add(82.0, "2026-11-28");
    a.sync(server);
    let kept = server.entries(&november);
    assert!(kept.len() == 2 && kept.iter().all(|entry| entry.id != id));

    b.edit(&id, 79.0, "2026-12-02");
    b.sync(server);
    a.add(83.0, "2026-12-03");
    a.sync(server);
    let kept = server.entries(&december);
    assert!(kept.len() == 1 && kept[0].id != id, "b has it now");
    let new = Phone::new();
    for phone in [&b, &new] {
        phone.sync(server);
        assert_eq!(phone.rows(), a.rows());
        assert_eq!(phone.values(), [82.0, 81.0, 79.0, 83.0]);
    }
}

fn a_restored_backup_does_not_overwrite_newer_data(server: &Server) {
    let phone = Phone::new();
    phone.add(80.0, "2026-12-01");
    phone.sync(server);
    let restored = phone.copy();
    assert_eq!(restored.id(), phone.id());
    phone.add(81.0, "2026-12-02");
    phone.sync(server);
    restored.add(82.0, "2026-12-03");
    assert!(restored.sync(server));
    phone.sync(server);
    for phone in [&phone, &restored] {
        assert_eq!(phone.values(), [80.0, 81.0, 82.0]);
    }
    let path = phone.file("body-weight/2026-12.json");
    assert_eq!(server.entries(&path).len(), 3);
}

fn what_disappears_from_the_server_is_uploaded_again(server: &Server) {
    let (a, b) = (Phone::new(), Phone::new());
    a.add(80.0, "2026-11-01");
    a.add(81.0, "2026-12-01");
    b.add(70.0, "2026-12-01");
    for phone in [&a, &b, &a] {
        phone.sync(server);
    }
    let own = ["body-weight/2026-11.json", "body-weight", ""].map(|path| a.file(path));
    for path in own {
        server.delete(path.trim_end_matches('/'));
        assert!(!a.sync(server));
        assert_eq!(server.entries(&a.file("body-weight/2026-11.json")).len(), 1);
        assert_eq!(server.entries(&a.file("body-weight/2026-12.json")).len(), 1);
    }

    server.delete("");
    a.sync(server);
    let new = Phone::new();
    new.sync(server);
    assert_eq!(new.rows().len(), 3, "also what b entered");
    b.sync(server);
    a.sync(server);
    assert_eq!(a.values(), b.values());
}

fn entries_in_the_folder_of_another_device_count(server: &Server) {
    let phone = Phone::new();
    let stray = entry(70.0, "2026-11-01", &Uuid::new_v4().to_string());
    let own = entry(71.0, "2026-11-02", &phone.id());
    let folder = Uuid::new_v4();
    let entries = [stray.clone(), own];
    server.put_entries(&format!("{folder}/body-weight/2026-11.json"), &entries);
    assert!(phone.sync(server));
    assert_eq!(phone.values(), [70.0, 71.0]);

    let path = phone.file("body-weight/2026-11.json");
    let mut mixed = server.entries(&path);
    assert_eq!(mixed.len(), 1, "only rows of this phone");
    let foreign = entry(72.0, "2026-11-03", &Uuid::nil().to_string());
    mixed.push(foreign.clone());
    server.put_entries(&path, &mixed);
    phone.add(73.0, "2026-11-04");
    phone.sync(server);
    assert_eq!(phone.row(&foreign.id), foreign);
    let left = server.entries(&path);
    assert!(left.len() == 2 && left.iter().all(|entry| entry.id != foreign.id));
}

fn switch_accounts(first: &Server, second: &Server) {
    let (phone, other) = (Phone::new(), Phone::new());
    other.add(70.0, "2026-10-01");
    other.sync(first);
    phone.add(80.0, "2026-12-01");
    phone.sync(first);
    phone.sync(second);
    let new = Phone::new();
    new.sync(second);
    assert_eq!(new.values(), [70.0, 80.0]);

    let id = new.add(60.0, "2026-09-01");
    new.sync(second);
    phone.sync(second);
    phone.sync(first);
    other.sync(first);
    assert_eq!(other.values(), [60.0, 70.0, 80.0]);
    assert_eq!(other.row(&id).value, 60.0);
}

#[test]
fn another_account_gets_everything() {
    switch_accounts(&Server::small(), &Server::small());
}

#[test]
#[ignore = "needs just test-sync"]
fn another_account_gets_everything_on_a_real_nextcloud() {
    switch_accounts(&Server::nextcloud(0), &Server::nextcloud(1));
}

fn five_years() -> Phone {
    let phone = Phone::new();
    phone
        .db()
        .execute_batch(
            "WITH RECURSIVE day(n) AS (SELECT 0 UNION ALL SELECT n + 1 FROM day WHERE n < 1825)
             INSERT INTO measurement (id, metric, value, measured_at, device_id)
             SELECT format('%08x-0000-4000-8000-000000000000', n), 'weight', 80.5,
                    date('2022-01-01', n || ' days') || 'T08:00:00+01:00', device.id
             FROM day, device;",
        )
        .unwrap();
    phone
}

#[test]
fn a_sync_without_changes_is_one_request() {
    let (server, phone) = (Server::small(), five_years());
    let first = server.requests(|| {
        phone.sync(&server);
    });
    let count = |method: &str| first.iter().filter(|r| r.starts_with(method)).count();
    assert_eq!((count("PUT"), count("GET")), (61, 0), "one is repeated");
    assert_eq!((count("MKCOL"), count("PROPFIND")), (3, 1));

    let after_upload = server.requests(|| {
        phone.sync(&server);
    });
    assert_eq!(after_upload.len(), 3, "{after_upload:?}");
    let idle = server.requests(|| {
        phone.sync(&server);
    });
    assert_eq!(idle, ["PROPFIND "]);

    let new = Phone::new();
    let restore = server.requests(|| {
        new.sync(&server);
    });
    assert_eq!(restore.len(), 3 + 60);
    assert_eq!(new.rows(), phone.rows());
}

#[test]
#[ignore = "needs just test-sync"]
fn how_long_five_years_take() {
    let (server, phone, new) = (Server::nextcloud(0), five_years(), Phone::new());
    for (what, phone) in [
        ("first upload", &phone),
        ("after the upload", &phone),
        ("without changes", &phone),
        ("restore", &new),
    ] {
        let start = Instant::now();
        phone.sync(&server);
        println!("{what}: {:?}", start.elapsed());
    }
    assert_eq!(new.rows(), phone.rows());
}

#[test]
fn a_swap_that_stops_halfway_keeps_both_on_the_server() {
    let (server, phone) = (Server::small(), Phone::new());
    let x = phone.add(80.0, "2026-11-01");
    let y = phone.add(81.0, "2026-12-01");
    phone.sync(&server);
    phone.edit(&x, 80.5, "2026-12-01");
    phone.edit(&y, 81.5, "2026-11-01");
    server.interfere(|method, path| (method == "PUT" && path.ends_with("12.json")).then_some(0));
    let (_, status) = phone.run(&server);
    assert_eq!(status.last_error, Some(Error::Offline));

    server.interfere(|_, _| None);
    let new = Phone::new();
    new.sync(&server);
    assert_eq!(new.values(), [81.5, 80.5]);
    phone.sync(&server);
    for file in ["body-weight/2026-11.json", "body-weight/2026-12.json"] {
        assert!(!server.entries(&phone.file(file)).is_empty());
    }
    new.sync(&server);
    assert_eq!(new.rows(), phone.rows());
}

#[test]
fn every_error_has_its_own_kind_and_loses_nothing() {
    for (status, error, tries_the_rest) in [
        (LOST_REQUEST, Error::Offline, false),
        (LOST_ANSWER, Error::Offline, false),
        (302, Error::Redirected, false),
        (401, Error::SignedOut, false),
        (507, Error::StorageFull, false),
        (429, Error::Offline, false),
        (403, Error::Forbidden, true),
        (423, Error::Locked, true),
        (500, Error::Server, true),
        (503, Error::Server, true),
        (418, Error::Server, true),
    ] {
        for method in ["PROPFIND", "PUT", "MOVE"] {
            let (server, phone) = (Server::small(), Phone::new());
            if method == "MOVE" {
                phone.add(70.0, "2026-11-02");
                phone.add(71.0, "2026-12-02");
                phone.sync(&server);
            }
            phone.add(80.0, "2026-11-01");
            phone.add(81.0, "2026-12-01");
            server.interfere(move |m, path| {
                (m == method && !path.ends_with("12.json")).then_some(status)
            });
            let mut result = None;
            let requests = server.requests(|| result = Some(phone.run(&server)));
            let (changed, result) = result.unwrap();
            assert!(changed.is_empty());
            assert_eq!(result.last_error, Some(error), "{method} {status}");
            assert_eq!(result.last_success.is_some(), method == "MOVE");
            let text = format!("{result:?}{}", serde_json::to_string(&result).unwrap());
            assert!(!text.contains(PASSWORD) && !text.contains("text from the server"));
            let december = requests.iter().any(|request| request.ends_with("12.json"));
            assert_eq!(december, method != "PROPFIND" && tries_the_rest, "{status}");

            server.interfere(|_, _| None);
            phone.sync(&server);
            let new = Phone::new();
            new.sync(&server);
            assert_eq!(new.rows(), phone.rows());
        }
    }
    let phone = Phone::new();
    let signed_out = || Err(nextcloud::Error::SignedOut);
    assert_eq!(
        phone.syncer.run(&phone.db, signed_out),
        Some(Changes::new())
    );
    let status = phone.syncer.status(&phone.db).unwrap();
    assert_eq!(
        serde_json::to_value(status).unwrap(),
        json!({ "running": false, "lastSuccess": Value::Null, "lastError": "signedOut", "skipped": 0 })
    );
}

#[test]
fn a_file_that_cannot_be_read_is_tried_again() {
    let (server, a, b) = (Server::small(), Phone::new(), Phone::new());
    a.add(80.0, "2026-11-01");
    a.add(81.0, "2026-12-01");
    a.sync(&server);
    for status in [403, 404, 423, 500, 503] {
        server
            .interfere(move |m, path| (m == "GET" && path.ends_with("11.json")).then_some(status));
        let (_, result) = b.run(&server);
        assert_eq!((result.last_error, result.skipped), (None, 1));
        assert_eq!(b.values(), [81.0]);
    }
    let folder = a.id();
    server.interfere(move |_, path| path.starts_with(&folder).then_some(403));
    let c = Phone::new();
    c.add(70.0, "2026-10-01");
    assert_eq!(c.run(&server).1.skipped, 1);
    assert_eq!(server.entries(&c.file("body-weight/2026-10.json")).len(), 1);

    server.interfere(|_, _| None);
    b.sync(&server);
    assert_eq!(b.values(), [70.0, 80.0, 81.0]);
}

#[test]
fn an_edit_during_a_sync_is_kept_and_uploaded() {
    let (server, a, b) = (Server::small(), Phone::new(), Arc::new(Phone::new()));
    let id = a.add(80.0, "2026-12-01");
    a.sync(&server);
    b.sync(&server);
    a.edit(&id, 81.0, "2026-12-01");
    a.sync(&server);

    let (phone, edited) = (b.clone(), id.clone());
    server.interfere(move |method, _| {
        if method == "GET" {
            phone.edit(&edited, 82.0, "2026-12-01");
        }
        None
    });
    assert!(!b.sync(&server), "the local edit is later");
    assert_eq!(b.values(), [82.0]);

    let (phone, edited) = (b.clone(), id.clone());
    let mut value = 82.0;
    server.interfere(move |method, _| {
        if method == "PUT" && value < 84.0 {
            value += 1.0;
            phone.edit(&edited, value, "2026-12-01");
            let account = || -> Result<_, nextcloud::Error> { unreachable!() };
            assert_eq!(phone.syncer.run(&phone.db, account), None);
            assert!(phone.syncer.status(&phone.db).unwrap().running);
        }
        None
    });
    b.edit(&id, 82.5, "2026-12-01");
    b.sync(&server);
    let path = b.file("body-weight/2026-12.json");
    assert_eq!(server.entries(&path), [b.row(&id)]);
    assert_eq!(b.values(), [84.0]);
}

#[test]
fn a_folder_that_disappears_during_a_sync_is_made_again() {
    let (server, phone) = (Server::small(), Phone::new());
    phone.add(80.0, "2026-12-01");
    phone.sync(&server);
    phone.add(81.0, "2026-12-02");
    let files = server.files.clone();
    server.interfere(move |method, path| {
        if method == "MKCOL" && path.ends_with(".json") {
            files.lock().unwrap().nodes.clear();
        }
        None
    });
    phone.sync(&server);
    let path = phone.file("body-weight/2026-12.json");
    assert_eq!(server.entries(&path).len(), 2);
}

#[test]
fn another_size_with_the_same_etag_is_read() {
    let (server, a, b) = (Server::small(), Phone::new(), Phone::new());
    a.add(80.0, "2026-12-01");
    a.sync(&server);
    b.sync(&server);
    let path = a.file("body-weight/2026-12.json");
    let etag = server.etag(&path).unwrap();
    a.add(81.0, "2026-12-02");
    a.sync(&server);
    server.files.lock().unwrap().nodes.get_mut(&path).unwrap().0 = etag;
    assert!(b.sync(&server));
    assert_eq!(b.values(), [80.0, 81.0]);
}

#[test]
fn a_file_that_keeps_changing_is_left_alone() {
    let (server, phone) = (Server::small(), Phone::new());
    phone.add(80.0, "2026-12-01");
    phone.sync(&server);
    phone.add(81.0, "2026-12-01");
    server.interfere(|method, _| (method == "MOVE").then_some(412));
    let requests = server.requests(|| {
        assert_eq!(phone.run(&server).1.last_error, Some(Error::Server));
    });
    assert_eq!(requests.iter().filter(|r| r.starts_with("MOVE")).count(), 3);
}

#[test]
fn a_folder_with_too_many_files_does_not_block_the_others() {
    let (server, phone) = (Server::small(), Phone::new());
    let devices = [
        "00000000-0000-4000-8000-000000000000",
        &Uuid::new_v4().to_string(),
    ];
    let good = entry(80.0, "2026-12-01", devices[1]);
    server.put_entries(&format!("{}/body-weight/2026-12.json", devices[1]), &[good]);
    server.put(&format!("{}/body-weight/1900-01.json", devices[0]), b"[");
    let mut files = server.files.lock().unwrap();
    for month in 0..1200 {
        let (year, month) = (1900 + month / 12, month % 12 + 1);
        let path = format!("{}/body-weight/{year}-{month:02}.json", devices[0]);
        files
            .nodes
            .insert(path, ("\"1\"".into(), Some(b"[".into())));
    }
    drop(files);
    let requests = server.requests(|| {
        assert_eq!(phone.run(&server).1.skipped, 1200);
    });
    assert!(requests.len() < 1010, "{}", requests.len());
    assert_eq!(phone.values(), [80.0]);
}

#[test]
fn only_known_names_are_used() {
    let id = "7d4a9f52-58f5-4b57-8a43-0a5c3f1c9b11";
    for (folder, name, ours) in [
        ("", id, true),
        ("", &*id.to_uppercase(), true),
        ("", &*id.replace('-', ""), false),
        ("", &*format!("{{{id}}}"), false),
        ("", "Fitness", false),
        ("", "..", false),
        ("", "", false),
        (id, "body-weight", true),
        (id, "plans", true),
        (id, "workouts", true),
        (id, "settings", true),
        (id, "sleep", false),
        (&*format!("{id}/plans"), "starter-full-body.json", true),
        (&*format!("{id}/plans"), &*format!("{id}.json"), true),
        (&*format!("{id}/plans"), "..json", false),
        (&*format!("{id}/plans"), "a%2Fb.json", false),
        (&*format!("{id}/plans"), "sample", false),
        (&*format!("{id}/settings"), "current.json", true),
        (&*format!("{id}/settings"), "2026-12.json", false),
        (&*format!("{id}/workouts"), "2026-12.json", true),
        (&*format!("{id}/workouts"), "sample.json", false),
        (id, "body-weight%2F..", false),
        (id, "..", false),
        (&*format!("{id}/body-weight"), "2026-12.json", true),
        (&*format!("{id}/body-weight"), "2026-00.json", false),
        (&*format!("{id}/body-weight"), "2026-13.json", false),
        (&*format!("{id}/body-weight"), "2026-1.json", false),
        (&*format!("{id}/body-weight"), "2026-1x.json", false),
        (&*format!("{id}/body-weight"), "+026-12.json", false),
        (&*format!("{id}/body-weight"), "2026-12.json?a", false),
        (&*format!("{id}/body-weight"), "2026-12 (1).json", false),
        (&*format!("{id}/body-weight"), "..", false),
    ] {
        assert_eq!(is_ours(folder, name), ours, "{folder} {name}");
    }
}

/// Calls visit with every order of the numbers below count
fn orders(count: usize, chosen: &mut Vec<usize>, visit: &mut dyn FnMut(&[usize])) {
    if chosen.len() == count {
        visit(chosen);
    }
    for next in 0..count {
        if !chosen.contains(&next) {
            chosen.push(next);
            orders(count, chosen, visit);
            chosen.pop();
        }
    }
}

#[test]
fn files_can_arrive_in_any_order_or_be_missing() {
    let a = Phone::new();
    a.add(80.0, "2026-12-01");
    a.set_goal(75.0);
    a.save_plan("sample", "Plan");
    a.start("sample");
    a.finish();
    a.change(0, "lunge", true);
    a.set_exercise(5);
    let place = a.place();
    workouts::delete(&a.db(), "sample").unwrap();
    let deleted = a.everything();
    // After the deletion, so the plan has to come back
    a.log(&place, 8);
    let set = a.everything();
    let files = [
        (&deleted, &["plan"][..]),
        (&deleted, &["plan_round"]),
        (&set, &["logged_set"]),
        (&deleted, &["finished_workout", "workout_change"]),
        (&deleted, &["exercise_settings", "goal"]),
    ]
    .map(|(points, tables)| {
        let mut points = points.clone();
        points.retain(|point| Kind::of(point).is_some_and(|kind| tables.contains(&kind.table)));
        assert_eq!(points.len(), tables.len());
        points
    });

    let expected = a.active();
    orders(files.len(), &mut Vec::new(), &mut |order| {
        let phone = Phone::new();
        for file in order {
            let mut db = phone.db();
            let tx = db.transaction().unwrap();
            for point in &files[*file] {
                let parsed = Parsed::from_data_point(point).unwrap();
                assert!(parsed.merge(&tx).unwrap().is_some());
            }
            workouts::restore_trained_plans(&tx).unwrap();
            tx.commit().unwrap();
            drop(db);
            phone.everything();
        }
        assert_eq!(phone.active(), expected);
        assert_eq!(phone.everything().len(), 7);
    });
}

#[test]
fn a_broken_file_is_read_once_until_it_changes() {
    let (server, a, b) = (Server::small(), Phone::new(), Phone::new());
    a.add(80.0, "2026-12-01");
    a.sync(&server);
    let other = Uuid::new_v4();
    let path = format!("{other}/workouts/2026-12.json");
    server.put(&path, b"[{");
    assert_eq!(b.run(&server).1.skipped, 1);
    let requests = server.requests(|| assert_eq!(b.run(&server).1.skipped, 1));
    assert_eq!(requests, ["PROPFIND "]);

    server.put(&path, b"[]");
    b.sync(&server);
    server.put(&path, b"[{");
    assert_eq!(b.run(&server).1.skipped, 1);
    server.delete(&other.to_string());
    b.sync(&server);
}

#[test]
fn a_panic_does_not_stop_later_syncs() {
    let (server, phone) = (Server::small(), Phone::new());
    phone.add(80.0, "2026-12-01");
    let panics = || -> Result<_, nextcloud::Error> {
        let _db = lock(&phone.db);
        panic!("a test of a panic with the database locked")
    };
    assert_eq!(phone.syncer.run(&phone.db, panics), Some(Changes::new()));
    let status = phone.syncer.status(&phone.db).unwrap();
    assert_eq!(
        (status.running, status.last_error),
        (false, Some(Error::Storage))
    );
    assert!(phone.db.is_poisoned());
    phone.sync(&server);
}

#[test]
fn the_status_is_only_about_the_account_of_the_last_sync() {
    let (first, second, phone) = (Server::small(), Server::small(), Phone::new());
    first.put(&format!("{}/workouts/2026-12.json", Uuid::new_v4()), b"[{");
    let (_, status) = phone.run(&first);
    assert!(status.last_success.is_some() && status.skipped == 1);
    first.interfere(|_, _| Some(500));
    let (_, status) = phone.run(&first);
    assert!(
        status.last_success.is_some() && status.skipped == 1,
        "the same account"
    );

    second.interfere(|_, _| Some(500));
    let (_, status) = phone.run(&second);
    assert_eq!((status.last_success, status.skipped), (None, 0));

    first.interfere(|_, _| None);
    let (_, status) = phone.run(&first);
    assert!(status.last_success.is_some() && status.skipped == 1);
    let no_account = || Err(nextcloud::Error::Storage);
    phone.syncer.run(&phone.db, no_account).unwrap();
    let status = phone.syncer.status(&phone.db).unwrap();
    assert_eq!(status.last_error, Some(Error::Storage));
    assert_eq!((status.last_success, status.skipped), (None, 0));
}

/// 300 workouts of 20 sets
fn two_years() -> Phone {
    let phone = Phone::new();
    let mut plan = sample();
    plan["weeks"] = 12.into();
    let mut day = plan["schedule"][0]["days"][0].take();
    day.as_object_mut().unwrap().remove("weekday");
    plan["schedule"] = json!([{ "days": vec![day; 5] }]);
    phone.save(plan);
    phone
        .db()
        .execute_batch(
            "WITH RECURSIVE n(n) AS (SELECT 0 UNION ALL SELECT n + 1 FROM n WHERE n < 5)
             INSERT INTO plan_round (id, plan_id, created_at, changed_at, device_id)
             SELECT format('%08x-0000-4000-8000-000000000001', n), 'sample',
                    date('2025-01-01', (n * 120) || ' days') || 'T07:00:00.000Z',
                    date('2025-01-01', (n * 120) || ' days') || 'T07:00:00.000Z', id FROM n, device;
             WITH RECURSIVE n(n) AS (SELECT 0 UNION ALL SELECT n + 1 FROM n WHERE n < 299)
             INSERT INTO finished_workout
                 (id, round_id, week, day, created_at, changed_at, device_id)
             SELECT format('%08x-0000-4000-8000-000000000002', n),
                    format('%08x-0000-4000-8000-000000000001', n / 50),
                    n % 50 / 5 + 1, n % 5 + 1,
                    date('2025-01-01', (n * 12 / 5) || ' days') || 'T09:00:00.000Z',
                    date('2025-01-01', (n * 12 / 5) || ' days') || 'T09:00:00.000Z', id FROM n, device;
             WITH RECURSIVE s(n) AS (SELECT 0 UNION ALL SELECT n + 1 FROM s WHERE n < 19)
             INSERT INTO logged_set (id, round_id, week, day, item, exercise, reps, weight_kg,
                                     done_at, created_at, changed_at, device_id)
             SELECT format('%s-0000-4000-8000-%012x', substr(f.id, 1, 8), n + 16), round_id, week,
                    day, n / 4, 'squat', 8, 62.5, substr(created_at, 1, 11) || '09:00:00+01:00',
                    created_at, changed_at, device_id FROM finished_workout f, s;",
        )
        .unwrap();
    phone
}

/// The last of these rounds is over, so there is no workout for today.
fn log_one_more(phone: &Phone) {
    let place = json!({ "roundId": phone.active()["roundId"], "week": 11, "day": 1 });
    phone.log(&place, 8);
}

#[test]
fn two_years_of_workouts_are_a_file_a_month() {
    let (server, phone, new) = (Server::small(), two_years(), Phone::new());
    let first = server.requests(|| {
        phone.sync(&server);
    });
    let count = |requests: &[String], method: &str| {
        requests.iter().filter(|r| r.starts_with(method)).count()
    };
    assert_eq!(
        (count(&first, "PUT"), count(&first, "GET")),
        (24 + 1 + 2, 0),
        "two make their folder first"
    );
    phone.sync(&server);
    let restore = server.requests(|| {
        new.sync(&server);
    });
    assert_eq!(restore.len(), 4 + 24 + 1);
    assert_eq!(new.everything(), phone.everything());
    assert_eq!(new.everything().len(), 1 + 6 + 300 + 6000);

    // Like after the update to the version with migration 6
    phone.db().execute("DELETE FROM sync_remote", []).unwrap();
    let again = server.requests(|| {
        phone.sync(&server);
    });
    assert_eq!((count(&again, "PUT"), count(&again, "GET")), (0, 25));

    log_one_more(&phone);
    let one_set = server.requests(|| {
        phone.sync(&server);
    });
    assert_eq!((count(&one_set, "PUT"), count(&one_set, "GET")), (1, 0));
    assert_eq!(one_set.len(), 4, "{one_set:?}");
}

#[test]
#[ignore = "needs just test-sync"]
fn how_long_two_years_of_workouts_take() {
    let (server, phone, new) = (Server::nextcloud(0), two_years(), Phone::new());
    for (what, phone) in [
        ("first upload", &phone),
        ("after the upload", &phone),
        ("without changes", &phone),
        ("restore", &new),
    ] {
        let start = Instant::now();
        phone.run(&server);
        println!("{what}: {:?}", start.elapsed());
    }
    log_one_more(&phone);
    let start = Instant::now();
    phone.run(&server);
    println!("one more set: {:?}", start.elapsed());
    new.sync(&server);
    assert_eq!(new.everything(), phone.everything());
}

#[test]
fn another_account_is_only_reported_when_there_is_data() {
    let (first, mut second, phone) = (Server::small(), Server::small(), Phone::new());
    second.user.id = "someone else".into();
    let other = |server: &Server| {
        find_other_account(&phone.db(), &server.credentials, &server.user).unwrap()
    };
    assert_eq!(other(&second), None, "never synced");
    phone.sync(&first);
    assert_eq!(other(&second), None, "no data");
    let id = phone.add(80.0, "2026-12-01");
    let account = OtherAccount {
        server: first.credentials.server.to_string(),
        user_id: "two words".into(),
    };
    assert_eq!((other(&first), other(&second)), (None, Some(account)));
    phone.delete(&id);
    assert_eq!(other(&second), None);
}
