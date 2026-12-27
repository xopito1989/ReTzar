//! A stream of lines between two computers, bare or under TLS. One thread
//! reads it while others write.
use rustls::{
    ClientConfig, RootCertStore, ServerConfig,
    pki_types::{CertificateDer, PrivateKeyDer, ServerName, pem::PemObject},
    server::{ClientHello, ResolvesServerCert},
    sign::CertifiedKey,
};
use std::{
    io::{self, Read, Write},
    net::{Shutdown, TcpStream, ToSocketAddrs},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime},
};

/// How long a write may wait for the other side to read.
const WRITE_LIMIT: Duration = Duration::from_secs(20);

pub struct Wire {
    stream: TcpStream,
    tls: Option<Mutex<rustls::Connection>>,
    /// Held from sealing the bytes until they are sent, to keep their order.
    writing: Mutex<()>,
}

fn broken(e: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e)
}

impl Wire {
    fn new(stream: TcpStream, tls: Option<rustls::Connection>) -> io::Result<Arc<Self>> {
        stream.set_nodelay(true)?;
        stream.set_write_timeout(Some(WRITE_LIMIT))?;
        Ok(Arc::new(Self {
            stream,
            tls: tls.map(|mut c| {
                c.set_buffer_limit(None);
                Mutex::new(c)
            }),
            writing: Mutex::new(()),
        }))
    }
    /// The server's end.
    pub fn accept(stream: TcpStream, tls: Option<Arc<ServerConfig>>) -> io::Result<Arc<Self>> {
        let tls = match tls {
            Some(config) => Some(
                rustls::ServerConnection::new(config)
                    .map_err(broken)?
                    .into(),
            ),
            None => None,
        };
        Self::new(stream, tls)
    }
    /// The client's end: to `address` (host:port), each of its numbers for
    /// at most `limit`.
    pub fn dial(
        address: &str,
        tls: Option<Arc<ClientConfig>>,
        limit: Duration,
    ) -> io::Result<Arc<Self>> {
        let mut last = io::Error::new(io::ErrorKind::NotFound, "Indirizzo non trovato");
        let mut stream = None;
        for a in address.to_socket_addrs()? {
            match TcpStream::connect_timeout(&a, limit) {
                Ok(s) => {
                    stream = Some(s);
                    break;
                }
                Err(e) => last = e,
            }
        }
        let Some(stream) = stream else {
            return Err(last);
        };
        let tls = match tls {
            Some(config) => {
                let host = address.rsplit_once(':').map_or(address, |a| a.0);
                let host = host.trim_start_matches('[').trim_end_matches(']');
                let name = ServerName::try_from(host.to_owned()).map_err(broken)?;
                Some(
                    rustls::ClientConnection::new(config, name)
                        .map_err(broken)?
                        .into(),
                )
            }
            None => None,
        };
        let wire = Self::new(stream, tls)?;
        // The greeting of TLS.
        wire.write(&[])?;
        Ok(wire)
    }
    pub fn write(&self, bytes: &[u8]) -> io::Result<()> {
        let _turn = self.writing.lock().map_err(|_| broken("scrittura"))?;
        let Some(tls) = &self.tls else {
            return (&self.stream).write_all(bytes);
        };
        let mut sealed = Vec::with_capacity(bytes.len() + 64);
        {
            let mut c = tls.lock().map_err(|_| broken("tls"))?;
            c.writer().write_all(bytes)?;
            while c.wants_write() {
                c.write_tls(&mut sealed)?;
            }
        }
        (&self.stream).write_all(&sealed)
    }
    pub fn close(&self) {
        let _ = self.stream.shutdown(Shutdown::Both);
    }
    pub fn peer(&self) -> Option<std::net::SocketAddr> {
        self.stream.peer_addr().ok()
    }
    /// How long a read waits for the other side to say something.
    pub fn patience(&self, limit: Option<Duration>) {
        let _ = self.stream.set_read_timeout(limit);
    }
}

/// The reading side of a [`Wire`], for one thread.
pub struct Reader {
    wire: Arc<Wire>,
    raw: Vec<u8>,
    /// Why the stream ended, unless the other side closed it.
    pub failed: Option<io::Error>,
    /// What is read must be there by then, however slowly it drips.
    pub deadline: Option<Instant>,
}
impl Reader {
    pub fn new(wire: &Arc<Wire>) -> Self {
        Self {
            wire: wire.clone(),
            raw: vec![0; 16 * 1024],
            deadline: None,
            failed: None,
        }
    }
    fn next(&mut self, out: &mut [u8]) -> io::Result<usize> {
        loop {
            if self.deadline.is_some_and(|d| Instant::now() > d) {
                return Err(io::ErrorKind::TimedOut.into());
            }
            let Some(tls) = &self.wire.tls else {
                return (&self.wire.stream).read(out);
            };
            let ready = tls.lock().map_err(|_| broken("tls"))?.reader().read(out);
            match ready {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                r => return r,
            }
            // The lock is free while the thread waits.
            let n = (&self.wire.stream).read(&mut self.raw)?;
            if n == 0 {
                return Ok(0);
            }
            let (answer, result) = {
                let mut c = tls.lock().map_err(|_| broken("tls"))?;
                let mut bytes = &self.raw[..n];
                let mut result = Ok(());
                while !bytes.is_empty() && result.is_ok() {
                    c.read_tls(&mut bytes)?;
                    result = c.process_new_packets().map(|_| ());
                }
                (c.wants_write(), result)
            };
            if answer {
                self.wire.write(&[])?;
            }
            result.map_err(broken)?;
        }
    }
}
impl Read for Reader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        self.next(out).inspect_err(|e| {
            if e.kind() != io::ErrorKind::Interrupted {
                self.failed = Some(io::Error::new(e.kind(), e.to_string()));
            }
        })
    }
}

/// The client's side of TLS: the usual authorities and, for a server without
/// a domain, the one in `authority` (PEM).
pub fn client_config(authority: Option<&str>) -> crate::Result<Arc<ClientConfig>> {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    if let Some(pem) = authority {
        for c in CertificateDer::pem_slice_iter(pem.as_bytes()) {
            roots.add(c.map_err(|e| e.to_string())?)?;
        }
    }
    let config = ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(config))
}

fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// The server's side, with the certificate chain and the key of two PEM
/// files. A renewed certificate is taken up while the server runs.
pub fn server_config(chain: PathBuf, key: PathBuf) -> crate::Result<Arc<ServerConfig>> {
    let files = Certificate {
        shown: Mutex::new((load_key(&chain, &key)?, modified(&chain), Instant::now())),
        chain,
        key,
    };
    let config = ServerConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_cert_resolver(Arc::new(files));
    Ok(Arc::new(config))
}

#[derive(Debug)]
struct Certificate {
    chain: PathBuf,
    key: PathBuf,
    shown: Mutex<(Arc<CertifiedKey>, Option<SystemTime>, Instant)>,
}
fn modified(path: &PathBuf) -> Option<SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}
fn load_key(chain: &PathBuf, key: &PathBuf) -> crate::Result<Arc<CertifiedKey>> {
    let told = |p: &PathBuf, e: &dyn std::fmt::Display| format!("{}: {e}", p.display());
    let certificates = CertificateDer::pem_file_iter(chain)
        .and_then(|c| c.collect::<Result<Vec<_>, _>>())
        .map_err(|e| told(chain, &e))?;
    let key_der = PrivateKeyDer::from_pem_file(key).map_err(|e| told(key, &e))?;
    let signing =
        rustls::crypto::ring::sign::any_supported_type(&key_der).map_err(|e| told(key, &e))?;
    let certified = CertifiedKey::new(certificates, signing);
    certified.keys_match().map_err(|e| told(key, &e))?;
    Ok(Arc::new(certified))
}
impl ResolvesServerCert for Certificate {
    fn resolve(&self, _: ClientHello) -> Option<Arc<CertifiedKey>> {
        let mut shown = self.shown.lock().ok()?;
        if shown.2.elapsed() > Duration::from_secs(60) {
            shown.2 = Instant::now();
            let now = modified(&self.chain);
            if now != shown.1
                && let Ok(new) = load_key(&self.chain, &self.key)
            {
                shown.0 = new;
                shown.1 = now;
            }
        }
        Some(shown.0.clone())
    }
}
