//! The game's side of a network game. The interface and the game speak to a
//! [`Transport`] and do not know which way the messages go: straight to a
//! room server ([`TcpDirect`]) or through the lobby and its relays
//! ([`Online`]). Nothing here waits: links are opened, kept and taken up
//! again on threads of their own.
use super::{
    FromServer, GAME_KEEP_ALIVE, GAME_SILENCE, KEEP_ALIVE, PROTOCOL, Resume, ToServer, encode,
    read_line,
    wire::{Reader, Wire},
    with_port,
};
use rustls::ClientConfig;
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    io::BufReader,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
        mpsc::{RecvTimeoutError, Sender, channel},
    },
    time::{Duration, Instant},
};

/// How long opening a link may take, for each address of a name.
const DIAL_LIMIT: Duration = Duration::from_secs(5);
/// How long a player tries to come back to a game; the servers keep a game
/// nobody is at for as long.
/// The server may be a player's own game, which has to be opened again.
const RETURN_LIMIT: Duration = Duration::from_secs(900);
/// Before a player is told that no relay can be reached from here.
const RELAY_TRIES: u32 = 3;
const RELAY_PAUSE: Duration = Duration::from_millis(1500);
const NO_TURN: u64 = u64::MAX;

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Connecting,
    Up,
    /// The link with the game broke at that moment; the game tries again.
    Returning(Instant),
    Closed {
        /// In Italian, for [`crate::lang::tr`].
        reason: String,
        /// The server had answered before.
        reached: bool,
    },
}

/// What leads back to a game being played, even after closing the program.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ticket {
    pub online: bool,
    pub address: String,
    pub token: String,
}

pub trait Transport: Send + Sync {
    fn send(&self, message: &ToServer);
    /// The messages that arrived, in order.
    fn poll(&self) -> Vec<FromServer>;
    fn status(&self) -> Status;
    /// The way back to the game being played.
    fn ticket(&self) -> Option<Ticket>;
}

struct Dial {
    address: String,
    tls: Option<Arc<ClientConfig>>,
    keep_alive: Duration,
    /// How long the other side may say nothing outside a game, if watched.
    silence: Option<Duration>,
}
struct Shared {
    dial: Dial,
    /// To the thread that writes, none while there is no link.
    out: Mutex<Option<Sender<Option<String>>>>,
    /// What was said before the first link was there.
    early: Mutex<Vec<String>>,
    inbox: Mutex<VecDeque<FromServer>>,
    status: Mutex<Status>,
    token: Mutex<Option<String>>,
    /// The first turn of the game not received.
    next: AtomicU64,
    /// A game is being played over it: it is worth coming back.
    playing: AtomicBool,
    orders: Mutex<Orders>,
    /// The player's number, which marks its orders in the turns.
    id: AtomicU32,
    dropped: AtomicBool,
    heard: Mutex<Instant>,
}
/// The orders given in the game being played: each keeps its number until a
/// turn brings it back, and goes again when the link broke before that.
#[derive(Default)]
struct Orders {
    /// The number of the last one given.
    last: u64,
    /// Those no turn brought back yet, oldest first.
    sent: VecDeque<(u64, serde_json::Value)>,
    /// They go out as they are given. Not from the link's break until the
    /// server said which ones it took: they wait here in their order.
    flowing: bool,
    /// The game of a closed program is opened again: its numbers go on.
    reopened: bool,
}
impl Orders {
    fn line(seq: u64, data: &serde_json::Value) -> String {
        encode(&ToServer::Order {
            seq,
            data: data.clone(),
        })
    }
    /// A new order; its line, if it may go at once.
    fn give(&mut self, data: &serde_json::Value) -> Option<String> {
        self.last += 1;
        self.sent.push_back((self.last, data.clone()));
        self.flowing.then(|| Self::line(self.last, data))
    }
    /// The server took them up to `seq`: the lines of the others, to send.
    fn resume(&mut self, seq: u64) -> Vec<String> {
        while self.sent.front().is_some_and(|(n, _)| *n <= seq) {
            self.sent.pop_front();
        }
        // A program closed and opened again numbers on from there.
        self.last = self.last.max(seq);
        self.flowing = true;
        (self.sent.iter()).map(|(n, d)| Self::line(*n, d)).collect()
    }
    /// A turn brought `n` of them back.
    fn returned(&mut self, n: usize) {
        self.sent.drain(..n.min(self.sent.len()));
    }
}
fn hold<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// A link with one server, which comes back to its game by itself.
struct Link(Arc<Shared>);
impl Link {
    fn open(dial: Dial, greeting: ToServer) -> crate::Result<Self> {
        let token = match &greeting {
            ToServer::Hello {
                resume: Some(r), ..
            } => Some(r.token.clone()),
            _ => None,
        };
        let shared = Arc::new(Shared {
            dial,
            out: Mutex::new(None),
            early: Mutex::new(Vec::new()),
            inbox: Mutex::default(),
            status: Mutex::new(Status::Connecting),
            playing: AtomicBool::new(token.is_some()),
            orders: Mutex::default(),
            token: Mutex::new(token),
            next: AtomicU64::new(NO_TURN),
            id: AtomicU32::new(0),
            dropped: AtomicBool::new(false),
            heard: Mutex::new(Instant::now()),
        });
        let worker = shared.clone();
        std::thread::Builder::new()
            .name("Rete".into())
            .spawn(move || worker.work(greeting))?;
        Ok(Self(shared))
    }
    fn send(&self, message: &ToServer) {
        let s = &self.0;
        if matches!(message, ToServer::Quit | ToServer::Leave) {
            s.playing.store(false, Ordering::Relaxed);
        }
        if let ToServer::Order { data, .. } = message {
            // Under the lock until it is in the writer's hands, so that the
            // orders go in the order they were given.
            let mut orders = hold(&s.orders);
            if let Some(line) = orders.give(data)
                && let Some(out) = &*hold(&s.out)
            {
                let _ = out.send(Some(line));
            }
            return;
        }
        let line = encode(message);
        let out = hold(&s.out);
        match &*out {
            Some(out) => {
                let _ = out.send(Some(line));
            }
            None if *hold(&s.status) == Status::Connecting => hold(&s.early).push(line),
            // What was written, or that the map is open, goes when the link
            // is back; a fingerprint of now says nothing then.
            None if matches!(
                (&*hold(&s.status), message),
                (Status::Returning(_), ToServer::Chat { .. } | ToServer::Loaded)
            ) =>
            {
                hold(&s.early).push(line)
            }
            None => {}
        }
    }
    fn poll(&self) -> Vec<FromServer> {
        hold(&self.0.inbox).drain(..).collect()
    }
    /// Once closed, only after every message was read.
    fn status(&self) -> Status {
        let status = hold(&self.0.status).clone();
        if matches!(status, Status::Closed { .. }) && !hold(&self.0.inbox).is_empty() {
            return Status::Up;
        }
        status
    }
    fn ticket(&self, online: bool) -> Option<Ticket> {
        let s = &self.0;
        s.playing.load(Ordering::Relaxed).then_some(())?;
        Some(Ticket {
            online,
            address: self.0.dial.address.clone(),
            token: hold(&self.0.token).clone()?,
        })
    }
}
impl Drop for Link {
    fn drop(&mut self) {
        self.0.dropped.store(true, Ordering::Relaxed);
        // What was said last still goes out.
        if let Some(out) = hold(&self.0.out).take() {
            let _ = out.send(None);
        }
    }
}

enum End {
    /// The server will have nothing more to do with this player.
    Final(String),
    Broken(String),
}
impl Shared {
    fn work(self: Arc<Self>, mut greeting: ToServer) {
        let mut reached = false;
        let mut lost_at: Option<Instant> = None;
        let mut pause = Duration::from_millis(500);
        loop {
            let mut greeted = false;
            let end = self.link(&greeting, &mut greeted);
            hold(&self.orders).flowing = false;
            *hold(&self.out) = None;
            reached |= greeted;
            if self.dropped.load(Ordering::Relaxed) {
                return;
            }
            let (reason, back) = match end {
                End::Final(reason) => (reason, false),
                End::Broken(reason) => (reason, true),
            };
            if greeted {
                lost_at = None;
                pause = Duration::from_millis(500);
            }
            let since = *lost_at.get_or_insert_with(Instant::now);
            let token = hold(&self.token).clone();
            let next = self.next.load(Ordering::Relaxed);
            let token = token.filter(|_| {
                back && self.playing.load(Ordering::Relaxed)
                    && since.elapsed() < RETURN_LIMIT
            });
            let Some(token) = token else {
                *hold(&self.status) = Status::Closed { reason, reached };
                return;
            };
            *hold(&self.status) = Status::Returning(since);
            let until = Instant::now() + pause;
            while Instant::now() < until {
                if self.dropped.load(Ordering::Relaxed) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            pause = (pause * 2).min(Duration::from_secs(5));
            greeting = hello(
                "",
                "",
                Some(Resume {
                    token,
                    next: (next != NO_TURN).then_some(next),
                }),
            );
        }
    }

    /// One link, from its greeting to its end.
    fn link(self: &Arc<Self>, greeting: &ToServer, greeted: &mut bool) -> End {
        let wire = match Wire::dial(&self.dial.address, self.dial.tls.clone(), DIAL_LIMIT) {
            Ok(w) => w,
            Err(e) => return End::Broken(explain(&e)),
        };
        // A server that takes the link and says nothing.
        wire.patience(Some(Duration::from_secs(15)));
        if let Err(e) = wire.write(encode(greeting).as_bytes()) {
            return End::Broken(explain(&e));
        }
        *hold(&self.heard) = Instant::now();
        let mut reader = BufReader::new(Reader::new(&wire));
        let mut buf = Vec::new();
        let end = loop {
            if read_line(&mut reader, &mut buf).is_none() {
                let failed = reader.get_ref().failed.as_ref();
                break End::Broken(failed.map_or("Connessione chiusa dal server".into(), explain));
            }
            *hold(&self.heard) = Instant::now();
            if buf.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            let m = match serde_json::from_slice::<FromServer>(&buf) {
                Ok(m) => m,
                Err(e) => break End::Final(format!("Messaggio non valido dal server: {e}")),
            };
            match &m {
                FromServer::Welcome { id, resume, .. } if !*greeted => {
                    *greeted = true;
                    self.id.store(*id, Ordering::Relaxed);
                    wire.patience(None);
                    if let Some(token) = resume {
                        *hold(&self.token) = Some(token.clone());
                    }
                    if self.dropped.load(Ordering::Relaxed) {
                        break End::Final(String::new());
                    }
                    self.start_writer(&wire);
                    *hold(&self.status) = Status::Up;
                }
                // A refusal before the welcome is why the link will end.
                FromServer::Error { text } if !*greeted => break End::Final(text.clone()),
                FromServer::Start { .. } => {
                    self.next.store(0, Ordering::Relaxed);
                    self.playing.store(true, Ordering::Relaxed);
                    // Another game than the one before, unless `Resumed` just
                    // said how many orders its player had given in it.
                    let mut own = hold(&self.orders);
                    if !std::mem::take(&mut own.reopened) {
                        *own = Orders {
                            flowing: true,
                            ..Default::default()
                        };
                    }
                }
                FromServer::Resumed { open, orders } => {
                    let mut own = hold(&self.orders);
                    own.reopened = !open;
                    let again = own.resume(*orders);
                    if let Some(out) = &*hold(&self.out) {
                        for line in again {
                            let _ = out.send(Some(line));
                        }
                    }
                }
                FromServer::Turn { n, orders } => {
                    self.next.store(n + 1, Ordering::Relaxed);
                    let own = self.id.load(Ordering::Relaxed);
                    let back = orders.iter().filter(|(id, _)| *id == own).count();
                    if back > 0 {
                        hold(&self.orders).returned(back);
                    }
                }
                FromServer::Resync { turn } => self.next.store(*turn, Ordering::Relaxed),
                FromServer::Lost { reason } => break End::Final(reason.clone()),
                _ => {}
            }
            hold(&self.inbox).push_back(m);
        };
        wire.close();
        end
    }

    /// The thread that writes to this link, says now and then that the game
    /// is there and notices when the server no longer is.
    fn start_writer(self: &Arc<Self>, wire: &Arc<Wire>) {
        let (out, lines) = channel::<Option<String>>();
        {
            let mut kept = hold(&self.out);
            for line in hold(&self.early).drain(..) {
                let _ = out.send(Some(line));
            }
            *kept = Some(out);
        }
        let (wire, shared) = (wire.clone(), Arc::downgrade(self));
        let (keep, silence) = (self.dial.keep_alive, self.dial.silence);
        let ping = encode(&ToServer::Ping);
        let _ = std::thread::Builder::new()
            .name("Presenza".into())
            .spawn(move || {
                let mut pinged = Instant::now();
                loop {
                    let text = match lines.recv_timeout(keep.min(GAME_KEEP_ALIVE) / 2) {
                        Ok(Some(line)) => line,
                        Ok(None) | Err(RecvTimeoutError::Disconnected) => break,
                        Err(RecvTimeoutError::Timeout) => String::new(),
                    };
                    if !text.is_empty() && wire.write(text.as_bytes()).is_err() {
                        break;
                    }
                    let Some(shared) = shared.upgrade() else {
                        break;
                    };
                    let playing = shared.playing.load(Ordering::Relaxed);
                    let every = if playing {
                        keep.min(GAME_KEEP_ALIVE)
                    } else {
                        keep
                    };
                    if pinged.elapsed() >= every {
                        pinged = Instant::now();
                        if wire.write(ping.as_bytes()).is_err() {
                            break;
                        }
                    }
                    let limit = if playing { Some(GAME_SILENCE) } else { silence };
                    if limit.is_some_and(|l| hold(&shared.heard).elapsed() > l) {
                        break;
                    }
                }
                wire.close();
            });
    }
}

fn hello(name: &str, version: &str, resume: Option<Resume>) -> ToServer {
    greeting(name, version, resume, None)
}
fn greeting(name: &str, version: &str, resume: Option<Resume>, key: Option<String>) -> ToServer {
    ToServer::Hello {
        name: name.to_owned(),
        protocol: PROTOCOL,
        version: version.to_owned(),
        able: true,
        resume,
        key,
    }
}

/// Why a server cannot be reached, in the player's words.
fn explain(e: &std::io::Error) -> String {
    use std::io::ErrorKind as K;
    match e.kind() {
        K::ConnectionRefused => "nessun server risponde a quell'indirizzo e porta",
        K::TimedOut | K::WouldBlock => "il server non risponde (tempo scaduto)",
        K::NotFound => "indirizzo non trovato",
        K::NetworkUnreachable | K::HostUnreachable | K::NetworkDown | K::AddrNotAvailable => {
            "nessuna connessione di rete verso il server"
        }
        K::InvalidData => "il server non è quello atteso (certificato non valido)",
        K::ConnectionReset | K::ConnectionAborted | K::BrokenPipe => {
            "Connessione chiusa dal server"
        }
        _ => return e.to_string(),
    }
    .to_owned()
}

/// The TCP/IP mode: straight to a room server at an address the player
/// wrote. It has nothing to do with the lobby or the relays.
pub struct TcpDirect(Link);
impl TcpDirect {
    /// Start connecting; [`Transport::status`] tells how it goes.
    pub fn open(address: &str, name: &str, version: &str) -> crate::Result<Self> {
        Self::open_with(address, name, version, KEEP_ALIVE)
    }
    pub(crate) fn open_with(
        address: &str,
        name: &str,
        version: &str,
        keep_alive: Duration,
    ) -> crate::Result<Self> {
        Ok(Self(Link::open(
            Self::dial(with_port(address), keep_alive),
            hello(name, version, None),
        )?))
    }
    /// Back to the game of a closed program.
    pub fn resume(ticket: &Ticket) -> crate::Result<Self> {
        let resume = Resume {
            token: ticket.token.clone(),
            next: None,
        };
        Ok(Self(Link::open(
            Self::dial(ticket.address.clone(), KEEP_ALIVE),
            hello("", "", Some(resume)),
        )?))
    }
    fn dial(address: String, keep_alive: Duration) -> Dial {
        Dial {
            address,
            tls: None,
            keep_alive,
            silence: None,
        }
    }
    pub fn address(&self) -> &str {
        &self.0.0.dial.address
    }
}
impl Transport for TcpDirect {
    fn send(&self, message: &ToServer) {
        self.0.send(message);
    }
    fn poll(&self) -> Vec<FromServer> {
        self.0.poll()
    }
    fn status(&self) -> Status {
        self.0.status()
    }
    fn ticket(&self) -> Option<Ticket> {
        self.0.ticket(false)
    }
}

/// Where the online mode's lobby is, read from `online.json` beside the
/// game when there is one.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Service {
    /// host:port; without a port, [`super::lobby::PORT`].
    pub lobby: String,
    /// Only a server on this computer goes without, for tests.
    pub tls: bool,
    /// The authority of a server without a domain of its own: a PEM file
    /// beside the game.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub authority: String,
}
impl Default for Service {
    fn default() -> Self {
        Self {
            lobby: option_env!("RETZAR_LOBBY").unwrap_or_default().into(),
            tls: true,
            authority: String::new(),
        }
    }
}
impl Service {
    pub const FILE: &str = "online.json";
    pub fn load(root: &std::path::Path) -> crate::Result<Self> {
        match std::fs::read(root.join(Self::FILE)) {
            Ok(bytes) => {
                serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", Self::FILE).into())
            }
            Err(_) => Ok(Self::default()),
        }
    }
    /// The lobby's address with its port; none when there is no lobby yet.
    fn address(&self) -> Option<String> {
        let a = self.lobby.trim();
        let ported = |a: &str| {
            a.rsplit_once(':').is_some_and(|(h, p)| {
                p.parse::<u16>().is_ok() && (!h.contains(':') || h.ends_with(']'))
            })
        };
        match a {
            "" => None,
            a if ported(a) => Some(a.into()),
            a => Some(format!("{a}:{}", super::lobby::PORT)),
        }
    }
    fn config(&self, root: &std::path::Path) -> crate::Result<Option<Arc<ClientConfig>>> {
        if !self.tls {
            return Ok(None);
        }
        let pem = match self.authority.trim() {
            "" => None,
            file => {
                Some(std::fs::read_to_string(root.join(file)).map_err(|e| format!("{file}: {e}"))?)
            }
        };
        super::wire::client_config(pem.as_deref()).map(Some)
    }
}

/// The online mode: the lobby for the rooms and, during a game, a relay.
/// Every link goes outwards; no address is ever shown.
pub struct Online {
    tls: Option<Arc<ClientConfig>>,
    /// None for a game taken up again on its relay alone.
    lobby: Option<Link>,
    relay: Mutex<Option<Link>>,
    /// The way to the relays was tried, and whether it failed.
    tried: Arc<Mutex<Tried>>,
}
#[derive(Default)]
struct Tried {
    address: String,
    failed: bool,
}
impl Online {
    pub fn open(
        service: &Service,
        root: &std::path::Path,
        name: &str,
        version: &str,
        key: Option<String>,
    ) -> crate::Result<Self> {
        let address = service.address().ok_or_else(|| {
            crate::invalid("Questa copia del gioco non ha ancora un server per le partite online")
        })?;
        let tls = service.config(root)?;
        let lobby = Link::open(
            Self::dial(address, tls.clone()),
            greeting(name, version, None, key),
        )?;
        Ok(Self {
            tls,
            lobby: Some(lobby),
            relay: Mutex::new(None),
            tried: Arc::default(),
        })
    }
    pub fn resume(
        ticket: &Ticket,
        service: &Service,
        root: &std::path::Path,
    ) -> crate::Result<Self> {
        let tls = service.config(root)?;
        let resume = Resume {
            token: ticket.token.clone(),
            next: None,
        };
        let relay = Link::open(
            Self::dial(ticket.address.clone(), tls.clone()),
            hello("", "", Some(resume)),
        )?;
        Ok(Self {
            tls,
            lobby: None,
            relay: Mutex::new(Some(relay)),
            tried: Arc::default(),
        })
    }
    fn dial(address: String, tls: Option<Arc<ClientConfig>>) -> Dial {
        Dial {
            address,
            tls,
            keep_alive: Duration::from_secs(10),
            silence: Some(Duration::from_secs(40)),
        }
    }
    /// See now whether this computer reaches the relays, not when the game
    /// of a full room starts.
    fn try_relay(&self, address: String) {
        {
            let mut t = hold(&self.tried);
            if t.address == address {
                return;
            }
            t.address = address.clone();
        }
        let (tls, tried) = (self.tls.clone(), self.tried.clone());
        let _ = std::thread::Builder::new()
            .name("Prova relay".into())
            .spawn(move || {
                let reached = || {
                    let wire = Wire::dial(&address, tls.clone(), DIAL_LIMIT)?;
                    wire.patience(Some(DIAL_LIMIT));
                    wire.write(encode(&ToServer::Ping).as_bytes())?;
                    let mut reader = BufReader::new(Reader::new(&wire));
                    let answer = read_line(&mut reader, &mut Vec::new());
                    wire.close();
                    answer.ok_or_else(|| std::io::Error::from(std::io::ErrorKind::TimedOut))
                };
                // One failure may be a moment of a bad network, or a relay
                // that is starting again: that is no reason to lose the seat.
                let lost = (0..RELAY_TRIES).all(|n| {
                    if n > 0 {
                        std::thread::sleep(RELAY_PAUSE);
                    }
                    reached().is_err()
                });
                if lost {
                    let mut t = hold(&tried);
                    t.address.clear();
                    t.failed = true;
                }
            });
    }
}
impl Transport for Online {
    fn send(&self, message: &ToServer) {
        let mut relay = hold(&self.relay);
        match message {
            ToServer::Quit | ToServer::Leave => {
                if let Some(r) = relay.take() {
                    r.send(message);
                }
                if let Some(l) = &self.lobby {
                    l.send(&ToServer::Leave);
                }
            }
            ToServer::Loaded
            | ToServer::Order { .. }
            | ToServer::Check { .. }
            | ToServer::Report(_)
            | ToServer::State(_) => {
                if let Some(r) = &*relay {
                    r.send(message);
                }
            }
            ToServer::Chat { .. } if relay.is_some() => relay.as_ref().unwrap().send(message),
            m => {
                if let Some(l) = &self.lobby {
                    l.send(m);
                }
            }
        }
    }
    fn poll(&self) -> Vec<FromServer> {
        let mut out = Vec::new();
        let mut relay = hold(&self.relay);
        for m in self.lobby.iter().flat_map(Link::poll) {
            match m {
                FromServer::Relays { address } => self.try_relay(address),
                FromServer::Relay { address, pass } => {
                    let protocol = PROTOCOL;
                    match Link::open(
                        Self::dial(address, self.tls.clone()),
                        ToServer::Enter { protocol, pass },
                    ) {
                        Ok(link) => *relay = Some(link),
                        Err(e) => out.push(FromServer::Lost {
                            reason: e.to_string(),
                        }),
                    }
                }
                // The room is of no interest during its game.
                FromServer::Room { .. } | FromServer::Left { .. } | FromServer::Chat { .. }
                    if relay.is_some() => {}
                m => out.push(m),
            }
        }
        if std::mem::take(&mut hold(&self.tried).failed)
            && relay.is_none()
            && let Some(l) = &self.lobby
        {
            // A player who cannot reach the games would only stop them.
            l.send(&ToServer::Leave);
            out.push(FromServer::Lost {
                reason: "Non si raggiunge il servizio delle partite (relay)".into(),
            });
        }
        if let Some(r) = &*relay {
            for m in r.poll() {
                // The number the relay gives is the lobby's.
                if self.lobby.is_none() || !matches!(m, FromServer::Welcome { .. }) {
                    out.push(m);
                }
            }
            if let Status::Closed { reason, .. } = r.status()
                && self.lobby.is_some()
            {
                *relay = None;
                out.push(FromServer::Lost { reason });
            }
        }
        out
    }
    fn status(&self) -> Status {
        match (&*hold(&self.relay), &self.lobby) {
            (Some(r), _) => r.status(),
            (None, Some(l)) => l.status(),
            (None, None) => Status::Closed {
                reason: "La partita è finita".into(),
                reached: true,
            },
        }
    }
    fn ticket(&self) -> Option<Ticket> {
        hold(&self.relay).as_ref()?.ticket(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn seqs(lines: &[String]) -> Vec<u64> {
        let seq = |l: &String| match serde_json::from_str(l).unwrap() {
            ToServer::Order { seq, .. } => seq,
            m => panic!("{m:?}"),
        };
        lines.iter().map(seq).collect()
    }
    /// What the player orders while the link is down goes out when it is
    /// back, once, in its order, after what had been sent without an answer.
    #[test]
    fn orders_given_without_a_link_go_out_when_it_is_back() {
        let mut o = Orders {
            flowing: true,
            ..Default::default()
        };
        for v in 1..=3 {
            assert_eq!(seqs(&[o.give(&json!(v)).unwrap()]), [v]);
        }
        // A turn brought the first one back; the link breaks.
        o.returned(1);
        o.flowing = false;
        assert!(o.give(&json!(4)).is_none());
        assert!(o.give(&json!(5)).is_none());
        // The server had taken the second one too.
        assert_eq!(seqs(&o.resume(2)), [3, 4, 5]);
        assert_eq!(seqs(&[o.give(&json!(6)).unwrap()]), [6]);
        o.returned(4);
        assert!(o.resume(6).is_empty());
        // A program opened again goes on from the server's number.
        let mut o = Orders::default();
        assert!(o.resume(41).is_empty());
        assert_eq!(seqs(&[o.give(&json!(1)).unwrap()]), [42]);
    }
}
