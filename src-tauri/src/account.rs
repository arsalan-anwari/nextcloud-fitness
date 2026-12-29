use std::{
    sync::{
        Arc, Mutex, MutexGuard,
        mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel},
    },
    thread,
    time::{Duration, SystemTime},
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State, Url, async_runtime::spawn_blocking};
use tauri_plugin_nextcloud_login::Device;
use ureq::Agent;

use crate::nextcloud::{self, Credentials, Error, User};

/// How long Nextcloud keeps a login open
const LIFETIME: Duration = Duration::from_secs(20 * 60);
const INTERVAL: Duration = Duration::from_millis(if cfg!(test) { 10 } else { 2000 });

pub struct Accounts {
    agent: Agent,
    device: Arc<dyn Device>,
    /// The login that is running. Dropping the sender cancels it.
    login: Mutex<Option<Sender<()>>>,
}

/// Without a user the login was not finished, which counts as signed out.
#[derive(Deserialize, Serialize)]
struct Stored {
    credentials: Credentials,
    user: Option<User>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Status {
    SignedOut,
    SigningIn,
    SignedIn {
        server: Url,
        user_id: String,
        display_name: String,
    },
}

#[tauri::command(async)]
pub fn account_status(accounts: State<Accounts>) -> Result<Status, Error> {
    accounts.status()
}

#[tauri::command]
pub async fn start_login(app: AppHandle, server: String) -> Result<Status, Error> {
    let server = nextcloud::parse_server(&server)?;
    spawn_blocking(move || app.state::<Accounts>().login(&server))
        .await
        .unwrap_or(Err(Error::Cancelled))
}

#[tauri::command(async)]
pub fn cancel_login(accounts: State<Accounts>) {
    accounts.cancel();
}

#[tauri::command(async)]
pub fn sign_out(accounts: State<Accounts>) -> Result<bool, Error> {
    accounts.sign_out()
}

impl Accounts {
    pub fn new(agent: Agent, device: Arc<dyn Device>) -> Self {
        Self {
            agent,
            device,
            login: Mutex::new(None),
        }
    }

    /// For requests to the server, together with nextcloud::signed
    pub fn credentials(&self) -> Result<(Credentials, User), Error> {
        match self.load()? {
            Some(Stored {
                credentials,
                user: Some(user),
            }) => Ok((credentials, user)),
            _ => Err(Error::SignedOut),
        }
    }

    fn status(&self) -> Result<Status, Error> {
        let running = self.lock();
        if running.is_some() {
            return Ok(Status::SigningIn);
        }
        match self.credentials() {
            Ok((credentials, user)) => Ok(signed_in(credentials.server, user)),
            Err(Error::SignedOut) => {
                self.drop_unfinished();
                Ok(Status::SignedOut)
            }
            Err(error) => Err(error),
        }
    }

    fn login(&self, server: &Url) -> Result<Status, Error> {
        let (sender, cancelled) = channel();
        {
            let mut running = self.lock();
            if running.is_some() {
                return Err(Error::Busy);
            }
            *running = Some(sender);
        }
        let result = self.run(server, &cancelled);
        let mut running = self.lock();
        // After a cancel the next login may already be running.
        if !is_cancelled(&cancelled) {
            *running = None;
            if result.is_err() {
                self.drop_unfinished();
            }
        }
        result
    }

    fn run(&self, server: &Url, cancelled: &Receiver<()>) -> Result<Status, Error> {
        let started = nextcloud::start(&self.agent, server)?;
        if is_cancelled(cancelled) {
            return Err(Error::Cancelled);
        }
        self.device
            .open(started.login.as_str())
            .map_err(|_| Error::NoBrowser)?;
        let credentials = retry(cancelled, LIFETIME, || {
            nextcloud::poll(&self.agent, server, &started)
        })?;
        self.finish(cancelled, &credentials)
            .inspect_err(|_| self.revoke_later(credentials.clone()))
    }

    fn finish(&self, cancelled: &Receiver<()>, credentials: &Credentials) -> Result<Status, Error> {
        let mut stored = Stored {
            credentials: credentials.clone(),
            user: None,
        };
        let replaced = self.save(cancelled, &stored)?;
        if let Some(old) = replaced {
            self.revoke_later(old.credentials);
        }
        let user = retry(cancelled, LIFETIME, || {
            nextcloud::user(&self.agent, credentials).map(Some)
        })?;
        stored.user = Some(user.clone());
        self.save(cancelled, &stored)?;
        Ok(signed_in(stored.credentials.server, user))
    }

    fn cancel(&self) {
        let mut running = self.lock();
        if running.take().is_some() {
            self.drop_unfinished();
        }
    }

    /// False when the app password may still work on the server
    fn sign_out(&self) -> Result<bool, Error> {
        let (stored, cleared) = {
            let mut running = self.lock();
            *running = None;
            (self.load(), self.device.clear())
        };
        let revoked = match stored {
            Ok(Some(stored)) => nextcloud::revoke(&self.agent, &stored.credentials),
            _ => false,
        };
        cleared.map_err(|_| Error::Storage)?;
        Ok(revoked)
    }

    fn lock(&self) -> MutexGuard<'_, Option<Sender<()>>> {
        self.login.lock().unwrap()
    }

    fn load(&self) -> Result<Option<Stored>, Error> {
        let data = self.device.load().map_err(|_| Error::Storage)?;
        Ok(data.and_then(|data| serde_json::from_str(&data).ok()))
    }

    /// Returns what was stored before
    fn save(&self, cancelled: &Receiver<()>, stored: &Stored) -> Result<Option<Stored>, Error> {
        let _running = self.lock();
        if is_cancelled(cancelled) {
            return Err(Error::Cancelled);
        }
        let old = self.load().ok().flatten();
        serde_json::to_string(stored)
            .map_err(|_| Error::Storage)
            .and_then(|data| self.device.save(&data).map_err(|_| Error::Storage))?;
        Ok(old)
    }

    /// Only call this while holding the lock
    fn drop_unfinished(&self) {
        if let Ok(Some(Stored {
            credentials,
            user: None,
        })) = self.load()
            && self.device.clear().is_ok()
        {
            self.revoke_later(credentials);
        }
    }

    fn revoke_later(&self, credentials: Credentials) {
        let agent = self.agent.clone();
        thread::spawn(move || nextcloud::revoke(&agent, &credentials));
    }
}

fn signed_in(server: Url, user: User) -> Status {
    Status::SignedIn {
        server,
        user_id: user.id,
        display_name: user.display_name,
    }
}

fn is_cancelled(cancelled: &Receiver<()>) -> bool {
    cancelled.try_recv() == Err(TryRecvError::Disconnected)
}

fn retry<T>(
    cancelled: &Receiver<()>,
    lifetime: Duration,
    mut attempt: impl FnMut() -> Result<Option<T>, Error>,
) -> Result<T, Error> {
    // The wall clock, because the monotonic one stops while the phone sleeps.
    let deadline = SystemTime::now() + lifetime;
    loop {
        let failure = match attempt() {
            Ok(Some(value)) => return Ok(value),
            Ok(None) => Error::Expired,
            Err(error @ (Error::Unreachable | Error::Certificate)) => error,
            Err(error) => return Err(error),
        };
        if SystemTime::now() >= deadline {
            return Err(failure);
        }
        if cancelled.recv_timeout(INTERVAL) == Err(RecvTimeoutError::Disconnected) {
            return Err(Error::Cancelled);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
        sync::atomic::{AtomicBool, Ordering},
    };

    use super::*;

    const PASSWORD: &str = "hunter2-app-password";

    #[derive(Default)]
    struct Phone {
        data: Mutex<Option<String>>,
        opened: Mutex<Vec<String>>,
        broken: AtomicBool,
    }

    impl Device for Phone {
        fn load(&self) -> tauri_plugin_nextcloud_login::Result<Option<String>> {
            Ok(self.data.lock().unwrap().clone())
        }

        fn save(&self, data: &str) -> tauri_plugin_nextcloud_login::Result<()> {
            if self.broken.load(Ordering::Relaxed) {
                return Err(format!("could not write {data}").into());
            }
            *self.data.lock().unwrap() = Some(data.into());
            Ok(())
        }

        fn clear(&self) -> tauri_plugin_nextcloud_login::Result<()> {
            *self.data.lock().unwrap() = None;
            Ok(())
        }

        fn open(&self, url: &str) -> tauri_plugin_nextcloud_login::Result<()> {
            self.opened.lock().unwrap().push(url.into());
            Ok(())
        }
    }

    struct Setup {
        accounts: Arc<Accounts>,
        phone: Arc<Phone>,
        server: Url,
        requests: Arc<Mutex<Vec<String>>>,
    }

    impl Setup {
        fn login(&self) -> Result<Status, Error> {
            self.accounts.login(&self.server)
        }

        fn count(&self, start: &str) -> usize {
            let requests = self.requests.lock().unwrap();
            requests.iter().filter(|r| r.starts_with(start)).count()
        }

        fn wait_for(&self, start: &str) {
            for _ in 0..500 {
                if self.count(start) > 0 {
                    return;
                }
                thread::sleep(Duration::from_millis(10));
            }
            panic!("no request {start}");
        }
    }

    /// The answers get the origin, the request line and how often it came before. None hangs up.
    fn setup(
        answer: impl Fn(&str, &str, usize) -> Option<(u16, String)> + Send + 'static,
    ) -> Setup {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let server = Url::parse(&format!("{origin}/cloud/")).unwrap();
        let requests = Arc::new(Mutex::new(Vec::<String>::new()));
        let seen = requests.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let mut reader = BufReader::new(stream.unwrap());
                let mut request = String::new();
                while !request.ends_with("\r\n\r\n") && reader.read_line(&mut request).unwrap() > 0
                {
                }
                let length = request
                    .to_lowercase()
                    .lines()
                    .find_map(|line| line.strip_prefix("content-length: ")?.parse().ok())
                    .unwrap_or(0);
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                request.push_str(&String::from_utf8(body).unwrap());

                let line = request.lines().next().unwrap_or_default().to_string();
                let before = {
                    let mut seen = seen.lock().unwrap();
                    let before = seen.iter().filter(|r| r.starts_with(&line)).count();
                    seen.push(request);
                    before
                };
                if let Some((status, body)) = answer(&origin, &line, before) {
                    let _ = write!(
                        reader.get_mut(),
                        "HTTP/1.1 {status} Test\r\nLocation: {origin}/elsewhere\r\n\
                         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                }
            }
        });
        let phone = Arc::new(Phone::default());
        Setup {
            accounts: Arc::new(Accounts::new(nextcloud::agent(false), phone.clone())),
            phone,
            server,
            requests,
        }
    }

    fn started(origin: &str) -> Option<(u16, String)> {
        let body = format!(
            r#"{{"poll":{{"token":"poll-token","endpoint":"{origin}/cloud/login/v2/poll"}},
                "login":"{origin}/cloud/login/v2/flow/abc"}}"#
        );
        Some((200, body))
    }

    fn granted() -> Option<(u16, String)> {
        let body = format!(
            r#"{{"server":"http://elsewhere.example","loginName":"me@example.com",
                "appPassword":"{PASSWORD}"}}"#
        );
        Some((200, body))
    }

    fn nextcloud(origin: &str, line: &str, before: usize) -> Option<(u16, String)> {
        match (line.split(' ').nth(1).unwrap(), before) {
            ("/cloud/index.php/login/v2", _) => started(origin),
            ("/cloud/login/v2/poll", 0) => Some((404, "[]".into())),
            ("/cloud/login/v2/poll", 1) => None,
            ("/cloud/login/v2/poll", 2) => Some((503, String::new())),
            ("/cloud/login/v2/poll", 3) => granted(),
            ("/cloud/ocs/v1.php/cloud/user?format=json", 0) => None,
            ("/cloud/ocs/v1.php/cloud/user?format=json", _) => Some((
                200,
                r#"{"ocs":{"data":{"id":"me","display-name":"Me Myself"}}}"#.into(),
            )),
            ("/cloud/ocs/v2.php/core/apppassword", 0) => Some((200, String::new())),
            ("/cloud/ocs/v2.php/core/apppassword", _) => Some((401, String::new())),
            _ => Some((404, String::new())),
        }
    }

    #[test]
    fn signs_in_through_errors_and_out_again() {
        let setup = setup(nextcloud);
        assert_eq!(setup.accounts.status(), Ok(Status::SignedOut));
        assert_eq!(
            setup.accounts.credentials().unwrap_err(),
            Error::SignedOut,
            "nothing stored yet"
        );

        let status = setup.login().unwrap();
        assert_eq!(
            status,
            Status::SignedIn {
                server: setup.server.clone(),
                user_id: "me".into(),
                display_name: "Me Myself".into(),
            }
        );
        assert_eq!(setup.accounts.status().unwrap(), status);
        assert_eq!(setup.count("POST /cloud/login/v2/poll"), 4);
        let page = setup.server.join("login/v2/flow/abc").unwrap().to_string();
        assert_eq!(*setup.phone.opened.lock().unwrap(), [page]);
        for request in setup.requests.lock().unwrap().iter() {
            assert!(request.contains("nextcloud-fitness"), "{request}");
        }

        let (credentials, user) = setup.accounts.credentials().unwrap();
        assert_eq!(credentials.login_name, "me@example.com");
        assert_eq!(user.id, "me");
        assert!(setup.phone.load().unwrap().unwrap().contains(PASSWORD));
        for text in [
            format!("{credentials:?}"),
            format!("{status:?}"),
            serde_json::to_string(&status).unwrap(),
        ] {
            assert!(!text.contains(PASSWORD), "{text}");
        }

        assert_eq!(setup.accounts.sign_out(), Ok(true));
        assert_eq!(setup.phone.load().unwrap(), None);
        assert_eq!(setup.accounts.status(), Ok(Status::SignedOut));
    }

    #[test]
    fn errors_do_not_contain_the_password() {
        for body in [
            format!(r#"{{"loginName":"me","appPassword":["{PASSWORD}"]}}"#),
            format!(r#"{{"loginName":"me","appPassword":"{PASSWORD}""#),
            format!(r#""{PASSWORD}""#),
        ] {
            let setup = setup(move |origin, line, _| match line {
                l if l.contains("/poll") => Some((200, body.clone())),
                _ => started(origin),
            });
            let error = setup.login().unwrap_err();
            assert_eq!(error, Error::NotNextcloud);
            assert!(!format!("{error:?}").contains(PASSWORD));
            assert_eq!(serde_json::to_string(&error).unwrap(), "\"notNextcloud\"");
        }
    }

    #[test]
    fn a_password_that_cannot_be_stored_is_revoked() {
        let setup = setup(nextcloud);
        setup.phone.broken.store(true, Ordering::Relaxed);
        assert_eq!(setup.login(), Err(Error::Storage));
        setup.wait_for("DELETE /cloud/ocs/v2.php/core/apppassword");
        assert_eq!(setup.accounts.status(), Ok(Status::SignedOut));
    }

    #[test]
    fn a_login_that_fails_after_the_password_leaves_nothing() {
        let setup = setup(|origin, line, before| match line {
            l if l.contains("/poll") => granted(),
            l if l.contains("/cloud/user") => Some((401, String::new())),
            _ => nextcloud(origin, line, before),
        });
        assert_eq!(setup.login(), Err(Error::SignedOut));
        assert_eq!(setup.phone.load().unwrap(), None);
        setup.wait_for("DELETE /cloud/ocs/v2.php/core/apppassword");
    }

    #[test]
    fn a_login_cut_off_by_android_counts_as_signed_out() {
        let setup = setup(nextcloud);
        setup.login().unwrap();
        let mut stored = setup.accounts.load().unwrap().unwrap();
        stored.user = None;
        let data = serde_json::to_string(&stored).unwrap();
        setup.phone.save(&data).unwrap();

        assert_eq!(
            setup.accounts.credentials().unwrap_err(),
            Error::SignedOut,
            "sync must not use it"
        );
        assert_eq!(setup.accounts.status(), Ok(Status::SignedOut));
        assert_eq!(setup.phone.load().unwrap(), None);
        setup.wait_for("DELETE /cloud/ocs/v2.php/core/apppassword");
    }

    #[test]
    fn a_new_login_replaces_and_revokes_the_old_one() {
        let setup = setup(|origin, line, before| match line {
            l if l.contains("/poll") => granted(),
            _ => nextcloud(origin, line, before),
        });
        setup.login().unwrap();
        assert_eq!(setup.count("DELETE"), 0);
        setup.login().unwrap();
        setup.wait_for("DELETE /cloud/ocs/v2.php/core/apppassword");
        assert!(setup.accounts.credentials().is_ok());
    }

    #[test]
    fn one_login_at_a_time_until_it_is_cancelled() {
        let setup = setup(|origin, line, _| match line {
            l if l.contains("/poll") => Some((404, "[]".into())),
            _ => started(origin),
        });
        let (accounts, server) = (setup.accounts.clone(), setup.server.clone());
        let first = thread::spawn(move || accounts.login(&server));
        setup.wait_for("POST /cloud/login/v2/poll");
        assert_eq!(setup.accounts.status(), Ok(Status::SigningIn));
        assert_eq!(setup.login(), Err(Error::Busy));

        setup.accounts.cancel();
        assert_eq!(first.join().unwrap(), Err(Error::Cancelled));
        assert_eq!(setup.accounts.status(), Ok(Status::SignedOut));

        let (accounts, server) = (setup.accounts.clone(), setup.server.clone());
        let second = thread::spawn(move || accounts.login(&server));
        while setup.accounts.status() != Ok(Status::SigningIn) {
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(setup.accounts.sign_out(), Ok(false));
        assert_eq!(second.join().unwrap(), Err(Error::Cancelled));
    }

    #[test]
    fn waiting_stops_when_the_token_expires() {
        let (_sender, cancelled) = channel();
        let mut attempts = 0;
        let expired = retry(&cancelled, Duration::from_millis(30), || {
            attempts += 1;
            Ok(None::<()>)
        });
        assert_eq!(expired, Err(Error::Expired));
        assert!(attempts > 1);
        let offline = retry(&cancelled, Duration::ZERO, || {
            Err::<Option<()>, _>(Error::Unreachable)
        });
        assert_eq!(offline, Err(Error::Unreachable));
    }

    #[test]
    fn refuses_pages_on_another_origin() {
        for (poll, login) in [
            ("https://evil.example/poll", ""),
            ("", "https://evil.example/login"),
            ("", "javascript:alert(1)"),
            ("", "http://localhost:1/login"),
        ] {
            let setup = setup(move |origin, _, _| {
                let or_own = |url: &str| match url {
                    "" => format!("{origin}/cloud/x"),
                    url => url.into(),
                };
                let (poll, login) = (or_own(poll), or_own(login));
                let body = format!(
                    r#"{{"poll":{{"token":"poll-token","endpoint":"{poll}"}},"login":"{login}"}}"#
                );
                Some((200, body))
            });
            assert_eq!(setup.login(), Err(Error::OtherOrigin), "{poll}{login}");
            assert!(setup.phone.opened.lock().unwrap().is_empty());
        }
    }

    #[test]
    fn redirects_are_not_followed() {
        for redirected in ["/login/v2 ", "/poll ", "/cloud/user?"] {
            let setup = setup(move |origin, line, before| match line {
                l if l.contains(redirected) => Some((307, String::new())),
                l if l.contains("/poll") => granted(),
                _ => nextcloud(origin, line, before),
            });
            assert_eq!(setup.login(), Err(Error::Redirected), "{redirected}");
            let requests = setup.requests.lock().unwrap();
            assert!(!requests.iter().any(|r| r.contains("/elsewhere")));
        }
    }

    #[test]
    fn signing_out_offline_still_removes_the_account() {
        let setup = setup(|origin, line, before| match line {
            l if l.starts_with("DELETE") => None,
            l if l.contains("/poll") => granted(),
            _ => nextcloud(origin, line, before),
        });
        setup.login().unwrap();
        assert_eq!(setup.accounts.sign_out(), Ok(false));
        assert_eq!(setup.phone.load().unwrap(), None);
    }
}
