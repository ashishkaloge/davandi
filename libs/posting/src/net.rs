//! How a platform's module reaches its platform, and nothing else: each one names its addresses,
//! and a request to any other never leaves. So a module can't send a login somewhere it doesn't
//! belong, and can't talk to another platform.

use crate::formats::content_type;
use crate::platforms::Platform;
use anyhow::{Result, bail};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

/// The platform no longer takes this login, and only the user can change that.
#[derive(Debug)]
pub struct SignedOut(pub &'static str);

impl std::fmt::Display for SignedOut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} doesn't accept the login any more. Connect it again.",
            self.0
        )
    }
}
impl std::error::Error for SignedOut {}

/// A post was stopped right before the request that makes it public, so there is nothing to look
/// for on the platform.
#[derive(Debug)]
pub struct Held(String);

impl std::fmt::Display for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Held {}

pub struct Net<'a> {
    name: &'static str,
    hosts: &'static [&'static str],
    stand_in: Option<String>,
    may: Option<&'a dyn Fn() -> Result<()>>,
}

impl Net<'_> {
    pub fn new(platform: &Platform) -> Self {
        Self {
            name: platform.name,
            hosts: platform.hosts,
            stand_in: None,
            may: None,
        }
    }

    /// For a post: this is asked right before each request that can make something public, and an
    /// error holds that back as [`Held`]. An upload takes time, and the user can change their mind
    /// meanwhile.
    pub fn asking(self, may: &dyn Fn() -> Result<()>) -> Net<'_> {
        Net {
            name: self.name,
            hosts: self.hosts,
            stand_in: self.stand_in,
            may: Some(may),
        }
    }

    /// For tests: every request goes to this address on the same computer instead, as
    /// `/the.real.host/path`. A release build has no such thing.
    #[cfg(debug_assertions)]
    pub fn stand_in(platform: &Platform, base: &str) -> Self {
        Self {
            stand_in: Some(base.into()),
            ..Self::new(platform)
        }
    }

    pub fn get(&self, url: &str) -> Ask<'_> {
        self.ask("GET", url)
    }
    pub fn post(&self, url: &str) -> Ask<'_> {
        self.ask("POST", url)
    }
    pub fn put(&self, url: &str) -> Ask<'_> {
        self.ask("PUT", url)
    }

    fn ask(&self, method: &'static str, url: &str) -> Ask<'_> {
        Ask {
            net: self,
            method,
            url: url.into(),
            query: Vec::new(),
            headers: Vec::new(),
            body: Body::None,
            prepares: false,
        }
    }

    /// For platforms that need a moment. A test doesn't.
    pub fn pause(&self, seconds: u64) {
        std::thread::sleep(match self.stand_in {
            Some(_) => Duration::from_millis(5),
            None => Duration::from_secs(seconds),
        });
    }

    fn address(&self, url: &str) -> Result<String> {
        let host = url
            .strip_prefix("https://")
            .and_then(|r| r.split(['/', '?', '#']).next())
            .filter(|h| self.hosts.contains(h));
        let Some(host) = host else {
            bail!(
                "Davandi was asked to reach an address that isn't {}'s, so it stopped.",
                self.name
            );
        };
        Ok(match &self.stand_in {
            Some(base) => format!("{base}/{host}{}", &url["https://".len() + host.len()..]),
            None => url.into(),
        })
    }
}

enum Body<'a> {
    None,
    /// None either, but said so, for a PUT that asks about an upload.
    Empty,
    Json(Value),
    Form(Vec<(&'a str, &'a str)>),
    File(&'a Path, &'static str),
    Bytes(Vec<u8>, &'static str),
    Picture(Vec<(&'a str, &'a str)>, &'a Path),
}

/// One request, on its way.
pub struct Ask<'a> {
    net: &'a Net<'a>,
    method: &'static str,
    url: String,
    query: Vec<(&'a str, &'a str)>,
    headers: Vec<(&'a str, String)>,
    body: Body<'a>,
    prepares: bool,
}

impl<'a> Ask<'a> {
    /// It can't make anything public yet. So if it goes wrong, the user can try again without
    /// looking there first.
    pub fn prepares(mut self) -> Self {
        self.prepares = true;
        self
    }
    pub fn bearer(self, token: &str) -> Self {
        self.header("authorization", format!("Bearer {token}"))
    }
    pub fn header(mut self, name: &'a str, value: impl Into<String>) -> Self {
        self.headers.push((name, value.into()));
        self
    }
    pub fn query(mut self, name: &'a str, value: &'a str) -> Self {
        self.query.push((name, value));
        self
    }
    pub fn empty(mut self) -> Self {
        self.body = Body::Empty;
        self
    }
    pub fn json(mut self, body: Value) -> Self {
        self.body = Body::Json(body);
        self
    }
    pub fn form(mut self, fields: Vec<(&'a str, &'a str)>) -> Self {
        self.body = Body::Form(fields);
        self
    }
    /// Read from the disk while it is sent, because a video doesn't belong in memory.
    pub fn file(mut self, path: &'a Path) -> Self {
        self.body = Body::File(path, "application/octet-stream");
        self
    }
    /// For a platform that keeps the file as the type it is sent with.
    pub fn typed_file(mut self, path: &'a Path) -> Self {
        self.body = Body::File(path, content_type(&path.to_string_lossy()));
        self
    }
    /// For a picture that is changed on its way. It's small enough for the memory.
    pub fn bytes(mut self, bytes: Vec<u8>, kind: &'static str) -> Self {
        self.body = Body::Bytes(bytes, kind);
        self
    }
    /// A picture as the last part of a form, named `source` as Meta wants it. Read whole, because
    /// a picture is small.
    pub fn picture(mut self, fields: Vec<(&'a str, &'a str)>, path: &'a Path) -> Self {
        self.body = Body::Picture(fields, path);
        self
    }

    /// An error means that no answer came. A refusal is an answer: see [`Reply::refused`].
    pub fn send(self) -> Result<Reply> {
        let asks = self.method == "GET" || matches!(self.body, Body::Empty);
        if let Some(may) = self.net.may.filter(|_| !asks && !self.prepares) {
            may().map_err(|e| Held(e.to_string()))?;
        }
        let size = match &self.body {
            Body::File(path, _) | Body::Picture(_, path) => path.metadata().map_or(0, |m| m.len()),
            Body::Bytes(bytes, _) => bytes.len() as u64,
            _ => 0,
        };
        let gone = |_| anyhow::anyhow!("The picture or video isn't there any more.");
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            // A login must never follow a redirect to another address.
            .max_redirects(0)
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_global(Some(patience(size)))
            .user_agent(concat!("davandi/", env!("CARGO_PKG_VERSION")))
            .build()
            .new_agent();
        let mut url = self.net.address(&self.url)?;
        for (k, v) in &self.query {
            url += if url.contains('?') { "&" } else { "?" };
            url += &format!("{k}={}", encode(v));
        }
        let mut req = ureq::http::Request::builder().method(self.method).uri(url);
        for (k, v) in self.headers {
            req = req.header(k, v);
        }
        let form = "application/x-www-form-urlencoded";
        let json = "application/json";
        let sent = match self.body {
            Body::None => agent.run(req.body(())?),
            Body::Empty => agent.run(req.header("content-length", 0).body(())?),
            Body::Json(v) => agent.run(req.header("content-type", json).body(v.to_string())?),
            Body::Form(f) => {
                let f: Vec<_> = f
                    .iter()
                    .map(|(k, v)| format!("{k}={}", encode(v)))
                    .collect();
                agent.run(req.header("content-type", form).body(f.join("&"))?)
            }
            Body::Picture(fields, path) => {
                let edge = "davandi-3f9a61c07be245d8";
                let part = format!("--{edge}\r\ncontent-disposition: form-data; name=");
                let mut body = Vec::new();
                for (k, v) in fields {
                    body.extend(format!("{part}\"{k}\"\r\n\r\n{v}\r\n").bytes());
                }
                let kind = content_type(&path.to_string_lossy());
                let head = format!("\"source\"; filename=\"picture\"\r\ncontent-type: {kind}");
                body.extend(format!("{part}{head}\r\n\r\n").bytes());
                body.extend(std::fs::read(path).map_err(gone)?);
                body.extend(format!("\r\n--{edge}--\r\n").bytes());
                let kind = format!("multipart/form-data; boundary={edge}");
                agent.run(req.header("content-type", kind).body(body)?)
            }
            Body::Bytes(bytes, kind) => agent.run(req.header("content-type", kind).body(bytes)?),
            Body::File(path, kind) => {
                let file = std::fs::File::open(path).map_err(gone)?;
                let size = file.metadata().map_err(gone)?.len();
                agent.run(
                    req.header("content-type", kind)
                        .header("content-length", size)
                        .body(file)?,
                )
            }
        };
        let unclear = match (self.method, self.prepares) {
            // Only of a post. A comment says itself what is out.
            (_, true) if self.net.may.is_some() => " Nothing went out.",
            (_, true) | ("GET", _) => "",
            _ => " Look there whether it went out before you try again.",
        };
        read(self.net.name, unclear, sent)
    }
}

/// A minute, and with a file as long as it takes on a slow line. So one that hangs ends some time.
fn patience(size: u64) -> Duration {
    Duration::from_secs(60 + size / 50_000)
}

pub struct Reply {
    name: &'static str,
    /// What it means for the user when the end isn't clear.
    unclear: &'static str,
    pub status: u16,
    /// A new post's id, where the platform sends it beside the answer and not in it.
    pub restli_id: Option<String>,
    /// Where a file has to go, on a platform that says so first.
    pub location: Option<String>,
    /// Null when the answer isn't JSON.
    pub body: Value,
}

impl Reply {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// A field of an answer that went well.
    pub fn text(&self, field: &str) -> Option<String> {
        self.body[field]
            .as_str()
            .filter(|s| self.ok() && !s.is_empty())
            .map(Into::into)
    }

    pub fn signed_out(&self) -> anyhow::Error {
        SignedOut(self.name).into()
    }

    pub fn slow_down(&self) -> anyhow::Error {
        anyhow::anyhow!("{} asked Davandi to slow down. Try again later.", self.name)
    }

    /// What every platform refuses in the same way. The rest is quoted in the platform's own
    /// words, cut short.
    pub fn refused(&self, said: Option<&str>) -> anyhow::Error {
        let name = self.name;
        match self.status {
            401 => self.signed_out(),
            429 => self.slow_down(),
            200..300 => {
                anyhow::anyhow!(
                    "{name} answered in a way Davandi couldn't read.{}",
                    self.unclear
                )
            }
            500.. => anyhow::anyhow!(
                "{name} had a problem of its own (error {}).{}",
                self.status,
                self.unclear
            ),
            status => match said.map(str::trim).filter(|s| !s.is_empty()) {
                Some(s) => {
                    let s: String = s.chars().take(200).collect();
                    anyhow::anyhow!("{name} refused it: {s}")
                }
                None => anyhow::anyhow!("{name} refused it (error {status})."),
            },
        }
    }
}

/// The error from below is left out, because it can hold the address, and with it a token.
fn read(
    name: &'static str,
    unclear: &'static str,
    sent: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<Reply> {
    use ureq::{Error, Timeout};
    let mut res = match sent {
        Ok(res) => res,
        Err(
            Error::HostNotFound
            | Error::ConnectionFailed
            | Error::Tls(_)
            | Error::Timeout(Timeout::Resolve | Timeout::Connect),
        ) => bail!("Davandi couldn't reach {name}."),
        Err(Error::Io(e)) if e.kind() == std::io::ErrorKind::ConnectionRefused => {
            bail!("Davandi couldn't reach {name}.")
        }
        Err(_) => bail!("The connection to {name} broke off.{unclear}"),
    };
    let header = |k: &str| Some(res.headers().get(k)?.to_str().ok()?.to_owned());
    Ok(Reply {
        name,
        unclear,
        status: res.status().as_u16(),
        restli_id: header("x-restli-id"),
        location: header("location"),
        body: res
            .body_mut()
            .with_config()
            .limit(1 << 20)
            .read_json()
            .unwrap_or_default(),
    })
}

pub fn encode(v: &str) -> String {
    v.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::patience;

    #[test]
    fn a_picture_gets_minutes_and_a_long_video_gets_hours() {
        let minutes = [0, 2_000_000, 8 << 20, 1 << 30].map(|size| patience(size).as_secs() / 60);
        assert_eq!(minutes, [1, 1, 3, 358]);
    }
}
