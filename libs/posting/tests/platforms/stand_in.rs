//! A web server that plays a platform. It writes down what it was asked.

use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
pub struct Asked {
    pub method: String,
    /// `/the.real.host/path?query`
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Asked {
    pub fn is(&self, method: &str, path: &str) -> bool {
        self.method == method && self.path.split('?').next() == Some(path)
    }
    pub fn header(&self, name: &str) -> Option<&str> {
        let h = self.headers.iter().find(|(k, _)| k == name);
        h.map(|(_, v)| v.as_str())
    }
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or_default()
    }
    /// A field of a form or of the address.
    pub fn field(&self, name: &str) -> Option<String> {
        let body = String::from_utf8_lossy(&self.body);
        let query = self.path.split_once('?').map_or("", |(_, q)| q);
        let pair = body
            .split('&')
            .chain(query.split('&'))
            .find_map(|p| p.strip_prefix(name)?.strip_prefix('='))?;
        Some(decode(pair))
    }
    pub fn everything(&self) -> String {
        format!("{self:?} {}", String::from_utf8_lossy(&self.body))
    }
}

fn decode(v: &str) -> String {
    let (mut out, mut bytes) = (Vec::new(), v.bytes());
    while let Some(b) = bytes.next() {
        out.push(match b {
            b'%' => {
                let hex = [bytes.next().unwrap(), bytes.next().unwrap()];
                u8::from_str_radix(std::str::from_utf8(&hex).unwrap(), 16).unwrap()
            }
            b'+' => b' ',
            b => b,
        });
    }
    String::from_utf8(out).unwrap()
}

#[derive(Clone)]
pub enum Answer {
    Reply {
        status: u16,
        headers: Vec<(&'static str, String)>,
        body: String,
    },
    /// Closes the connection without a word.
    HangUp,
}

impl Answer {
    pub fn json(status: u16, body: Value) -> Self {
        Self::text(status, &body.to_string())
    }
    pub fn text(status: u16, body: &str) -> Self {
        Self::Reply {
            status,
            headers: Vec::new(),
            body: body.into(),
        }
    }
    pub fn with(mut self, name: &'static str, value: &str) -> Self {
        if let Self::Reply { headers, .. } = &mut self {
            headers.push((name, value.into()));
        }
        self
    }
}

pub struct StandIn {
    pub url: String,
    asked: Arc<Mutex<Vec<Asked>>>,
}

impl StandIn {
    pub fn start(answer: impl Fn(&Asked) -> Answer + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&asked);
        std::thread::spawn(move || {
            for stream in listener.incoming().map_while(Result::ok) {
                let Some(a) = read(&stream) else { continue };
                log.lock().unwrap().push(a.clone());
                if let Answer::Reply {
                    status,
                    headers,
                    body,
                } = answer(&a)
                {
                    let more: String = headers
                        .iter()
                        .map(|(k, v)| format!("{k}: {v}\r\n"))
                        .collect();
                    let _ = write!(
                        &stream,
                        "HTTP/1.1 {status} X\r\nconnection: close\r\ncontent-length: {}\r\n{more}\r\n{body}",
                        body.len()
                    );
                }
            }
        });
        Self { url, asked }
    }

    pub fn asked(&self) -> Vec<Asked> {
        self.asked.lock().unwrap().clone()
    }
}

fn read(stream: &TcpStream) -> Option<Asked> {
    let mut from = BufReader::new(stream);
    let mut line = String::new();
    from.read_line(&mut line).ok()?;
    let mut first = line.split_whitespace();
    let (method, path) = (first.next()?.to_owned(), first.next()?.to_owned());
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        from.read_line(&mut line).ok()?;
        let Some((k, v)) = line.trim().split_once(':') else {
            break;
        };
        headers.push((k.to_lowercase(), v.trim().to_owned()));
    }
    let size = headers.iter().find(|(k, _)| k == "content-length");
    let mut body = vec![0; size.map_or(0, |(_, v)| v.parse().unwrap())];
    from.read_exact(&mut body).ok()?;
    Some(Asked {
        method,
        path,
        headers,
        body,
    })
}
