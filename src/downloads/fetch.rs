//! A file from a web server, by HTTPS, over the links of the online mode
//! ([`crate::net::wire`]).
use crate::{
    Result, invalid,
    lang::{fill, t},
    net::wire::{Reader, Wire},
};
use rustls::ClientConfig;
use std::{
    io::{BufRead, BufReader, Read},
    sync::Arc,
    time::Duration,
};

const CONNECT: Duration = Duration::from_secs(15);
/// A server that says nothing for this long is gone.
const SILENCE: Duration = Duration::from_secs(30);
/// The large files of the usual hosts are one or two steps away.
const REDIRECTIONS: usize = 6;
const HEAD: u64 = 64 * 1024;

/// An address taken apart.
#[derive(Clone, Debug, PartialEq)]
struct Url {
    tls: bool,
    host: String,
    port: u16,
    path: String,
}
impl Url {
    fn parse(text: &str) -> Result<Self> {
        let bad = || invalid(fill("Indirizzo non valido: {}", &[&text]));
        let (tls, rest) = match text.split_once("://") {
            Some(("https", r)) => (true, r),
            Some(("http", r)) => (false, r),
            _ => return Err(bad()),
        };
        let cut = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (place, path) = rest.split_at(cut);
        let path = path.split('#').next().unwrap_or("");
        let (host, port) = match place.rsplit_once(':') {
            Some((h, p)) => (h, p.parse().map_err(|_| bad())?),
            None => (place, if tls { 443 } else { 80 }),
        };
        // Nothing that could write another line in the request.
        let plain = |c: char| c.is_ascii_graphic();
        if host.is_empty() || host.contains('@') || !text.chars().all(plain) {
            return Err(bad());
        }
        // Without TLS only this computer, for tests.
        if !tls && !matches!(host, "localhost" | "127.0.0.1") {
            return Err(bad());
        }
        Ok(Self {
            tls,
            host: host.into(),
            port,
            path: if path.starts_with('/') {
                path.into()
            } else {
                format!("/{path}")
            },
        })
    }
    fn text(&self) -> String {
        let scheme = if self.tls { "https" } else { "http" };
        format!("{scheme}://{}{}", self.place(), self.path)
    }
    fn place(&self) -> String {
        if self.port == if self.tls { 443 } else { 80 } {
            self.host.clone()
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }
}
/// The address `to` as written in the document at `from`.
pub fn join(from: &str, to: &str) -> Result<String> {
    if to.contains("://") {
        return Ok(Url::parse(to)?.text());
    }
    let mut base = Url::parse(from)?;
    if to.starts_with('/') {
        base.path = to.into();
    } else {
        let path = base.path.split('?').next().unwrap_or("/");
        let folder = &path[..path.rfind('/').map_or(0, |i| i + 1)];
        base.path = format!("{folder}{to}");
    }
    Ok(Url::parse(&base.text())?.text())
}

/// What a server answered.
pub struct Answer {
    /// Where the body starts in the file: 0 when the server sent it whole
    /// although a later part was asked for.
    pub from: u64,
    body: Body,
}
enum Body {
    Sized(BufReader<Reader>, u64),
    Chunked(BufReader<Reader>, u64, bool),
}
fn cut_short() -> std::io::Error {
    std::io::ErrorKind::UnexpectedEof.into()
}
impl Read for Answer {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        match &mut self.body {
            Body::Sized(r, left) => {
                if *left == 0 || out.is_empty() {
                    return Ok(0);
                }
                let most = out.len().min(usize::try_from(*left).unwrap_or(usize::MAX));
                let n = r.read(&mut out[..most])?;
                if n == 0 {
                    return Err(cut_short());
                }
                *left -= n as u64;
                Ok(n)
            }
            Body::Chunked(r, left, ended) => {
                if *ended || out.is_empty() {
                    return Ok(0);
                }
                if *left == 0 {
                    let mut line = String::new();
                    r.by_ref().take(256).read_line(&mut line)?;
                    let size = line.split(';').next().unwrap_or("").trim();
                    *left = u64::from_str_radix(size, 16).map_err(|_| cut_short())?;
                    if *left == 0 {
                        *ended = true;
                        return Ok(0);
                    }
                }
                let most = out.len().min(usize::try_from(*left).unwrap_or(usize::MAX));
                let n = r.read(&mut out[..most])?;
                if n == 0 {
                    return Err(cut_short());
                }
                *left -= n as u64;
                if *left == 0 {
                    let mut end = [0; 2];
                    r.read_exact(&mut end)?;
                }
                Ok(n)
            }
        }
    }
}

/// Why a file did not come: another try may help, or not.
pub enum Failure {
    /// The connection.
    Link(String),
    /// The server's word.
    Refused(u16, String),
}
impl Failure {
    pub fn text(self) -> String {
        match self {
            Self::Link(t) | Self::Refused(_, t) => t,
        }
    }
}
fn link(e: impl std::fmt::Display) -> Failure {
    Failure::Link(fill("Connessione non riuscita: {}", &[&e]))
}

/// Asks for the file at `url`, from byte `from` on.
pub fn get(url: &str, from: u64, tls: &Arc<ClientConfig>) -> std::result::Result<Answer, Failure> {
    let mut url = url.to_owned();
    for _ in 0..REDIRECTIONS {
        let refused = |code: u16, text: String| Failure::Refused(code, text);
        let u = Url::parse(&url).map_err(|e| refused(0, e.to_string()))?;
        let address = format!("{}:{}", u.host, u.port);
        let wire = Wire::dial(&address, u.tls.then(|| tls.clone()), CONNECT).map_err(link)?;
        wire.patience(Some(SILENCE));
        let range = if from > 0 {
            format!("Range: bytes={from}-\r\n")
        } else {
            String::new()
        };
        let ask = format!(
            "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: ReTzar\r\nAccept: */*\r\n\
             Accept-Encoding: identity\r\n{range}Connection: close\r\n\r\n",
            u.path,
            u.place(),
        );
        wire.write(ask.as_bytes()).map_err(link)?;
        let mut r = BufReader::with_capacity(64 * 1024, Reader::new(&wire));
        let mut head = Vec::new();
        let mut limited = r.by_ref().take(HEAD);
        loop {
            let mut line = Vec::new();
            let n = limited.read_until(b'\n', &mut line).map_err(link)?;
            if n == 0 {
                return Err(link(cut_short()));
            }
            let line = String::from_utf8_lossy(&line).trim().to_owned();
            if line.is_empty() {
                break;
            }
            head.push(line);
        }
        let code: u16 = head
            .first()
            .filter(|l| l.starts_with("HTTP/1."))
            .and_then(|l| l.split(' ').nth(1)?.parse().ok())
            .ok_or_else(|| link("HTTP"))?;
        let field = |name: &str| {
            head[1..].iter().find_map(|l| {
                let (n, v) = l.split_once(':')?;
                n.trim().eq_ignore_ascii_case(name).then(|| v.trim())
            })
        };
        match code {
            301 | 302 | 303 | 307 | 308 => {
                let to = field("location").ok_or_else(|| link("HTTP"))?;
                url = join(&url, to).map_err(|e| refused(code, e.to_string()))?;
                continue;
            }
            200 | 206 => {}
            _ => {
                // Its limits last minutes: asking again at once makes it worse.
                let told = match code {
                    429 => t("Il server è occupato: riprova più tardi").to_owned(),
                    _ => fill("Il server ha risposto {}", &[&code]),
                };
                return Err(refused(code, told));
            }
        }
        let start = if code == 206 {
            // «bytes 100-199/200»
            field("content-range")
                .and_then(|v| v.strip_prefix("bytes ")?.split('-').next()?.parse().ok())
                .ok_or_else(|| link("HTTP"))?
        } else {
            0
        };
        if start > from {
            return Err(link("HTTP"));
        }
        let chunked = field("transfer-encoding").is_some_and(|v| v.eq_ignore_ascii_case("chunked"));
        let size = field("content-length").and_then(|v| v.parse().ok());
        let body = match (chunked, size) {
            (true, _) => Body::Chunked(r, 0, false),
            (false, Some(n)) => Body::Sized(r, n),
            (false, None) => return Err(link("HTTP")),
        };
        return Ok(Answer { from: start, body });
    }
    Err(link("HTTP"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_taken_apart_and_joined() {
        let u = Url::parse("https://a.example/b/c.json?x=1#y").unwrap();
        assert_eq!(
            (u.port, u.path.as_str(), u.host.as_str()),
            (443, "/b/c.json?x=1", "a.example")
        );
        for bad in [
            "http://a.example/x",
            "ftp://a.example",
            "https://",
            "https://a@b/",
            "https://a/b c",
            "https://a/\r\nX: 1",
        ] {
            assert!(Url::parse(bad).is_err(), "{bad}");
        }
        let from = "https://a.example/b/c.json?x=1";
        assert_eq!(join(from, "d.zip").unwrap(), "https://a.example/b/d.zip");
        assert_eq!(join(from, "/d.zip").unwrap(), "https://a.example/d.zip");
        assert_eq!(join(from, "https://o.example/z").unwrap(), "https://o.example/z");
        assert!(join(from, "http://o.example/z").is_err());
    }
}
