//! What the servers have in common: they accept links, read a message a line
//! and keep each client within its limits. What the messages mean is the
//! [`Service`]'s.
use super::{
    read_line,
    wire::{Reader, Wire},
};
use rustls::ServerConfig;
use serde::de::DeserializeOwned;
use std::{
    collections::BTreeMap,
    io::BufReader,
    net::{IpAddr, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        mpsc::{Sender, channel},
    },
    time::{Duration, Instant},
};

/// What may wait to be sent to a client that does not read.
const QUEUE_BYTES: usize = 32 << 20;

pub trait Service: Send + 'static {
    type In: DeserializeOwned;
    /// A new link; it is dropped after [`Out::finish`].
    fn open(&mut self, conn: u64, out: Out);
    fn handle(&mut self, conn: u64, message: Self::In);
    fn gone(&mut self, conn: u64);
    fn tick(&mut self, now: Instant);
    /// The server was stopped on purpose.
    fn closed(&mut self) {}
}

/// Where a client's messages go; its own thread sends them.
#[derive(Clone)]
pub struct Out {
    queue: Sender<Option<Arc<str>>>,
    waiting: Arc<AtomicUsize>,
    wire: Arc<Wire>,
}
impl Out {
    pub fn send(&self, line: Arc<str>) {
        let n = line.len();
        if self.waiting.fetch_add(n, Ordering::Relaxed) + n > QUEUE_BYTES {
            self.wire.close();
            return;
        }
        let _ = self.queue.send(Some(line));
    }
    /// Close the link once what was sent is on its way.
    pub fn finish(&self) {
        let _ = self.queue.send(None);
    }
    pub fn close(&self) {
        self.wire.close();
    }
}

/// So much a second, and so much at once.
#[derive(Clone, Copy, Debug)]
pub struct Rate {
    pub each_second: f64,
    pub at_once: f64,
}
struct Bucket {
    rate: Rate,
    left: f64,
    at: Instant,
}
impl Bucket {
    fn new(rate: Rate) -> Self {
        Self {
            rate,
            left: rate.at_once,
            at: Instant::now(),
        }
    }
    fn take(&mut self, n: f64) -> bool {
        let now = Instant::now();
        let gained = now.duration_since(self.at).as_secs_f64() * self.rate.each_second;
        self.left = (self.left + gained).min(self.rate.at_once);
        self.at = now;
        self.left -= n;
        self.left >= 0.
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub links: usize,
    pub links_each_address: usize,
    /// How long a client may say nothing before it is taken for lost.
    pub silence: Duration,
    /// How long it has to say its first word.
    pub greeting: Option<Duration>,
    pub messages: Option<Rate>,
    pub bytes: Option<Rate>,
}

/// A running server; dropping it does not stop it, [`Handle::stop`] does.
#[derive(Clone)]
pub struct Handle {
    pub address: SocketAddr,
    stop: Arc<AtomicBool>,
    open: Arc<Mutex<Vec<Weak<Wire>>>>,
}
impl Handle {
    pub(super) fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
    /// No more links, and those there are end.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        for wire in self.open.lock().unwrap().drain(..) {
            if let Some(wire) = wire.upgrade() {
                wire.close();
            }
        }
        // Wake the listener.
        let _ = TcpStream::connect_timeout(&self.address, Duration::from_millis(200));
    }
}

/// Listen on `bind` (such as `0.0.0.0:47600`) on threads of their own;
/// `refusal` is told to who finds the server full.
pub fn spawn<S: Service>(
    bind: &str,
    service: Arc<Mutex<S>>,
    tls: Option<Arc<ServerConfig>>,
    limits: Limits,
    refusal: Arc<str>,
) -> crate::Result<Handle> {
    let listener = TcpListener::bind(bind)?;
    let address = listener.local_addr()?;
    let stop = Arc::new(AtomicBool::new(false));
    let open: Arc<Mutex<Vec<Weak<Wire>>>> = Arc::default();
    {
        let service = service.clone();
        let stop = stop.clone();
        std::thread::Builder::new()
            .name("Turni".into())
            .spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    service.lock().unwrap().tick(Instant::now());
                    std::thread::sleep(Duration::from_millis(5));
                }
                service.lock().unwrap().closed();
            })?;
    }
    {
        let stop = stop.clone();
        let open = open.clone();
        let links: Arc<Mutex<BTreeMap<IpAddr, usize>>> = Arc::default();
        let next = AtomicU64::new(1);
        std::thread::Builder::new()
            .name("Server".into())
            .spawn(move || {
                for stream in listener.incoming() {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let Ok(stream) = stream else {
                        // Too many open files: wait for some to close.
                        std::thread::sleep(Duration::from_millis(50));
                        continue;
                    };
                    let Ok(peer) = stream.peer_addr() else {
                        continue;
                    };
                    let seat = Seat::take(&links, peer.ip(), &limits);
                    let conn = next.fetch_add(1, Ordering::Relaxed);
                    let (service, tls, refusal) = (service.clone(), tls.clone(), refusal.clone());
                    let Ok(wire) = Wire::accept(stream, tls) else {
                        continue;
                    };
                    {
                        let mut open = open.lock().unwrap();
                        open.retain(|w| w.strong_count() > 0);
                        open.push(Arc::downgrade(&wire));
                    }
                    let _ = std::thread::Builder::new()
                        .name("Cliente".into())
                        .spawn(move || match seat {
                            Some(_seat) => serve(service, wire, conn, limits),
                            None => refuse(wire, &refusal),
                        });
                }
            })?;
    }
    Ok(Handle {
        address,
        stop,
        open,
    })
}

/// A link's place among those of the server and of its address.
struct Seat(Arc<Mutex<BTreeMap<IpAddr, usize>>>, IpAddr);
impl Seat {
    fn take(
        links: &Arc<Mutex<BTreeMap<IpAddr, usize>>>,
        ip: IpAddr,
        limits: &Limits,
    ) -> Option<Self> {
        let mut l = links.lock().unwrap();
        let own = l.get(&ip).copied().unwrap_or(0);
        if own >= limits.links_each_address || l.values().sum::<usize>() >= limits.links {
            return None;
        }
        l.insert(ip, own + 1);
        Some(Self(links.clone(), ip))
    }
}
impl Drop for Seat {
    fn drop(&mut self) {
        let mut l = self.0.lock().unwrap();
        if let Some(n) = l.get_mut(&self.1) {
            *n -= 1;
            if *n == 0 {
                l.remove(&self.1);
            }
        }
    }
}

fn refuse(wire: Arc<Wire>, refusal: &str) {
    // Under TLS the refusal needs the greeting first: a few reads at most.
    let _ = wire.write(refusal.as_bytes());
    wire.patience(Some(Duration::from_secs(2)));
    let mut reader = Reader::new(&wire);
    reader.deadline = Some(Instant::now() + Duration::from_secs(2));
    let mut buf = [0; 256];
    let _ = std::io::Read::read(&mut reader, &mut buf);
    wire.close();
}

fn serve<S: Service>(service: Arc<Mutex<S>>, wire: Arc<Wire>, conn: u64, limits: Limits) {
    let (queue, lines) = channel::<Option<Arc<str>>>();
    let waiting = Arc::new(AtomicUsize::new(0));
    let out = Out {
        queue,
        waiting: waiting.clone(),
        wire: wire.clone(),
    };
    let writer = wire.clone();
    let _ = std::thread::Builder::new()
        .name("Invio".into())
        .spawn(move || {
            // The lines that wait go out together.
            let mut batch = Vec::new();
            'link: while let Ok(first) = lines.recv() {
                batch.clear();
                let mut last = false;
                let mut next = Some(first);
                while let Some(line) = next {
                    match line {
                        Some(line) => batch.extend_from_slice(line.as_bytes()),
                        None => {
                            last = true;
                            break;
                        }
                    }
                    next = (batch.len() < 64 * 1024)
                        .then(|| lines.try_recv().ok())
                        .flatten();
                }
                let sent = writer.write(&batch).is_ok();
                waiting.fetch_sub(batch.len(), Ordering::Relaxed);
                if !sent || last {
                    break 'link;
                }
            }
            writer.close();
        });
    service.lock().unwrap().open(conn, out);
    let mut reader = BufReader::new(Reader::new(&wire));
    if let Some(greeting) = limits.greeting {
        wire.patience(Some(greeting));
        reader.get_mut().deadline = Some(Instant::now() + greeting);
    } else {
        wire.patience(Some(limits.silence));
    }
    let mut greeted = false;
    let mut messages = limits.messages.map(Bucket::new);
    let mut bytes = limits.bytes.map(Bucket::new);
    let mut buf = Vec::new();
    while read_line(&mut reader, &mut buf).is_some() {
        let within = messages.as_mut().is_none_or(|b| b.take(1.))
            && bytes.as_mut().is_none_or(|b| b.take(buf.len() as f64));
        if !within {
            log(&format!("{conn}: troppi messaggi, chiuso"));
            break;
        }
        if buf.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let Ok(m) = serde_json::from_slice::<S::In>(&buf) else {
            break;
        };
        if !greeted {
            greeted = true;
            reader.get_mut().deadline = None;
            wire.patience(Some(limits.silence));
        }
        service.lock().unwrap().handle(conn, m);
    }
    service.lock().unwrap().gone(conn);
    wire.close();
}

/// Whether a server of this computer listens on the port of `bind`.
pub fn answers(bind: &str) -> bool {
    bind.rsplit_once(':')
        .and_then(|(_, port)| port.parse::<u16>().ok())
        .is_some_and(|port| {
            let address = SocketAddr::from(([127, 0, 0, 1], port));
            TcpStream::connect_timeout(&address, Duration::from_secs(3)).is_ok()
        })
}

pub(crate) fn log(text: &str) {
    if std::env::var_os("RETZAR_SERVER_QUIET").is_none() {
        eprintln!("{text}");
    }
}
