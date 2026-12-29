use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader},
    net::{TcpListener, TcpStream},
    sync::Arc,
    thread,
};

use serde_json::json;

use super::*;
use crate::{db, plan::tests::sample};

const ID: &str = "sample";
const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg"><path d="M0 0h9v9z"/></svg>"#;

#[derive(Clone)]
struct Answer {
    status: u16,
    location: String,
    body: Vec<u8>,
    /// How much of the body is sent before the connection breaks
    sent: usize,
}

/// Stands in for Hugging Face
pub struct Shelf {
    base: Url,
    files: Arc<Mutex<BTreeMap<String, Answer>>>,
    requests: Arc<Mutex<Vec<String>>>,
}

impl Shelf {
    pub fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/main/", listener.local_addr().unwrap());
        let shelf = Self {
            base: Url::parse(&base).unwrap(),
            files: Arc::default(),
            requests: Arc::default(),
        };
        let (files, requests) = (shelf.files.clone(), shelf.requests.clone());
        thread::spawn(move || {
            for stream in listener.incoming() {
                let _ = serve(stream.unwrap(), &files, &requests);
            }
        });
        shelf
    }

    fn answer(&self, path: &str, status: u16, location: &str, body: &[u8], sent: usize) {
        let answer = Answer {
            status,
            location: location.into(),
            body: body.into(),
            sent,
        };
        self.files.lock().unwrap().insert(path.into(), answer);
    }

    fn put(&self, path: &str, body: &[u8]) {
        self.answer(path, 200, "", body, body.len());
    }

    fn fail(&self, path: &str, status: u16) {
        self.answer(path, status, "", b"no", 2);
    }

    /// With this drawing for the plan's own exercise
    pub fn publish(&self, version: u32, title: &str, drawing: &str) {
        let mut plan = sample();
        plan["version"] = version.into();
        plan["title"] = title.into();
        plan["assets"][0]["sha256"] = hash(drawing.as_bytes()).into();
        plan["assets"][0]["size"] = drawing.len().into();
        self.put("plans/sample/assets/my-row-1.svg", drawing.as_bytes());
        self.put_plan(plan);
    }

    fn put_plan(&self, plan: Value) {
        let entry = |id: &str| {
            json!({ "id": id, "version": plan["version"], "title": plan["title"], "summary": "S",
                    "level": "beginner", "weeks": 3, "days_per_week": 2,
                    "path": format!("plans/{id}/plan.json") })
        };
        let catalog = json!({ "schema": 1, "plans": [entry(ID), entry("other")] });
        self.put(CATALOG, catalog.to_string().as_bytes());
        self.put("plans/sample/plan.json", plan.to_string().as_bytes());
    }

    pub fn requests(&self) -> Vec<String> {
        let requests = std::mem::take(&mut *self.requests.lock().unwrap());
        let path = |request: &String| request.split(' ').nth(1).unwrap().replace("/main/", "");
        requests.iter().map(path).collect()
    }
}

fn serve(
    stream: TcpStream,
    files: &Mutex<BTreeMap<String, Answer>>,
    requests: &Mutex<Vec<String>>,
) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream);
    let mut request = String::new();
    while !request.ends_with("\r\n\r\n") && reader.read_line(&mut request)? > 0 {}
    let path = request.split(' ').nth(1).unwrap().replace("/main/", "");
    requests.lock().unwrap().push(request);
    let answer = files.lock().unwrap().get(&path).cloned();
    let answer = answer.unwrap_or(Answer {
        status: 404,
        location: String::new(),
        body: Vec::new(),
        sent: 0,
    });
    let stream = reader.get_mut();
    write!(
        stream,
        "HTTP/1.1 {} Test\r\nLocation: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        answer.status,
        answer.location,
        answer.body.len()
    )?;
    stream.write_all(&answer.body[..answer.sent])
}

fn hash(file: &[u8]) -> String {
    let bytes = Sha256::digest(file);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The library of one phone, removed at the end of the test
pub struct Shop {
    pub library: Library,
}

impl Shop {
    pub fn new(shelf: &Shelf) -> Self {
        let dir = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let mut library = Library::new(dir, &open());
        library.base = shelf.base.clone();
        Self { library }
    }

    /// Like after a start of the app
    fn restart(&mut self, db: &Mutex<Connection>) {
        let base = self.library.base.clone();
        self.library = Library::new(self.library.dir.clone(), &lock(db));
        self.library.base = base;
    }

    /// Opens the library and installs the plan
    pub fn install(&self, db: &Mutex<Connection>) -> Result<(), Error> {
        assert_eq!(self.library.overview(db, true).unwrap().error, None);
        self.library.install(db, ID)
    }

    pub fn fetch(&self, db: &Mutex<Connection>) -> Result<bool, Error> {
        self.library.fetch_drawings(db)
    }

    pub fn drawing(&self, db: &Mutex<Connection>, plan: &str) -> Option<Vec<String>> {
        self.library.drawing(db, plan, "my-row")
    }

    fn installed(&self, db: &Mutex<Connection>) -> Option<Installed> {
        installed(&lock(db), ID).unwrap()
    }

    fn files(&self) -> Vec<String> {
        let Ok(files) = fs::read_dir(self.library.dir.join("assets")) else {
            return Vec::new();
        };
        let name = |file: std::io::Result<fs::DirEntry>| file.unwrap().file_name();
        files
            .map(|file| name(file).into_string().unwrap())
            .collect()
    }
}

impl Drop for Shop {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.library.dir);
    }
}

fn open() -> Connection {
    db::open(":memory:".as_ref()).unwrap()
}

fn setup() -> (Shelf, Shop, Mutex<Connection>) {
    let shelf = Shelf::new();
    shelf.publish(1, "Sample", SVG);
    let shop = Shop::new(&shelf);
    (shelf, shop, Mutex::new(open()))
}

fn titles(db: &Mutex<Connection>) -> Vec<String> {
    let plans = workouts::list(&lock(db)).unwrap();
    let title = |plan| {
        serde_json::to_value(plan).unwrap()["title"]
            .as_str()
            .unwrap()
            .into()
    };
    plans.into_iter().map(title).collect()
}

fn edit(db: &Mutex<Connection>, title: &str) {
    thread::sleep(Duration::from_millis(3));
    let mut plan = workouts::get(&lock(db), ID).unwrap();
    plan.title = title.into();
    workouts::save(&lock(db), plan).unwrap();
}

pub fn data_url(svg: &str) -> String {
    format!("data:image/svg+xml;base64,{}", BASE64_STANDARD.encode(svg))
}

#[test]
fn a_plan_works_offline_with_its_own_exercise_and_drawing() {
    let (shelf, mut shop, db) = setup();
    let empty = shop.library.overview(&db, false).unwrap();
    assert!(empty.plans.is_empty() && empty.error.is_none());
    assert_eq!(
        shelf.requests(),
        [""; 0],
        "nothing before the user opens it"
    );

    let library = shop.library.overview(&db, true).unwrap();
    assert_eq!(library.plans.len(), 2);
    assert!(library.plans[0].installed.is_none());
    let preview = shop.library.plan(&shop.library.find(ID).unwrap()).unwrap();
    assert_eq!(preview.exercises[0].name, "My row");
    assert_eq!((titles(&db), shop.files()), (vec![], vec![]));

    shop.library.install(&db, ID).unwrap();
    for request in shelf.requests.lock().unwrap().iter() {
        let request = request.to_lowercase();
        let headers = request.lines().skip(1).filter(|line| !line.is_empty());
        let names: Vec<_> = headers
            .map(|line| line.split(':').next().unwrap())
            .collect();
        let known = [
            "accept",
            "host",
            "user-agent",
            "connection",
            "accept-encoding",
        ];
        assert!(names.iter().all(|name| known.contains(name)), "{names:?}");
        assert!(request.contains("user-agent: nextcloud-fitness\r\n"));
    }

    let all: Vec<_> = shelf.files.lock().unwrap().keys().cloned().collect();
    for path in all {
        shelf.fail(&path, 500);
    }
    shop.restart(&db);
    let library = shop.library.overview(&db, true).unwrap();
    assert_eq!(library.error, Some(Error::Server));
    let expected = Installed {
        version: 1,
        edited: false,
        following: false,
    };
    assert_eq!(library.plans[0].installed, Some(expected));
    workouts::start(&lock(&db), ID).unwrap();
    assert!(workouts::active(&lock(&db)).unwrap().is_some());
    assert_eq!(shop.drawing(&db, ID), Some(vec![data_url(SVG)]));
    assert_eq!(shop.library.drawing(&db, ID, "squat"), None);
    assert_eq!(shop.library.drawing(&db, "other", "my-row"), None);
    let json = serde_json::to_value(&library).unwrap();
    assert_eq!(json["plans"][0]["days_per_week"], 2);
    assert_eq!(json["plans"][0]["installed"]["version"], 1);
    assert_eq!(
        (&json["plans"][1]["installed"], &json["error"]),
        (&Value::Null, &json!("server"))
    );
}

#[test]
fn a_failed_download_installs_nothing_and_can_be_repeated() {
    let asset = "plans/sample/assets/my-row-1.svg";
    let same_size = "x".repeat(SVG.len());
    let big = vec![b' '; MAX_JSON as usize + 1];
    type Break<'a> = Box<dyn Fn(&Shelf) + 'a>;
    let breaks: [(&str, Error, Break); 12] = [
        ("404", Error::Server, Box::new(|s| s.fail(asset, 404))),
        ("500", Error::Server, Box::new(|s| s.fail(asset, 500))),
        (
            "plan 404",
            Error::Server,
            Box::new(|s| s.fail("plans/sample/plan.json", 404)),
        ),
        (
            "cut off",
            Error::Offline,
            Box::new(|s| s.answer(asset, 200, "", SVG.as_bytes(), 20)),
        ),
        (
            "no answer",
            Error::Offline,
            Box::new(|s| {
                s.answer("plans/sample/plan.json", 200, "", b"{\"schema\"", 3);
            }),
        ),
        (
            "wrong hash",
            Error::Invalid,
            Box::new(|s| s.put(asset, same_size.as_bytes())),
        ),
        (
            "too long",
            Error::Invalid,
            Box::new(|s| s.put(asset, format!("{SVG} ").as_bytes())),
        ),
        (
            "too short",
            Error::Invalid,
            Box::new(|s| s.put(asset, &SVG.as_bytes()[1..])),
        ),
        (
            "too large",
            Error::Invalid,
            Box::new(|s| s.put("plans/sample/plan.json", &big)),
        ),
        (
            "other host",
            Error::Server,
            Box::new(|s| {
                let other = s.base.as_str().replace("127.0.0.1", "localhost");
                s.put("moved.svg", SVG.as_bytes());
                s.answer(asset, 302, &format!("{other}moved.svg"), b"", 0);
            }),
        ),
        (
            "loop",
            Error::Server,
            Box::new(|s| s.answer(asset, 302, "my-row-1.svg", b"", 0)),
        ),
        (
            "nowhere",
            Error::Server,
            Box::new(|s| s.answer(asset, 302, "http://[", b"", 0)),
        ),
    ];
    for (what, error, break_it) in breaks {
        let (shelf, mut shop, db) = setup();
        break_it(&shelf);
        assert_eq!(shop.install(&db), Err(error), "{what}");
        assert!(titles(&db).is_empty() && shop.files().is_empty(), "{what}");
        if what == "other host" {
            assert!(!shelf.requests().contains(&"moved.svg".to_string()));
        }
        shop.restart(&db);
        shelf.publish(1, "Sample", SVG);
        shop.install(&db).unwrap();
        assert_eq!(shop.drawing(&db, ID), Some(vec![data_url(SVG)]), "{what}");
    }
}

#[test]
fn without_a_connection_the_last_catalog_stays() {
    let (shelf, shop, db) = setup();
    shop.library.overview(&db, true).unwrap();
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let mut offline = Shop::new(&shelf);
    offline.library.base.set_port(Some(port)).unwrap();
    let library = offline.library.overview(&db, true).unwrap();
    assert!(library.plans.is_empty() && library.error == Some(Error::Offline));

    for bad in [&b"{"[..], b"[]", br#"{"schema":2,"plans":[]}"#] {
        shelf.put(CATALOG, bad);
        let library = shop.library.overview(&db, true).unwrap();
        assert_eq!(
            (library.plans.len(), library.error),
            (2, Some(Error::Invalid))
        );
    }
}

#[test]
fn exercises_are_refreshed_once_a_day_and_the_last_good_list_stays() {
    let (shelf, shop, _) = setup();
    let list = |video: &str| {
        let row = json!({ "id": "row", "name": "Row", "youtube_id": video, "steps": ["Pull"] });
        let bad = json!({ "id": "bad", "youtube_id": "a/../../b?c" });
        let wrong = json!({ "id": "wrong", "steps": "Pull" });
        json!({ "schema": 1, "exercises": [row, bad, wrong] }).to_string()
    };
    let videos = || {
        let exercises = shop.library.exercises().into_iter();
        exercises
            .map(|exercise| (exercise.id, exercise.youtube_id.unwrap()))
            .collect::<Vec<_>>()
    };
    let wait = |time: Duration| {
        let file = fs::File::options()
            .write(true)
            .open(shop.library.dir.join(EXERCISES));
        let time = std::time::SystemTime::now() - time;
        file.unwrap().set_modified(time).unwrap();
    };
    let row = |video: &str| vec![("row".to_owned(), video.to_owned())];
    assert!(shop.library.refresh_exercises().is_err() && videos().is_empty());

    shelf.put(EXERCISES, list("abc-DEF_123").as_bytes());
    shop.library.refresh_exercises().unwrap();
    assert_eq!(videos(), row("abc-DEF_123"));

    shelf.put(EXERCISES, list("new-DEF_123").as_bytes());
    shelf.requests();
    shop.library.refresh_exercises().unwrap();
    assert!(shelf.requests().is_empty());
    wait(DAY);
    shop.library.refresh_exercises().unwrap();
    assert_eq!(videos(), row("new-DEF_123"));

    wait(DAY);
    shelf.put(EXERCISES, br#"{"schema":2,"exercises":[]}"#);
    assert_eq!(shop.library.refresh_exercises(), Err(Error::Invalid));
    assert_eq!(videos(), row("new-DEF_123"));
}

#[test]
fn a_plan_that_breaks_a_rule_is_refused() {
    let own = "/exercises/0/frames/0";
    let asset = "/assets/0/path";
    for (path, wrong) in [
        ("/id", json!("other")),
        ("/version", json!(2)),
        ("/schema", json!(2)),
        ("/weeks", json!(53)),
        ("/schedule", json!([])),
        ("/schedule/0/days/0/items/0/sets", json!(0)),
        (asset, json!("../my-row-1.svg")),
        (asset, json!("assets/../../my-row-1.svg")),
        (asset, json!("/etc/my-row-1.svg")),
        (asset, json!("assets\\my-row-1.svg")),
        (asset, json!("C:\\my-row-1.svg")),
        (asset, json!("https://example.com/my-row-1.svg")),
        (asset, json!("assets/my-row-1.html")),
        (asset, json!("assets/%2e%2e.svg")),
        ("/assets/0/sha256", json!("../../fitness.db")),
        ("/assets/0/size", json!(5_242_881)),
        (own, json!("assets/not-listed.svg")),
        ("/assets", json!([])),
    ] {
        let (shelf, shop, db) = setup();
        shop.library.overview(&db, true).unwrap();
        let file = shelf.files.lock().unwrap()["plans/sample/plan.json"]
            .body
            .clone();
        let mut plan: Value = serde_json::from_slice(&file).unwrap();
        *plan.pointer_mut(path).unwrap() = wrong.clone();
        shelf.put("plans/sample/plan.json", plan.to_string().as_bytes());
        shelf.requests();
        assert_eq!(
            shop.library.install(&db, ID),
            Err(Error::Invalid),
            "{path} {wrong}"
        );
        assert_eq!(shelf.requests(), ["plans/sample/plan.json"]);
        assert!(titles(&db).is_empty() && shop.files().is_empty());
    }

    let (shelf, shop, db) = setup();
    let mut plan = sample();
    let asset = |n: usize, size: u32| json!({ "path": format!("assets/a{n}.svg"), "sha256": hash(b"a"), "size": size });
    for (count, size) in [(MAX_ASSETS + 1, 1), (11, 5_242_880)] {
        plan["assets"] = (0..count).map(|n| asset(n, size)).collect();
        plan["exercises"][0]["frames"][0] = "assets/a0.svg".into();
        shelf.put_plan(plan.clone());
        assert_eq!(shop.install(&db), Err(Error::Invalid));
    }
    assert_eq!(shop.library.install(&db, "unknown"), Err(Error::Invalid));
}

#[test]
fn bad_plans_in_the_catalog_are_left_out() {
    let good = json!({ "id": "good", "version": 1, "title": "T", "summary": "S",
                       "level": "beginner", "weeks": 4, "days_per_week": 3, "new_field": 1,
                       "path": "plans/good/plan.json" });
    let mut plans = vec![good.clone(), good.clone(), Value::Null];
    let uuid = Uuid::new_v4().to_string();
    for (field, wrong) in [
        ("id", json!("../x")),
        ("id", json!(uuid)),
        ("path", json!("../secret.json")),
        ("path", json!("plans/other/plan.json")),
        ("version", json!(0)),
        ("weeks", json!("4")),
        ("title", json!("")),
        ("level", json!("expert")),
    ] {
        let mut plan = good.clone();
        plan["id"] = format!("bad-{}", plans.len()).into();
        plan["path"] = format!("plans/bad-{}/plan.json", plans.len()).into();
        plan[field] = wrong;
        if plan["id"] == uuid.as_str() {
            plan["path"] = format!("plans/{uuid}/plan.json").into();
        }
        plans.push(plan);
    }
    let catalog = json!({ "schema": 1, "plans": plans }).to_string();
    let left = parse_catalog(catalog.as_bytes()).unwrap();
    assert_eq!(
        left.iter().map(|plan| &plan.id).collect::<Vec<_>>(),
        ["good"]
    );
}

#[test]
fn only_hugging_face_and_its_cdn_are_asked() {
    let library = Library::new(std::env::temp_dir().join("unused"), &open());
    for (url, allowed) in [
        ("https://huggingface.co/api/resolve-cache/a", true),
        ("https://us.aws.cdn.hf.co/xet-bridge-us/a?b=c", true),
        ("http://huggingface.co/a", false),
        ("http://us.aws.cdn.hf.co/a", false),
        ("https://us.aws.cdn.hf.co:8443/a", false),
        ("https://huggingface.co:8443/a", false),
        ("https://huggingface.co.example.com/a", false),
        ("https://hf.co.example.com/a", false),
        ("https://evilhf.co/a", false),
        ("https://huggingface.co@example.com/a", false),
        ("file:///etc/passwd", false),
    ] {
        assert_eq!(library.allows(&Url::parse(url).unwrap()), allowed, "{url}");
    }
}

#[test]
fn a_redirect_on_the_same_host_is_followed() {
    let (shelf, shop, db) = setup();
    let asset = "plans/sample/assets/my-row-1.svg";
    shelf.put("cache/drawing", SVG.as_bytes());
    shelf.answer(asset, 307, "/main/cache/drawing", b"moved", 5);
    shop.install(&db).unwrap();
    assert_eq!(shop.drawing(&db, ID), Some(vec![data_url(SVG)]));
}

#[test]
fn leftovers_are_removed_and_a_link_is_never_followed() {
    let (_shelf, mut shop, db) = setup();
    let assets = shop.library.dir.join("assets");
    fs::create_dir_all(&assets).unwrap();
    let outside = shop.library.dir.join("outside");
    fs::write(&outside, "mine").unwrap();
    let file = format!("{}.svg", hash(SVG.as_bytes()));
    for name in [file.clone(), format!("{file}.part")] {
        std::os::unix::fs::symlink(&outside, assets.join(name)).unwrap();
    }
    shop.install(&db).unwrap();
    assert_eq!(fs::read(&outside).unwrap(), b"mine");
    assert_eq!(
        (shop.files(), shop.drawing(&db, ID)),
        (vec![file.clone()], Some(vec![data_url(SVG)]))
    );

    // Like when the app stops during another download
    fs::write(assets.join(format!("{}.svg", hash(b"new"))), "new").unwrap();
    fs::write(assets.join(format!("{file}.part")), "ne").unwrap();
    shop.restart(&db);
    assert_eq!(shop.files(), std::slice::from_ref(&file));

    workouts::delete(&lock(&db), ID).unwrap();
    shop.restart(&db);
    assert_eq!(shop.files(), [file], "a sync can bring the plan back");
    let old = "UPDATE plan SET changed_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-31 days')";
    lock(&db).execute(old, []).unwrap();
    shop.restart(&db);
    assert!(shop.files().is_empty());
}

#[test]
fn an_update_keeps_what_the_user_changed_as_a_separate_plan() {
    let (shelf, shop, db) = setup();
    shop.install(&db).unwrap();
    let requests = shelf.requests().len();
    shop.install(&db).unwrap();
    assert_eq!(
        (requests, shelf.requests().len()),
        (3, 1),
        "only the catalog"
    );

    let settings = workouts::Settings {
        reps: Some(5),
        weight_kg: Some(62.5),
        rest_seconds: None,
    };
    workouts::save_settings(&lock(&db), "squat", settings).unwrap();
    shelf.publish(2, "Second", SVG);
    shop.install(&db).unwrap();
    assert_eq!(titles(&db), ["Second"], "not edited, so no copy");
    workouts::start(&lock(&db), ID).unwrap();
    let active = serde_json::to_value(workouts::active(&lock(&db)).unwrap()).unwrap();
    assert_eq!(active["workout"]["items"][0]["own"]["weightKg"], 62.5);
    let other = workouts::save(&lock(&db), serde_json::from_value(own_plan()).unwrap()).unwrap();
    thread::sleep(Duration::from_millis(3));
    workouts::start(&lock(&db), &other).unwrap();

    let long = "x".repeat(60);
    edit(&db, &long);
    let state = shop.installed(&db).unwrap();
    assert!(state.edited && !state.following);
    let new = SVG.replace('9', "8");
    shelf.publish(3, "Third", &new);
    shop.install(&db).unwrap();
    let mine = format!("{} (my version)", "x".repeat(47));
    let mut left = titles(&db);
    left.sort();
    assert_eq!(left, ["Own", "Third", &mine]);
    let query = "SELECT id FROM plan WHERE body ->> 'title' = ?1";
    let copy: String = lock(&db)
        .query_row(query, [&mine], |row| row.get(0))
        .unwrap();
    assert!(!is_library(&copy));
    assert_eq!(
        shop.drawing(&db, &copy),
        Some(vec![data_url(SVG)]),
        "its old drawing"
    );
    assert_eq!(shop.drawing(&db, ID), Some(vec![data_url(&new)]));
    assert!(!shop.installed(&db).unwrap().edited);
}

fn own_plan() -> Value {
    let mut plan = sample();
    plan["id"] = "".into();
    plan["title"] = "Own".into();
    plan
}

#[test]
fn a_plan_that_is_followed_is_not_updated_until_it_is_finished() {
    let (shelf, shop, db) = setup();
    shop.install(&db).unwrap();
    workouts::start(&lock(&db), ID).unwrap();
    shelf.publish(2, "Second", SVG);
    assert_eq!(shop.install(&db), Err(Error::Following));
    assert_eq!(titles(&db), ["Sample"]);
    assert!(shop.installed(&db).unwrap().following);

    loop {
        let active = workouts::active(&lock(&db)).unwrap();
        let active = serde_json::to_value(active).unwrap();
        let workout = &active["workout"];
        if workout.is_null() {
            break;
        }
        let number = |name: &str| workout[name].as_u64().unwrap() as u32;
        let round = active["roundId"].as_str().unwrap();
        workouts::finish(&lock(&db), round, number("week"), number("day")).unwrap();
    }
    shop.install(&db).unwrap();
    assert_eq!(titles(&db), ["Second"]);
}

#[test]
fn a_round_started_during_the_download_also_stops_the_update() {
    let (shelf, shop, db) = setup();
    shop.install(&db).unwrap();
    shelf.publish(2, "Second", SVG);
    shop.library.overview(&db, true).unwrap();
    let summary = shop.library.find(ID).unwrap();
    assert_eq!(can_install(&lock(&db), &summary), Ok(true));
    workouts::start(&lock(&db), ID).unwrap();
    assert_eq!(can_install(&lock(&db), &summary), Err(Error::Following));
    workouts::delete(&lock(&db), ID).unwrap();
    shop.library.install(&db, ID).unwrap();
    assert_eq!(
        titles(&db),
        ["Second"],
        "a deleted plan can be installed again"
    );
}

#[test]
fn drawings_that_are_gone_are_asked_once_and_a_broken_connection_again() {
    let (shelf, mut shop, db) = setup();
    shop.install(&db).unwrap();
    fs::remove_dir_all(shop.library.dir.join("assets")).unwrap();
    let asset = "plans/sample/assets/my-row-1.svg";
    assert_eq!(shop.drawing(&db, ID), None);
    shelf.answer(asset, 200, "", SVG.as_bytes(), 9);
    assert_eq!(shop.fetch(&db), Err(Error::Offline));
    shelf.requests();
    shelf.put(asset, b"another drawing");
    assert_eq!((shop.fetch(&db), shop.fetch(&db)), (Ok(false), Ok(false)));
    assert_eq!(shelf.requests(), [asset]);

    shelf.put(asset, SVG.as_bytes());
    shop.restart(&db);
    assert_eq!((shop.fetch(&db), shop.fetch(&db)), (Ok(true), Ok(false)));
    assert_eq!(shelf.requests(), [asset]);
    assert_eq!(shop.drawing(&db, ID), Some(vec![data_url(SVG)]));
}

#[test]
#[ignore = "reads the public dataset"]
fn the_published_plans_are_valid() {
    let dir = std::env::temp_dir().join(Uuid::new_v4().to_string());
    let shop = Shop {
        library: Library::new(dir, &open()),
    };
    let library = shop.library.overview(&Mutex::new(open()), true).unwrap();
    assert_eq!(library.error, None);
    assert!(!library.plans.is_empty());
    for LibraryPlan { summary, .. } in library.plans {
        shop.library.plan(&summary).unwrap();
    }
}
