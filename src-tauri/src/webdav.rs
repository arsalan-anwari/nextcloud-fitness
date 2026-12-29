use serde::{Deserialize, Serialize};
use tauri::Url;
use ureq::{
    Agent, Body,
    http::{Request, Response},
};
use uuid::Uuid;

use crate::nextcloud::{self, Credentials, User, authorization};

pub const MAX_FILE: u64 = 4 * 1024 * 1024;
const MAX_LIST: u64 = 10 * 1024 * 1024;
const PROPFIND: &str = r#"<?xml version="1.0"?><d:propfind xmlns:d="DAV:"><d:prop><d:getetag/><d:getcontentlength/></d:prop></d:propfind>"#;

/// Has no text from the server in it, like nextcloud::Error
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Error {
    Offline,
    Certificate,
    Redirected,
    SignedOut,
    Forbidden,
    Locked,
    StorageFull,
    Server,
    /// The database or the account on this phone
    Storage,
}

impl Error {
    /// False when only this one file has the problem, so the other files can go on
    pub fn stops_sync(self) -> bool {
        !matches!(self, Self::Forbidden | Self::Locked | Self::Server)
    }
}

impl From<nextcloud::Error> for Error {
    fn from(error: nextcloud::Error) -> Self {
        match error {
            nextcloud::Error::Unreachable => Self::Offline,
            nextcloud::Error::Certificate => Self::Certificate,
            nextcloud::Error::Redirected => Self::Redirected,
            nextcloud::Error::SignedOut => Self::SignedOut,
            nextcloud::Error::Storage => Self::Storage,
            _ => Self::Server,
        }
    }
}

impl From<rusqlite::Error> for Error {
    fn from(_: rusqlite::Error) -> Self {
        Self::Storage
    }
}

pub struct Item {
    pub name: String,
    pub etag: Option<String>,
    pub size: u64,
}

pub enum Written {
    Saved(Option<String>),
    /// The file on the server is not the version with the given ETag
    Changed,
}

/// The Fitness folder of the user. Paths are relative to it.
pub struct Folder<'a> {
    agent: &'a Agent,
    authorization: String,
    root: Url,
    uploads: Url,
}

impl<'a> Folder<'a> {
    pub fn new(agent: &'a Agent, credentials: &Credentials, user: &User) -> Self {
        let dav = |folder| {
            below(
                &credentials.server,
                &["remote.php", "dav", folder, &user.id],
            )
        };
        Self {
            agent,
            authorization: authorization(credentials),
            root: below(&dav("files"), &["Fitness"]),
            uploads: dav("uploads"),
        }
    }

    /// The folder or file itself and what is directly in it, None when it does not exist.
    /// Check the names before using them.
    pub fn list(&self, path: &str) -> Result<Option<Vec<Item>>, Error> {
        let headers = [("Depth", "1")];
        let mut response = self.send("PROPFIND", &self.url(path), &headers, PROPFIND.as_bytes())?;
        match response.status().as_u16() {
            207 => {}
            404 => return Ok(None),
            _ => return Err(Error::Server),
        }
        let xml = body(&mut response, MAX_LIST)?.ok_or(Error::Server)?;
        let xml = String::from_utf8(xml).map_err(|_| Error::Server)?;
        parse_list(&xml).map(Some)
    }

    /// None when the file is too large
    pub fn read(&self, path: &str) -> Result<Option<Vec<u8>>, Error> {
        let mut response = self.send("GET", &self.url(path), &[], &[])?;
        if response.status() != 200 {
            return Err(Error::Server);
        }
        // Not Offline, so one file that the server can't send in full doesn't stop the sync
        body(&mut response, MAX_FILE).map_err(|_| Error::Server)
    }

    /// Replaces the version with this ETag, or makes a new file without one
    pub fn write(&self, path: &str, etag: Option<&str>, file: &[u8]) -> Result<Written, Error> {
        let response = match etag {
            Some(etag) => self.replace(path, etag, file)?,
            None => self.create(path, file)?,
        };
        match response.status().as_u16() {
            200 | 201 | 204 => Ok(Written::Saved(
                response
                    .headers()
                    .get("ETag")
                    .and_then(|etag| etag.to_str().ok())
                    .map(String::from),
            )),
            412 => Ok(Written::Changed),
            404 if etag.is_some() => Ok(Written::Changed),
            _ => Err(Error::Server),
        }
    }

    fn create(&self, path: &str, file: &[u8]) -> Result<Response<Body>, Error> {
        let (url, headers) = (self.url(path), [("If-None-Match", "*")]);
        let response = self.send("PUT", &url, &headers, file)?;
        if !matches!(response.status().as_u16(), 404 | 409) {
            return Ok(response);
        }
        let parents = path.match_indices('/').map(|(end, _)| &path[..end]);
        for folder in [""].into_iter().chain(parents) {
            let response = self.send("MKCOL", &self.url(folder), &[], &[])?;
            // 405 when the folder exists
            if !matches!(response.status().as_u16(), 201 | 405) {
                return Err(Error::Server);
            }
        }
        self.send("PUT", &url, &headers, file)
    }

    /// A PUT on an existing file empties it when the connection breaks (seen in Nextcloud 35), so
    /// this uploads next to it with the chunked upload API, and the server puts it in place.
    fn replace(&self, path: &str, etag: &str, file: &[u8]) -> Result<Response<Body>, Error> {
        let target = self.url(path);
        let target = target.path();
        let (length, condition) = (file.len().to_string(), format!("<{target}> ([{etag}])"));
        let headers = [
            ("Destination", target),
            ("OC-Total-Length", &length),
            ("If", &condition),
        ];
        let upload = below(&self.uploads, &[&Uuid::new_v4().to_string()]);
        for (method, url, file) in [
            ("MKCOL", &upload, &[][..]),
            ("PUT", &below(&upload, &["1"]), file),
        ] {
            let response = self.send(method, url, &headers[..2], file)?;
            match response.status().as_u16() {
                201 => {}
                // The folder of the target is gone
                404 => return Ok(response),
                _ => return Err(Error::Server),
            }
        }
        self.send("MOVE", &below(&upload, &[".file"]), &headers, &[])
    }

    pub fn send(
        &self,
        method: &str,
        url: &Url,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> Result<Response<Body>, Error> {
        let mut request = Request::builder()
            .method(method)
            .uri(url.as_str())
            .header("Authorization", &self.authorization)
            .header("OCS-APIRequest", "true");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let request = request.body(body).map_err(|_| Error::Server)?;
        let response = self.agent.run(request).map_err(nextcloud::failure)?;
        match response.status().as_u16() {
            300..=399 => Err(Error::Redirected),
            401 => Err(Error::SignedOut),
            403 => Err(Error::Forbidden),
            423 => Err(Error::Locked),
            429 | 502 | 504 => Err(Error::Offline),
            507 => Err(Error::StorageFull),
            // Also 503, which Nextcloud gives for a single file that it cannot open
            500..=599 => Err(Error::Server),
            _ => Ok(response),
        }
    }

    pub fn url(&self, path: &str) -> Url {
        let names: Vec<_> = path.split('/').filter(|name| !name.is_empty()).collect();
        below(&self.root, &names)
    }
}

/// Percent-encodes the names
fn below(url: &Url, names: &[&str]) -> Url {
    let mut url = url.clone();
    if let Ok(mut segments) = url.path_segments_mut() {
        segments.pop_if_empty().extend(names);
    }
    url
}

/// None when it is larger than the limit
fn body(response: &mut Response<Body>, limit: u64) -> Result<Option<Vec<u8>>, Error> {
    let body = response.body_mut().with_config().limit(limit);
    match body.read_to_vec() {
        Ok(bytes) => Ok(Some(bytes)),
        Err(ureq::Error::BodyExceedsLimit(_)) => Ok(None),
        Err(_) => Err(Error::Offline),
    }
}

fn parse_list(xml: &str) -> Result<Vec<Item>, Error> {
    #[derive(Deserialize)]
    #[serde(rename = "multistatus")]
    struct List {
        #[serde(default)]
        response: Vec<Entry>,
    }
    #[derive(Deserialize)]
    struct Entry {
        href: String,
        #[serde(default)]
        propstat: Vec<Properties>,
    }
    #[derive(Deserialize)]
    struct Properties {
        prop: Property,
    }
    #[derive(Deserialize)]
    struct Property {
        getetag: Option<String>,
        getcontentlength: Option<String>,
    }

    let list: List = quick_xml::de::from_str(xml).map_err(|_| Error::Server)?;
    let item = |entry: Entry| {
        let href = entry.href.trim_end_matches('/');
        let mut item = Item {
            name: href.rsplit('/').next().unwrap_or_default().into(),
            etag: None,
            size: 0,
        };
        for Properties { prop } in entry.propstat {
            item.etag = item.etag.or(prop.getetag.filter(|etag| !etag.is_empty()));
            if let Some(size) = prop.getcontentlength.and_then(|size| size.parse().ok()) {
                item.size = size;
            }
        }
        item
    };
    Ok(list.response.into_iter().map(item).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_ids_are_encoded_in_the_address() {
        let agent = nextcloud::agent(true);
        for (id, encoded) in [
            ("me", "me"),
            ("me@example.com", "me@example.com"),
            ("two words", "two%20words"),
            ("a/../b", "a%2F..%2Fb"),
            ("50%?#é", "50%25%3F%23%C3%A9"),
        ] {
            let credentials = serde_json::from_value(serde_json::json!({
                "server": "https://a.nl/cloud/", "login_name": "me", "password": "secret"
            }))
            .unwrap();
            let user = User {
                id: id.into(),
                display_name: String::new(),
            };
            let folder = Folder::new(&agent, &credentials, &user);
            let base = format!("https://a.nl/cloud/remote.php/dav/files/{encoded}/Fitness");
            assert_eq!(folder.url("").as_str(), base);
            assert_eq!(folder.url("a/b.json").as_str(), format!("{base}/a/b.json"));
        }
    }

    #[test]
    fn reads_the_answer_of_nextcloud() {
        let xml = r#"<?xml version="1.0"?>
<d:multistatus xmlns:d="DAV:" xmlns:s="http://sabredav.org/ns" xmlns:oc="http://owncloud.org/ns"><d:response><d:href>/remote.php/dav/files/two%20words/Fitness/</d:href><d:propstat><d:prop><d:getetag>&quot;65a&quot;</d:getetag></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat><d:propstat><d:prop><d:getcontentlength/></d:prop><d:status>HTTP/1.1 404 Not Found</d:status></d:propstat></d:response><d:response><d:href>/remote.php/dav/files/two%20words/Fitness/2026-12.json</d:href><d:propstat><d:prop><d:getetag>&quot;65b&quot;</d:getetag><d:getcontentlength>12</d:getcontentlength></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#;
        let items = parse_list(xml).unwrap();
        let read: Vec<_> = items
            .iter()
            .map(|item| (item.name.as_str(), item.etag.as_deref(), item.size))
            .collect();
        assert_eq!(
            read,
            [
                ("Fitness", Some("\"65a\""), 0),
                ("2026-12.json", Some("\"65b\""), 12)
            ]
        );
        assert!(parse_list("<html><body>Sign in").is_err());
        let bomb = r#"<!DOCTYPE a [<!ENTITY a "aaaa"><!ENTITY b "&a;&a;">]>
            <multistatus><response><href>&b;</href></response></multistatus>"#;
        assert!(parse_list(bomb).is_err());
    }
}
