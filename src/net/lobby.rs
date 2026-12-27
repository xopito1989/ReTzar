//! The lobby of the online mode: it alone creates the rooms, lists them,
//! lets the players in and says when a game starts. No game passes through
//! it: when one starts it asks a relay ([`super::relay`]) to open it and
//! gives each player a pass for it. The rooms themselves are those of
//! [`super::server`].
//!
//! The relays connect to the lobby on a port of their own ([`Links`]), where
//! both prove to know the servers' secret ([`super::pass`]). A lobby that
//! stops takes no game with it.
use super::{
    FromServer, Member, encode,
    pass::{FromRelay, Keys, ToRelay, random},
    ranking::{Board, Contest},
    serve::{Handle, Limits, Out, Rate, Service, log, spawn},
    server::State,
};
use rustls::ServerConfig;
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub const PORT: u16 = 47_610;
/// Where the relays come in; not for the players.
pub const LINK_PORT: u16 = 47_612;
/// How long a relay has to open a game.
const OPEN_LIMIT: Duration = Duration::from_secs(10);
/// How long the games of a relay that went away keep their rooms: it may
/// come back with them.
const RELAY_LIMIT: Duration = Duration::from_secs(120);
/// Relays and lobby say something every [`super::GAME_KEEP_ALIVE`].
const LINK_SILENCE: Duration = Duration::from_secs(20);

/// What a player may ask in a while; the servers of the online mode are open
/// to everybody.
pub(super) fn limits(links: usize, bytes: f64) -> Limits {
    Limits {
        links,
        links_each_address: 48,
        silence: Duration::from_secs(60),
        greeting: Some(Duration::from_secs(10)),
        messages: Some(Rate {
            each_second: 60.,
            at_once: 400.,
        }),
        bytes: Some(Rate {
            each_second: bytes,
            at_once: 16. * bytes,
        }),
    }
}

/// The room's game on its relay.
#[derive(Clone, Debug)]
pub(super) struct Match {
    pub session: String,
    relay: String,
    since: Instant,
    opened: bool,
}

struct Link {
    out: Out,
    nonce: String,
    /// Set once it proved who it is.
    address: Option<String>,
    capacity: usize,
    games: usize,
    said: Instant,
}

/// The lobby's side of the relays.
pub(super) struct Desk {
    keys: Keys,
    links: BTreeMap<u64, Link>,
    /// When each relay was last there.
    seen: BTreeMap<String, Instant>,
    pub board: Board,
}
impl Desk {
    fn new(keys: Keys, board: Board) -> Self {
        Self {
            keys,
            board,
            links: BTreeMap::new(),
            seen: BTreeMap::new(),
        }
    }
    /// The freest relay.
    fn best(&mut self) -> Option<&mut Link> {
        self.links
            .values_mut()
            .filter(|l| l.address.is_some() && l.games < l.capacity)
            .min_by_key(|l| l.games)
    }
    pub fn relay(&self) -> Option<String> {
        self.links
            .values()
            .filter(|l| l.address.is_some() && l.games < l.capacity)
            .min_by_key(|l| l.games)
            .and_then(|l| l.address.clone())
    }
    /// Ask a relay to open a game.
    pub fn begin(
        &mut self,
        game: serde_json::Value,
        players: Vec<(u32, String, bool)>,
        contest: Option<Contest>,
    ) -> Option<Match> {
        let session = random(18);
        let link = self.best()?;
        link.games += 1;
        let players = players
            .into_iter()
            .map(|(id, name, _)| Member { id, name })
            .collect();
        link.out.send(
            encode(&ToRelay::Open {
                session: session.clone(),
                game,
                players,
                contest,
            })
            .into(),
        );
        Some(Match {
            session,
            relay: link.address.clone()?,
            since: Instant::now(),
            opened: false,
        })
    }
}

impl State {
    /// Games that did not open, and relays that do not come back.
    pub(super) fn watch_relays(&mut self, now: Instant) {
        let Some(desk) = &mut self.desk else {
            return;
        };
        let mut here = Vec::new();
        for l in desk.links.values_mut() {
            if now.saturating_duration_since(l.said) > super::GAME_KEEP_ALIVE {
                l.said = now;
                l.out.send(encode(&ToRelay::Ping).into());
            }
            if let Some(a) = &l.address {
                desk.seen.insert(a.clone(), now);
                here.push(a.clone());
            }
        }
        desk.seen
            .retain(|_, t| now.saturating_duration_since(*t) <= RELAY_LIMIT);
        let seen: Vec<String> = desk.seen.keys().cloned().collect();
        for (room, m) in self.matches() {
            if !m.opened
                && (now.saturating_duration_since(m.since) > OPEN_LIMIT || !here.contains(&m.relay))
            {
                self.call_off(
                    room,
                    "Il servizio delle partite (relay) non risponde: riprova",
                );
            } else if m.opened && !seen.contains(&m.relay) {
                self.close_room(room, "");
            }
        }
    }
}

/// The port of the relays.
struct Links(Arc<Mutex<State>>);
impl Links {
    fn desk<T>(&self, f: impl FnOnce(&mut Desk) -> T) -> Option<T> {
        self.0.lock().unwrap().desk.as_mut().map(f)
    }
}
impl Service for Links {
    type In = FromRelay;
    fn open(&mut self, conn: u64, out: Out) {
        let nonce = random(24);
        out.send(
            encode(&ToRelay::Question {
                nonce: nonce.clone(),
            })
            .into(),
        );
        self.desk(|d| {
            d.links.insert(
                conn,
                Link {
                    out,
                    nonce,
                    address: None,
                    capacity: 0,
                    games: 0,
                    said: Instant::now(),
                },
            )
        });
    }
    fn handle(&mut self, conn: u64, m: FromRelay) {
        let mut state = self.0.lock().unwrap();
        let Some(desk) = &mut state.desk else {
            return;
        };
        let Some(link) = desk.links.get_mut(&conn) else {
            return;
        };
        if let FromRelay::Hello {
            proof,
            nonce,
            address,
            capacity,
            sessions,
        } = m
        {
            if link.address.is_some() || !desk.keys.proves("relay", &link.nonce, &proof) {
                log("relay rifiutato: il segreto non è lo stesso");
                link.out.finish();
                return;
            }
            link.out.send(
                encode(&ToRelay::Known {
                    proof: desk.keys.prove("lobby", &nonce),
                })
                .into(),
            );
            log(&format!("relay {address}: {} partite", sessions.len()));
            link.address = Some(address.clone());
            link.capacity = capacity;
            link.games = sessions.len();
            // Its older link, if the lobby did not notice it broke.
            for (&other, l) in &desk.links {
                if other != conn && l.address.as_ref() == Some(&address) {
                    l.out.close();
                }
            }
            for (room, m) in state.matches() {
                if m.opened && m.relay == address && !sessions.contains(&m.session) {
                    state.close_room(room, "");
                }
            }
            return;
        }
        let Some(address) = link.address.clone() else {
            link.out.finish();
            return;
        };
        match m {
            FromRelay::Opened { session } => {
                let keys = desk.keys.clone();
                if let Some((room, m)) = state.with_match(&session)
                    && !m.opened
                {
                    m.opened = true;
                    state.hand_over(room, &address, |id| keys.issue(&session, id));
                }
            }
            FromRelay::Refused { session } => {
                link.games = link.games.saturating_sub(1);
                if let Some((room, _)) = state.with_match(&session) {
                    state.call_off(
                        room,
                        "Il servizio delle partite (relay) è pieno: riprova più tardi",
                    );
                }
            }
            FromRelay::Ended { session } => {
                link.games = link.games.saturating_sub(1);
                if let Some((room, _)) = state.with_match(&session) {
                    state.close_room(room, "");
                }
            }
            FromRelay::Result(outcome) => {
                let changes = match desk.board.add(&outcome) {
                    Ok(changes) => changes,
                    // Not noted: the relay tells it again.
                    Err(e) => return log(&format!("clasificatoria: {e}")),
                };
                let session = outcome.session;
                link.out.send(encode(&ToRelay::Noted { session }).into());
                state.tell_points(&changes);
            }
            FromRelay::Hello { .. } | FromRelay::Ping => {}
        }
    }
    fn gone(&mut self, conn: u64) {
        let link = self.desk(|d| d.links.remove(&conn)).flatten();
        if let Some(address) = link.and_then(|l| l.address) {
            log(&format!("relay {address}: collegamento perso"));
        }
    }
    fn tick(&mut self, _: Instant) {}
}

/// What both servers read from their environment.
pub struct Settings {
    pub keys: Keys,
    pub tls: Option<Arc<ServerConfig>>,
    /// Where the lobby keeps the ranking.
    pub data: Option<PathBuf>,
}
impl Settings {
    pub fn read() -> crate::Result<Self> {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.trim().is_empty());
        let secret = match (var("RETZAR_SECRET"), var("RETZAR_SECRET_FILE")) {
            (Some(s), _) => s,
            (None, Some(file)) => {
                std::fs::read_to_string(&file).map_err(|e| format!("{file}: {e}"))?
            }
            (None, None) => {
                return Err(crate::invalid(
                    "RETZAR_SECRET or RETZAR_SECRET_FILE is missing",
                ));
            }
        };
        let tls = match (
            var("RETZAR_TLS_CERT"),
            var("RETZAR_TLS_KEY"),
            var("RETZAR_TLS"),
        ) {
            (_, _, Some(off)) if off == "off" => None,
            (Some(cert), Some(key), _) => Some(super::wire::server_config(
                PathBuf::from(cert),
                PathBuf::from(key),
            )?),
            _ => {
                return Err(crate::invalid(
                    "RETZAR_TLS_CERT and RETZAR_TLS_KEY are missing (RETZAR_TLS=off only for tests on one's own computer)",
                ));
            }
        };
        Ok(Self {
            keys: Keys::new(&secret)?,
            tls,
            data: var("RETZAR_DATA").map(PathBuf::from),
        })
    }
}

pub struct Lobby {
    pub players: Handle,
    pub relays: Handle,
}
impl Lobby {
    pub fn stop(&self) {
        self.players.stop();
        self.relays.stop();
    }
}

/// The lobby: the players at `bind`, the relays at `link_bind`.
pub fn start(bind: &str, link_bind: &str, settings: Settings) -> crate::Result<Lobby> {
    let board = Board::open(settings.data.as_deref())?;
    match &settings.data {
        Some(folder) => log(&format!(
            "clasificatoria en {}: {} partidas",
            folder.display(),
            board.games()
        )),
        None => log("sin RETZAR_DATA: la clasificatoria se perderá al parar el programa"),
    }
    let state = Arc::new(Mutex::new(State::lobby(Desk::new(settings.keys, board))));
    let full = encode(&FromServer::Error {
        text: "Il server è pieno".into(),
    });
    let relays = spawn(
        link_bind,
        Arc::new(Mutex::new(Links(state.clone()))),
        None,
        Limits {
            links: 64,
            links_each_address: 16,
            silence: LINK_SILENCE,
            greeting: Some(Duration::from_secs(5)),
            messages: None,
            bytes: None,
        },
        "".into(),
    )?;
    let players = spawn(bind, state, settings.tls, limits(1024, 32e3), full.into())?;
    Ok(Lobby { players, relays })
}
