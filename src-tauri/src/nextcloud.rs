use std::{fmt, io::ErrorKind, time::Duration};

use base64::prelude::{BASE64_STANDARD, Engine};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use tauri::Url;
use ureq::{Agent, Body, RequestBuilder, http::Response};

/// Has no text from a server or library in it, because that could contain the password.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Error {
    InvalidAddress,
    NotHttps,
    Unreachable,
    Certificate,
    Redirected,
    NotNextcloud,
    OtherOrigin,
    NoBrowser,
    Busy,
    Expired,
    Cancelled,
    /// No account on this phone, or the server no longer accepts the app password
    SignedOut,
    Storage,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(transparent)]
pub struct Secret(String);

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("***")
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Credentials {
    pub server: Url,
    pub login_name: String,
    pub password: Secret,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct User {
    pub id: String,
    pub display_name: String,
}

#[derive(Deserialize)]
pub struct Started {
    poll: Poll,
    pub login: Url,
}

#[derive(Deserialize)]
struct Poll {
    token: Secret,
    endpoint: Url,
}

/// Never follows a redirect, so the token and password only go to the address they are meant for.
pub fn agent(https_only: bool) -> Agent {
    Agent::config_builder()
        .https_only(https_only)
        .max_redirects(0)
        .http_status_as_error(false)
        .allow_non_standard_methods(true)
        .timeout_global(Some(Duration::from_secs(15)))
        .user_agent("nextcloud-fitness")
        .build()
        .new_agent()
}

/// The server of `just nextcloud-dev`, which has no certificate. Release builds refuse it.
fn is_test_server(server: &Url) -> bool {
    cfg!(debug_assertions) && server.scheme() == "http" && server.host_str() == Some("127.0.0.1")
}

/// The result ends in a slash, so relative paths can be joined to it.
pub fn parse_server(address: &str) -> Result<Url, Error> {
    let address = address.trim();
    let mut server = if address.contains("://") {
        Url::parse(address)
    } else {
        Url::parse(&format!("https://{address}"))
    }
    .map_err(|_| Error::InvalidAddress)?;
    if server.scheme() != "https" && !is_test_server(&server) {
        return Err(Error::NotHttps);
    }
    if !server.username().is_empty() || server.password().is_some() {
        return Err(Error::InvalidAddress);
    }
    server.set_query(None);
    server.set_fragment(None);
    server.set_path(&format!("{}/", server.path().trim_end_matches('/')));
    Ok(server)
}

pub fn start(agent: &Agent, server: &Url) -> Result<Started, Error> {
    let request = agent.post(join(server, "index.php/login/v2"));
    let started: Started = json(receive(request.send_empty())?)?;
    if [&started.login, &started.poll.endpoint]
        .iter()
        .any(|url| url.origin() != server.origin())
    {
        return Err(Error::OtherOrigin);
    }
    Ok(started)
}

/// None while the user has not finished in the browser. The server gives the credentials once.
pub fn poll(agent: &Agent, server: &Url, started: &Started) -> Result<Option<Credentials>, Error> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Answer {
        login_name: String,
        app_password: Secret,
    }

    let Poll { token, endpoint } = &started.poll;
    let response = receive(
        agent
            .post(endpoint.as_str())
            .send_form([("token", &token.0)]),
    )?;
    if response.status() == 404 {
        return Ok(None);
    }
    let answer: Answer = json(response)?;
    Ok(Some(Credentials {
        server: server.clone(),
        login_name: answer.login_name,
        password: answer.app_password,
    }))
}

pub fn user(agent: &Agent, credentials: &Credentials) -> Result<User, Error> {
    let url = join(&credentials.server, "ocs/v1.php/cloud/user?format=json");
    let answer: Value = json(receive(signed(agent.get(url), credentials).call())?)?;
    let text = |key| {
        answer["ocs"]["data"][key]
            .as_str()
            .filter(|text| !text.is_empty())
            .map(String::from)
    };
    let id = text("id").ok_or(Error::NotNextcloud)?;
    let display_name = text("display-name").unwrap_or_else(|| id.clone());
    Ok(User { id, display_name })
}

/// Deletes the app password on the server, true when it no longer works there
pub fn revoke(agent: &Agent, credentials: &Credentials) -> bool {
    let url = join(&credentials.server, "ocs/v2.php/core/apppassword");
    signed(agent.delete(url), credentials)
        .call()
        .is_ok_and(|response| matches!(response.status().as_u16(), 200 | 401))
}

pub fn signed<B>(request: RequestBuilder<B>, credentials: &Credentials) -> RequestBuilder<B> {
    request
        .header("Authorization", authorization(credentials))
        .header("OCS-APIRequest", "true")
}

pub fn authorization(credentials: &Credentials) -> String {
    let Credentials {
        login_name,
        password,
        ..
    } = credentials;
    let login = BASE64_STANDARD.encode(format!("{login_name}:{}", password.0));
    format!("Basic {login}")
}

fn join(server: &Url, path: &str) -> String {
    format!("{server}{path}")
}

pub fn failure(error: ureq::Error) -> Error {
    match error {
        ureq::Error::Rustls(_) | ureq::Error::Tls(_) => Error::Certificate,
        // A failed TLS handshake, such as an unknown certificate
        ureq::Error::Io(error) if error.kind() == ErrorKind::InvalidData => Error::Certificate,
        _ => Error::Unreachable,
    }
}

fn receive(result: Result<Response<Body>, ureq::Error>) -> Result<Response<Body>, Error> {
    let response = result.map_err(failure)?;
    match response.status().as_u16() {
        401 => Err(Error::SignedOut),
        300..=399 => Err(Error::Redirected),
        429 | 500..=599 => Err(Error::Unreachable),
        _ => Ok(response),
    }
}

fn json<T: DeserializeOwned>(mut response: Response<Body>) -> Result<T, Error> {
    if response.status() != 200 {
        return Err(Error::NotNextcloud);
    }
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|_| Error::Unreachable)?;
    serde_json::from_str(&body).map_err(|_| Error::NotNextcloud)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_https_addresses() {
        for (address, server) in [
            ("example.com", "https://example.com/"),
            (" https://example.com/ ", "https://example.com/"),
            ("HTTPS://Example.com:443", "https://example.com/"),
            ("example.com:8443", "https://example.com:8443/"),
            ("example.com/nextcloud", "https://example.com/nextcloud/"),
            (
                "https://example.com/nextcloud//",
                "https://example.com/nextcloud/",
            ),
            ("example.com/?a=b#c", "https://example.com/"),
        ] {
            assert_eq!(parse_server(address).unwrap().as_str(), server, "{address}");
        }
        assert_eq!(
            join(&parse_server("a.nl/cloud").unwrap(), "index.php/login/v2"),
            "https://a.nl/cloud/index.php/login/v2"
        );
    }

    #[test]
    fn rejects_other_addresses() {
        for (address, error) in [
            ("http://example.com", Error::NotHttps),
            ("http://127.0.0.1.example.com", Error::NotHttps),
            ("http://localhost:8088", Error::NotHttps),
            ("ftp://127.0.0.1", Error::NotHttps),
            ("HTTP://example.com", Error::NotHttps),
            ("ftp://example.com", Error::NotHttps),
            ("file:///etc/passwd", Error::NotHttps),
            ("", Error::InvalidAddress),
            ("https://", Error::InvalidAddress),
            ("two words", Error::InvalidAddress),
            ("http:example.com", Error::InvalidAddress),
            ("javascript:alert(1)", Error::InvalidAddress),
            ("me:secret@example.com", Error::InvalidAddress),
            ("https://me@example.com", Error::InvalidAddress),
            ("https://:secret@example.com", Error::InvalidAddress),
        ] {
            assert_eq!(parse_server(address), Err(error), "{address}");
        }
    }

    #[test]
    fn only_debug_builds_accept_the_test_server() {
        let allowed = parse_server("http://127.0.0.1:8088").is_ok();
        assert_eq!(allowed, cfg!(debug_assertions));
    }

    #[test]
    fn the_app_itself_refuses_http() {
        let server = Url::parse("http://127.0.0.1:9/").unwrap();
        let refused = agent(true).get(server.as_str()).call();
        assert!(matches!(refused, Err(ureq::Error::RequireHttpsOnly(_))));
    }
}
