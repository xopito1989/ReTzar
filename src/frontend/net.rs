//! Network games in the window: the link with the room server, the
//! network screens' requests, and the turns of a game played over it.
//!
//! Every computer simulates the whole game. The orders of the players go
//! to the server, which hands them out in turns of [`net::TURN_MS`]; a
//! game carries out the orders of turn `n` when its real clock reaches
//! `n × TURN_MS` and never goes past a turn it has not received. The
//! simulation runs with the fog, the memory and the stream of pictures of
//! one kingdom, the same everywhere; the interface shows those of the
//! player's own kingdom, swapped in between the turns ([`Stash`]).
//!
//! A game that went another way than the others', or that the player opens
//! again after closing the program, gets the state of another player's: the
//! scene is rebuilt from it ([`rebuild`]) and hurries through the turns
//! played meanwhile.
//!
//! A spectator (TCP/IP only) opens the game as another player would and
//! carries out the same turns, but has no kingdom: the interface shows the
//! whole map and the resources of whom they choose, and nothing of theirs
//! goes to the server but that the game is open and how it goes
//! ([`Net::send`]).
use super::{
    Game, MenuState, Mode,
    menu_ui::LoadJob,
    mission::MissionUi,
    scene::{self, Loaded, PreparedScene, Scene},
};
use bevy::prelude::*;
use retzar::{
    gameplay,
    history::Keeper,
    menu::{KeptTicket, NetRequest, Screen, Selection},
    net::{
        self, FromServer, GameStart, Order, StatePart, ToServer,
        client::{Online, Service, Status, TcpDirect, Transport},
        discovery::Search,
        state::{GameState, PART, base64, unbase64},
    },
    simulation::{Fog, Memory, NativeRng, Simulation},
    watching::{Eyes, Look},
    world::MissionWorld,
};
use std::{
    collections::{BTreeMap, VecDeque},
    path::{Path, PathBuf},
    sync::Arc,
    thread::JoinHandle,
    time::{Duration, Instant},
};

const TURN_NS: u64 = net::TURN_MS * 1_000_000;
/// How often a player without a link is told that the game is trying.
const AWAY_NOTICE: Duration = Duration::from_secs(8);
/// How often the local network is searched for games while the list shows.
const SEARCH_EVERY: Duration = Duration::from_secs(8);
/// How long a spectator goes on with the turns it has once the game is over
/// for the others.
const LAST_TURNS: Duration = Duration::from_secs(10);
/// The wait for the others opens its window after this long: most are over
/// before.
const WAIT_SHOWN: Duration = Duration::from_millis(1200);

#[derive(Resource, Default)]
pub struct Net {
    link: Option<Arc<dyn Transport>>,
    /// The way [`Net::link`] goes: through the lobby, or straight.
    online: bool,
    /// It leads only to a game taken up again.
    returned: bool,
    /// While the link is down, when the player was last told so.
    away: Option<Instant>,
    server: Option<net::server::Handle>,
    pub game: Option<NetGame>,
    last_list: Option<Instant>,
    /// The search for games on the local network, and when it last began.
    search: Option<Search>,
    searched: Option<Instant>,
}

/// A network game being played.
pub struct NetGame {
    /// This computer only sees it.
    pub spectator: bool,
    /// The spectator gets no more turns, since when and why.
    over: Option<(String, Instant)>,
    /// This computer's kingdom; for a spectator, the one whose resources
    /// show.
    pub kingdom: u8,
    /// Each player's number on the server, kingdom and name.
    seats: Vec<(u32, u8, String)>,
    speed: u8,
    /// The scene is open and the server knows it.
    pub ready: bool,
    /// Every player opened it: the turns run.
    go: bool,
    /// Since when this computer waits for the others to open the map.
    waits: Option<Instant>,
    /// The players without a link that the game waits for, and until when.
    awaited: Vec<(String, Instant)>,
    /// Those who left the game.
    gone: Vec<u32>,
    turns: VecDeque<(u64, Vec<(u32, serde_json::Value)>)>,
    received: u64,
    applied: u64,
    /// Real time given to the simulation since the first turn.
    real_ns: u64,
    stash: Option<Stash>,
    /// What each player sees, for a spectator to look with.
    eyes: Option<Eyes>,
    /// Lines for the message list of the game.
    pub lines: Vec<String>,
    /// The link with the server is lost.
    pub cut: bool,
    /// The turn at which the player last answered a script's window.
    replied: Option<u64>,
    /// A player stopped the game: the turns go on, the simulation does not.
    pub paused: bool,
    /// The player left it and looks at the map as it was then.
    pub left: bool,
    title: String,
    /// No turn from this one on before another game's state.
    hold: Option<u64>,
    /// The parts of that state, as they arrive.
    parts: Vec<Vec<u8>>,
    rebuilding: Option<JoinHandle<retzar::Result<(PreparedScene, u64, bool)>>>,
    /// The state of this game is wanted before these turns.
    wanted: Vec<u64>,
    /// The program was closed in the middle of this game: what the kingdom
    /// had explored by then.
    sight: Option<Sight>,
    kept: Option<Instant>,
    /// What the relay was last told for the ranking: how it stood, and when.
    told: Option<(Vec<(u8, Option<bool>)>, Instant)>,
    /// The game in the history of this computer, unless it is others'.
    history: Option<Keeper>,
}
/// What a kingdom has explored and remembers.
type Sight = (Fog, BTreeMap<usize, Memory>);
const SIGHT_FILE: &str = "partida-en-curso.vista";
/// How often the way back and the sight are written.
const KEEP_EVERY: Duration = Duration::from_secs(20);
fn read_sight(root: &Path) -> Option<Sight> {
    let bytes = std::fs::read(root.join(SIGHT_FILE)).ok()?;
    serde_json::from_reader(flate2::read::ZlibDecoder::new(&bytes[..])).ok()
}
fn write_sight(root: &Path, sight: &Sight) -> retzar::Result<()> {
    let mut out = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    serde_json::to_writer(std::io::BufWriter::new(&mut out), sight)?;
    retzar::write_atomic(&root.join(SIGHT_FILE), &out.finish()?)
}

/// What the simulation and the interface each keep of their own while the
/// other runs: the fog and memory of a kingdom, and a stream of pictures.
pub(super) struct Stash {
    fog: Fog,
    memory: BTreeMap<usize, Memory>,
    aux: NativeRng,
}
/// The interface gets a fog, a memory and a stream of its own, of kingdom
/// `viewer`; the simulation's go aside.
pub(super) fn part(sim: &mut Simulation, m: &mut MissionWorld, viewer: Option<u8>) -> Stash {
    let stash = Stash {
        fog: sim.fog.clone(),
        memory: sim.memory.clone(),
        aux: sim.gameplay.aux_rng,
    };
    sim.gameplay.aux_rng = NativeRng(0x5eed ^ viewer.unwrap_or(0) as u32);
    m.viewer = viewer;
    // The interface's kingdom starts with its own fog and memory.
    sim.fog = Fog::new(sim.fog.side);
    if m.game_rules.explored {
        sim.fog.explore_all();
    }
    sim.memory.clear();
    sim.refresh_visibility(m, None);
    sim.fog.changed.clear();
    stash
}
pub(super) fn swap(sim: &mut Simulation, stash: &mut Stash) {
    std::mem::swap(&mut sim.fog, &mut stash.fog);
    std::mem::swap(&mut sim.memory, &mut stash.memory);
    std::mem::swap(&mut sim.gameplay.aux_rng, &mut stash.aux);
}

fn version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

impl Net {
    pub fn spectating(&self) -> bool {
        self.game.as_ref().is_some_and(|g| g.spectator)
    }
    fn send(&self, m: &ToServer) {
        // Whatever the interface may ask, a spectator says no more than this.
        // (The server would not listen either.)
        if self.spectating()
            && !matches!(
                m,
                ToServer::Loaded | ToServer::Check { .. } | ToServer::Quit | ToServer::Leave
            )
        {
            return;
        }
        if let Some(l) = &self.link {
            l.send(m);
        }
    }
    /// Send an order of the local player for the next turn.
    pub fn order(&self, order: &Order) {
        if let Ok(data) = serde_json::to_value(order) {
            self.send(&ToServer::Order { data });
        }
    }
    /// Where the replay of the game being played goes, for the history.
    pub fn replay_file(&self) -> Option<PathBuf> {
        self.game.as_ref()?.history.as_ref().map(|h| h.replay())
    }
    pub fn chat(&self, text: &str, to: Option<net::ChatTo>) {
        self.send(&ToServer::Chat {
            text: text.into(),
            to,
            place: None,
        });
    }
    /// An alert for a cell of the map, to the allies.
    fn alert(&self, place: [u16; 2], to: Option<net::ChatTo>) {
        self.send(&ToServer::Chat {
            text: "!".into(),
            to,
            place: Some(place),
        });
    }
}

/// The link, opened when the screens first need it. How it goes shows in
/// [`watch_link`]: nothing waits for it here.
fn connect(net: &mut Net, menu: &mut retzar::menu::Menu) -> bool {
    if net.link.is_some() && net.online == menu.net.online && !net.returned {
        return true;
    }
    net.link = None;
    let name: String = menu.draft.player_name.trim().to_owned();
    if menu.net.online {
        let open = Service::load(&menu.root).and_then(|service| {
            let key = net::ranking::own_key();
            Online::open(&service, &menu.root, &name, &version(), key)
        });
        menu.net.status = retzar::lang::t("Connessione al servizio online…").into();
        return took(net, menu, open);
    }
    let address = match menu.net.server.trim() {
        "" if net.server.is_some() => "127.0.0.1".to_owned(),
        "" => {
            menu.net.status = retzar::lang::t("Scrivi l'indirizzo del server").into();
            return false;
        }
        a => a.to_owned(),
    };
    menu.net.status = retzar::lang::fill("Connessione a {}…", &[&net::with_port(&address)]);
    menu.net.save(&menu.root);
    took(net, menu, TcpDirect::open(&address, &name, &version()))
}
fn took<T: Transport + 'static>(
    net: &mut Net,
    menu: &mut retzar::menu::Menu,
    link: retzar::Result<T>,
) -> bool {
    (net.online, net.returned, net.away) = (menu.net.online, false, None);
    match link {
        Ok(link) => {
            net.link = Some(Arc::new(link));
            true
        }
        Err(e) => {
            menu.net.status = retzar::lang::tr(&e.to_string()).into_owned();
            false
        }
    }
}

/// Back to the game that was being played when the program closed.
fn return_to_game(net: &mut Net, menu: &mut retzar::menu::Menu) {
    let Some(kept) = menu.net.kept_ticket.clone() else {
        return;
    };
    net.link = None;
    menu.net.online = kept.ticket.online;
    menu.net.status = retzar::lang::fill("Ritorno a «{}»…", &[&kept.title]);
    if kept.ticket.online {
        let open = Service::load(&menu.root)
            .and_then(|service| Online::resume(&kept.ticket, &service, &menu.root));
        took(net, menu, open);
    } else {
        took(net, menu, TcpDirect::resume(&kept.ticket));
    }
    net.returned = net.link.is_some();
}

/// The game is over for this player: there is nothing to come back to.
fn forget_ticket(menu: &mut retzar::menu::Menu) {
    KeptTicket::forget(&menu.root);
    let _ = std::fs::remove_file(menu.root.join(SIGHT_FILE));
    menu.net.kept_ticket = None;
}

fn disconnect(net: &mut Net, menu: &mut retzar::menu::Menu) {
    net.link = None;
    menu.net.connected = false;
    menu.net.watching = None;
    menu.net.room = None;
    menu.net.rooms.clear();
    menu.net.picked = None;
    menu.net.draft = None;
}

/// The menu's requests, the server's messages, and the end of a game.
pub fn update(world: &mut World) {
    world.resource_scope(|world, mut net: Mut<Net>| {
        requests(world, &mut net);
        messages(world, &mut net);
        watch_link(world, &mut net);
        end_watch(world, &mut net);
        leave_if_gone(world, &mut net);
        show_wait(world, &mut net);
        search(world, &mut net);
        // On the search screen the list stays fresh.
        let menu = world.resource::<MenuState>();
        if matches!(menu.screen, Screen::Multiplayer | Screen::Online)
            && menu.net.connected
            && net
                .last_list
                .is_none_or(|t| t.elapsed() > Duration::from_secs(4))
        {
            net.send(&ToServer::List);
            net.last_list = Some(Instant::now());
        }
    });
    rebuild(world);
    keep_way_back(world);
    // The game goes on under the game's menu.
    if *world.resource::<State<Mode>>().get() == Mode::Menu
        && world
            .resource::<Net>()
            .game
            .as_ref()
            .is_some_and(|g| g.ready)
    {
        let dt = world.resource::<Time>().delta();
        step(world, dt);
        if let Some(sim) = world
            .resource_mut::<Loaded>()
            .scene
            .as_mut()
            .and_then(|s| s.mission.simulation.as_mut())
        {
            sim.sounds.clear();
            sim.flashes.clear();
            sim.bolts.clear();
        }
        // Who is out sees the statistics go on with the others' game.
        if matches!(
            world.resource::<MenuState>().screen,
            Screen::Pause | Screen::End | Screen::Stats
        ) {
            super::gameplay::update_statistics(world);
        }
    }
}

fn requests(world: &mut World, net: &mut Net) {
    let requests = std::mem::take(&mut world.resource_mut::<MenuState>().net.requests);
    for r in requests {
        let mut state = world.resource_mut::<MenuState>();
        let menu = &mut state.0;
        menu.dirty = true;
        match r {
            NetRequest::Refresh => {
                // Without an address, those of the local network.
                net.searched = None;
                let nowhere = !menu.net.online
                    && menu.net.server.trim().is_empty()
                    && net.server.is_none();
                if !nowhere && connect(net, menu) {
                    net.send(&ToServer::List);
                }
            }
            NetRequest::At(address) => {
                if net.link.is_none() || net::with_port(&menu.net.server) != address {
                    disconnect(net, menu);
                    menu.net.server = address;
                }
            }
            NetRequest::Watch(room) => {
                if connect(net, menu) {
                    net.send(&ToServer::Watch {
                        room,
                        password: menu.net.password.clone(),
                    });
                }
            }
            NetRequest::Create => {
                if connect(net, menu) {
                    let name = menu.draft.player_name.trim().to_owned();
                    let online = menu.net.online;
                    let name = match menu.net.game_name.trim() {
                        chosen if online && !chosen.is_empty() => chosen.to_owned(),
                        _ => retzar::lang::fill("Partita di {}", &[&name]),
                    };
                    net.send(&ToServer::Create {
                        name,
                        password: if online {
                            String::new()
                        } else {
                            menu.net.password.clone()
                        },
                        game: Box::new(menu.room_game()),
                        private: online && menu.net.private,
                        max: if online { menu.online_players() } else { 0 },
                    });
                    menu.net.chat.clear();
                }
            }
            NetRequest::Join(room) => {
                if connect(net, menu) {
                    net.send(&ToServer::Join {
                        room,
                        password: if menu.net.online {
                            String::new()
                        } else {
                            menu.net.password.clone()
                        },
                    });
                    menu.net.chat.clear();
                }
            }
            NetRequest::JoinCode(code) => {
                if connect(net, menu) {
                    net.send(&ToServer::JoinCode { code });
                    menu.net.chat.clear();
                }
            }
            NetRequest::Return => return_to_game(net, menu),
            NetRequest::Leave => {
                net.send(&ToServer::Leave);
                menu.net.room = None;
                menu.net.draft = None;
                if menu.net.watching.take().is_some() {
                    menu.net.status.clear();
                }
            }
            NetRequest::Disconnect => disconnect(net, menu),
            NetRequest::Chat(text) => net.chat(&text, None),
            NetRequest::Game(game) => net.send(&ToServer::Game {
                game: Box::new(game),
            }),
            NetRequest::Seat(seat, change) => net.send(&ToServer::Seat { seat, change }),
            NetRequest::LocalServer => {
                if let Some(h) = net.server.take() {
                    h.stop();
                    menu.net.local_server = None;
                    menu.net.status = retzar::lang::t("Server di questo PC fermato").into();
                } else {
                    let bind = format!("0.0.0.0:{}", net::DEFAULT_PORT);
                    match net::server::spawn(&bind) {
                        Ok(h) => {
                            menu.net.local_server = Some(h.address.port().to_string());
                            net.server = Some(h);
                            if menu.net.server.trim().is_empty() {
                                menu.net.server = "127.0.0.1".into();
                            }
                            menu.net.status = retzar::lang::t(
                                "Server avviato: gli altri scrivono l'IP di questo PC (anche di Hamachi o Radmin VPN)",
                            )
                            .into();
                        }
                        Err(e) => {
                            menu.net.status = retzar::lang::fill(
                                "Impossibile avviare il server: {}",
                                &[&e.to_string()],
                            )
                        }
                    }
                }
            }
            NetRequest::Start => start(net, menu),
            NetRequest::Ranking(ladder) => {
                if connect(net, menu) {
                    net.send(&ToServer::Ranking { ladder });
                }
            }
            NetRequest::Profile(player) => {
                if connect(net, menu) {
                    net.send(&ToServer::Profile { player });
                }
            }
        }
    }
}

/// The host starts the game of the room.
fn start(net: &mut Net, menu: &mut retzar::menu::Menu) {
    let start = match menu.room_start() {
        Ok(start) => start,
        Err(e) => {
            menu.net.status = e.to_string();
            return;
        }
    };
    let game = GameStart {
        selection: start.selection,
        setup: Some(start.setup),
        kingdoms: start.kingdoms.iter().map(|&(_, k)| k).collect(),
        speed: menu.settings.speed,
        title: start.title,
        mission: start.mission,
    };
    // The order of the players the server will give is its own: send the
    // kingdoms by player number.
    if let Ok(mut value) = serde_json::to_value(&game) {
        value["by_id"] = serde_json::json!(start.kingdoms);
        net.send(&ToServer::Start { game: value });
    }
}

/// A line of the chat (`from` who wrote it) or of the news, in the game and
/// in the room.
fn post(world: &mut World, net: &mut Net, from: Option<String>, mut text: String) {
    if from.is_some() {
        text = super::taunt(world.get_resource::<super::SoundPlayer>(), &text).unwrap_or(text);
    }
    if let Some(g) = net.game.as_mut() {
        g.lines.push(match &from {
            Some(name) => format!("{name}: {text}"),
            None => text.clone(),
        });
    }
    let mut menu = world.resource_mut::<MenuState>();
    menu.net.say(from, text);
    menu.dirty = true;
}

fn messages(world: &mut World, net: &mut Net) {
    let Some(link) = net.link.clone() else {
        return;
    };
    for m in link.poll() {
        world.resource_mut::<MenuState>().dirty = true;
        match m {
            FromServer::Welcome { id, .. } => {
                let mut menu = world.resource_mut::<MenuState>();
                menu.net.me = id;
                menu.net.connected = true;
                menu.net.status = if net.online {
                    String::new()
                } else {
                    retzar::lang::t("Connesso al server").into()
                };
                net.send(&ToServer::List);
                net.last_list = Some(Instant::now());
            }
            FromServer::Rooms { rooms } => {
                let mut menu = world.resource_mut::<MenuState>();
                menu.net.relist(|n| n.rooms = rooms);
            }
            FromServer::Watching {
                name,
                host,
                playing,
                ..
            } => {
                let mut menu = world.resource_mut::<MenuState>();
                menu.net.room = None;
                menu.net.status = if playing {
                    retzar::lang::fill("Entri come spettatore in «{}»…", &[&name])
                } else {
                    retzar::lang::fill(
                        "Spettatore di «{}»: si aspetta che {} cominci la partita",
                        &[&name, &host],
                    )
                };
                menu.net.watching = Some(name);
            }
            FromServer::WatchEnd { reason } => watch_over(world, net, &reason),
            FromServer::Room { room } => {
                let mut menu = world.resource_mut::<MenuState>();
                if let Some(old_members) = menu.net.room.as_ref().map(|r| r.members.clone()) {
                    let joined: Vec<String> = room
                        .members
                        .iter()
                        .filter(|m| !old_members.contains(m))
                        .map(|m| m.name.clone())
                        .collect();
                    for name in joined {
                        menu.net.say(
                            None,
                            retzar::lang::fill("{} è entrato nella stanza", &[&name]),
                        );
                    }
                    let left: Vec<String> = old_members
                        .iter()
                        .filter(|m| !room.members.contains(m))
                        .map(|m| m.name.clone())
                        .collect();
                    for name in left {
                        menu.net.say(
                            None,
                            retzar::lang::fill("{} è uscito dalla stanza", &[&name]),
                        );
                    }
                    // What stopped the game may be over.
                    menu.net.status.clear();
                }
                menu.net.watching = None;
                menu.net.room = Some(room);
                if matches!(
                    menu.screen,
                    Screen::Multiplayer | Screen::Online | Screen::OnlineCreate
                ) {
                    menu.net.status.clear();
                    menu.open(Screen::Lobby);
                }
            }
            FromServer::Left { reason } => {
                let mut menu = world.resource_mut::<MenuState>();
                menu.net.room = None;
                menu.net.draft = None;
                if !reason.is_empty() {
                    menu.net.status = retzar::lang::tr(&reason).into_owned();
                }
                out_of_room(&mut menu);
            }
            FromServer::Start { game, seats } => begin(world, net, game, seats),
            FromServer::Go => {
                if let Some(g) = net.game.as_mut() {
                    g.go = true;
                }
            }
            FromServer::Turn { n, orders } => {
                if let Some(g) = net.game.as_mut()
                    && n == g.received
                {
                    g.turns.push_back((n, orders));
                    g.received += 1;
                }
            }
            FromServer::Chat {
                from,
                place: Some(cell),
                ..
            } => {
                if net.game.is_some() {
                    super::alert::show(world, cell);
                    let line = retzar::lang::fill("{} segnala un punto della mappa", &[&from]);
                    post(world, net, None, line);
                }
            }
            FromServer::Chat {
                from, text, side, ..
            } => {
                // Who reads it sees whom it was written to.
                let from = match side.map(side_words) {
                    Some([to, _]) => format!("{from} ({})", retzar::lang::t(to)),
                    None => from,
                };
                post(world, net, Some(from), text);
            }
            FromServer::Gone { id, name } => {
                if let Some(g) = net.game.as_mut() {
                    g.awaited.retain(|(n, _)| *n != name);
                    g.gone.push(id);
                }
                let line = retzar::lang::fill("{} ha lasciato la partita", &[&name]);
                post(world, net, None, line);
            }
            FromServer::Desync { turn } => {
                let text = world
                    .resource::<Game>()
                    .skin
                    .locale
                    .label("err", "netasyncbad");
                warn!("Partita in rete non più sincronizzata al turno {turn}");
                post(world, net, None, text);
            }
            FromServer::Error { text } => {
                let text = retzar::lang::tr(&text).into_owned();
                if net.game.is_some() {
                    post(world, net, None, text);
                } else {
                    world.resource_mut::<MenuState>().net.status = text;
                }
            }
            FromServer::Away { name, wait } => {
                if let Some(g) = net.game.as_mut() {
                    g.awaited.retain(|(n, _)| *n != name);
                    if wait > 0 {
                        let until = Instant::now() + Duration::from_secs(wait);
                        g.awaited.push((name.clone(), until));
                    }
                }
                let line = if wait > 0 {
                    retzar::lang::fill(
                        "{} ha perso la connessione: lo si aspetta per {} secondi",
                        &[&name, &wait],
                    )
                } else {
                    retzar::lang::fill(
                        "La partita prosegue senza {}, che può ancora tornare",
                        &[&name],
                    )
                };
                post(world, net, None, line);
            }
            FromServer::Back { name } => {
                if let Some(g) = net.game.as_mut() {
                    g.awaited.retain(|(n, _)| *n != name);
                }
                let line = retzar::lang::fill("{} è tornato nella partita", &[&name]);
                post(world, net, None, line);
            }
            FromServer::Resumed { open } => {
                if open {
                    let line = retzar::lang::t("Connessione ristabilita").into();
                    post(world, net, None, line);
                }
                // The word may have been lost with the link.
                if net.game.as_ref().is_some_and(|g| g.ready) {
                    net.send(&ToServer::Loaded);
                }
            }
            FromServer::StateWanted { turn } => {
                if let Some(g) = net.game.as_mut() {
                    g.wanted.push(turn);
                }
            }
            FromServer::Resync { turn } => {
                if let Some(g) = net.game.as_mut() {
                    warn!("Partita in rete ripresa dallo stato di un altro al turno {turn}");
                    g.received = turn;
                    g.hold = Some(turn);
                    g.parts.clear();
                    let line = if g.applied > 0 && !g.spectator {
                        "La tua partita non era più uguale alle altre: la si corregge"
                    } else {
                        "Si riceve la partita degli altri giocatori…"
                    };
                    g.lines.push(retzar::lang::t(line).into());
                }
            }
            FromServer::Keep => {
                if let Some(g) = net.game.as_mut() {
                    g.hold = None;
                    g.parts.clear();
                }
            }
            FromServer::State(part) => receive(world, net, part),
            FromServer::Lost { reason } => cut(world, net, &reason),
            FromServer::Ranking(ranking) => {
                let mut menu = world.resource_mut::<MenuState>();
                let i = ranking.ladder.index();
                menu.net.ranking.ladders[i] = Some(ranking);
                menu.net.status.clear();
            }
            FromServer::Profile(profile) => {
                let mut menu = world.resource_mut::<MenuState>();
                if menu.net.ranking.player == profile.player {
                    menu.net.ranking.profile = Some(*profile);
                    menu.net.status.clear();
                }
            }
            FromServer::Counted(change) => {
                let line = retzar::lang::fill(
                    "Classifica {}: {} punti ({})",
                    &[
                        &retzar::lang::t(change.ladder.name()),
                        &change.points,
                        &format!("{:+}", change.change),
                    ],
                );
                let mut menu = world.resource_mut::<MenuState>();
                menu.net.counted = Some(change);
                if net.game.is_none() {
                    menu.net.status = line.clone();
                }
                post(world, net, None, line);
            }
            FromServer::NotCounted { reason } => {
                let line = retzar::lang::fill(
                    "La partita non conta per la classifica: {}",
                    &[&retzar::lang::tr(&reason)],
                );
                post(world, net, None, line);
            }
            // For the transport alone.
            FromServer::Relay { .. } | FromServer::Relays { .. } => {}
            FromServer::Pong => {}
        }
    }
}

/// Whom the game waits for, for the window that says so (`D_WAIT4PLAYERS`):
/// the others to open the map, one who lost the link, or this computer's
/// own link.
fn awaited(net: &mut Net, locale: &retzar::assets::Ini) -> Option<retzar::hud::Awaited> {
    let returning = (net.link.as_ref()).is_some_and(|l| matches!(l.status(), Status::Returning(_)));
    let g = net.game.as_mut()?;
    if !g.ready || g.left || g.cut || g.over.is_some() {
        return None;
    }
    let now = Instant::now();
    g.awaited.retain(|(_, until)| *until > now);
    if returning {
        let title = "Connessione persa: si cerca di tornare alla partita…";
        return Some(retzar::hud::Awaited {
            title: retzar::lang::t(title).into(),
            rows: Vec::new(),
        });
    }
    if !g.go {
        let since = *g.waits.get_or_insert(now);
        return (since.elapsed() >= WAIT_SHOWN).then(|| retzar::hud::Awaited {
            title: locale.label("viewmsg", "wait_players"),
            rows: (g.seats.iter().filter(|s| !g.gone.contains(&s.0)))
                .map(|(_, k, name)| (*k, name.clone(), String::new()))
                .collect(),
        });
    }
    let title = match &g.awaited[..] {
        [] => return None,
        [(name, _)] => (locale.label("viewmsg", "wait_response")).replace("%s", name),
        _ => locale.label("viewmsg", "wait_players"),
    };
    let row = |(name, until): &(String, Instant)| {
        let kingdom = g.seats.iter().find(|s| s.2 == *name).map_or(0, |s| s.1);
        let left = until.saturating_duration_since(now).as_secs() + 1;
        (kingdom, name.clone(), format!("{left} s"))
    };
    Some(retzar::hud::Awaited {
        title,
        rows: g.awaited.iter().map(row).collect(),
    })
}
fn show_wait(world: &mut World, net: &mut Net) {
    let wait = match world.get_resource::<Game>() {
        Some(game) if net.game.is_some() => awaited(net, &game.skin.locale),
        _ => None,
    };
    if let Some(mut ui) = world.get_resource_mut::<MissionUi>()
        && ui.hud.awaited != wait
    {
        ui.hud.awaited = wait;
        world.resource_mut::<MenuState>().dirty = true;
    }
}

fn out_of_room(menu: &mut retzar::menu::Menu) {
    if matches!(menu.screen, Screen::Lobby | Screen::RoomSetup) {
        let to = menu.search_screen();
        menu.open(to);
    }
}

/// The game, or the way to one, is lost for this player.
fn cut(world: &mut World, net: &mut Net, reason: &str) {
    let text = retzar::lang::tr(reason).into_owned();
    let mut menu = world.resource_mut::<MenuState>();
    menu.net.room = None;
    menu.net.draft = None;
    menu.net.status = text.clone();
    menu.dirty = true;
    forget_ticket(&mut menu);
    out_of_room(&mut menu);
    if let Some(g) = net.game.as_mut() {
        g.cut = true;
        g.lines
            .push(retzar::lang::fill("Connessione persa: {}", &[&text]));
    }
}

/// How the link goes: what the player has to know of it.
fn watch_link(world: &mut World, net: &mut Net) {
    let Some(link) = &net.link else {
        return;
    };
    match link.status() {
        Status::Up => net.away = None,
        Status::Connecting => {}
        Status::Returning(_) => {
            // Said again now and then: the lines fade, and the game stands still.
            if net.away.is_none_or(|said| said.elapsed() > AWAY_NOTICE) {
                net.away = Some(Instant::now());
                let line = retzar::lang::t("Connessione persa: si cerca di tornare alla partita…");
                post(world, net, None, line.into());
            }
        }
        Status::Closed { reason, reached } => {
            let ended = net.returned && net.game.is_none() && reached;
            let playing = net.game.is_some();
            let mut menu = world.resource_mut::<MenuState>();
            menu.dirty = true;
            let returned = net.returned;
            disconnect(net, &mut menu);
            if ended {
                // The game taken up again is over; so is its link.
                return;
            }
            if net.spectating() {
                let words = retzar::lang::tr(&reason).into_owned();
                let line = retzar::lang::fill("Connessione persa: {}", &[&words]);
                return watch_over(world, net, &line);
            }
            if playing {
                return cut(world, net, &reason);
            }
            let words = retzar::lang::tr(&reason).into_owned();
            menu.net.status = if reached {
                retzar::lang::fill("Connessione persa: {}", &[&words])
            } else if returned {
                if reason == "La partita è finita" {
                    forget_ticket(&mut menu);
                }
                retzar::lang::fill("Non si può tornare alla partita: {}", &[&words])
            } else if net.online {
                retzar::lang::fill("Il servizio online non è raggiungibile: {}", &[&words])
            } else {
                retzar::lang::fill(
                    "Impossibile collegarsi a {}: {}",
                    &[&net::with_port(&menu.net.server), &words],
                )
            };
            out_of_room(&mut menu);
        }
    }
}

/// A part of another game's state; with the last one the scene is rebuilt,
/// on a thread of its own as far as it can.
fn receive(world: &mut World, net: &mut Net, part: StatePart) {
    let Some(g) = net.game.as_mut().filter(|g| g.hold == Some(part.turn)) else {
        return;
    };
    let Some(bytes) = unbase64(&part.data) else {
        return;
    };
    if part.part == 0 {
        g.parts.clear();
    }
    if part.part as usize != g.parts.len() {
        return;
    }
    g.parts.push(bytes);
    if g.parts.len() < part.parts as usize {
        return;
    }
    let packed = g.parts.concat();
    g.parts.clear();
    let assets = world.resource::<Game>().assets.clone();
    g.rebuilding = std::thread::Builder::new()
        .name("Stato della partita".into())
        .spawn(move || {
            let state = GameState::decode(&packed)?;
            let (turn, paused) = (state.turn, state.paused);
            Ok((scene::prepare_state(&assets, state)?, turn, paused))
        })
        .ok();
}

/// Put the state received in the place of this computer's game. What the
/// player sees stays as it was: the view, the selection, what the kingdom
/// explored.
fn rebuild(world: &mut World) {
    if world.contains_resource::<LoadJob>() {
        return;
    }
    let mut net = world.resource_mut::<Net>();
    let Some(g) = net
        .game
        .as_mut()
        .filter(|g| g.ready && !g.left && g.rebuilding.as_ref().is_some_and(|h| h.is_finished()))
    else {
        return;
    };
    let result = g.rebuilding.take().map(JoinHandle::join);
    let (mut prepared, turn, paused) = match result {
        Some(Ok(Ok(p))) => p,
        e => {
            let reason = match e {
                Some(Ok(Err(e))) => e.to_string(),
                _ => "Il caricamento si è interrotto".into(),
            };
            error!("Stato della partita: {reason}");
            world.resource_scope(|world, mut net: Mut<Net>| {
                net.send(&ToServer::Quit);
                if net.spectating() {
                    watch_over(world, &mut net, &reason);
                } else {
                    cut(world, &mut net, &reason);
                }
            });
            return;
        }
    };
    // Another state is on its way already: this one is too old.
    if g.hold.is_some_and(|h| h != turn) {
        return;
    }
    let (kingdom, speed, sight) = (g.kingdom, g.speed, g.sight.take());
    // What they had seen until now goes on.
    let mut eyes = g.eyes.take();
    let Some(old) = world.resource_mut::<Loaded>().scene.as_mut().map(|s| {
        let sim = s.mission.simulation.as_ref();
        (
            sim.map(|sim| (sim.fog.clone(), sim.memory.clone())),
            s.title.clone(),
            s.description.clone(),
            s.source_entries.clone(),
            s.portraits.clone(),
            s.selection.clone(),
            s.scenario_id.clone(),
            s.revealed,
            s.visual_time,
        )
    }) else {
        return;
    };
    let (seen, title, description, entries, portraits, selection, scenario, revealed, time) = old;
    prepared.title = title;
    prepared.description = description;
    prepared.source_entries = entries;
    prepared.portraits = portraits;
    prepared.selection = selection;
    prepared.scenario_id = scenario;
    prepared.mission.network = true;
    let n = prepared.mission.objects.len();
    if let Some(r) = &mut prepared.restored {
        r.visual_time = time;
        if let Some(rec) = &mut r.recording {
            rec.meta.viewer = Some(kingdom);
        }
    }
    let mut aux = NativeRng(0);
    if let Some(sim) = &mut prepared.mission.simulation {
        sim.speed = speed;
        // The first pictures of the scene draw from it, which only the game
        // may do.
        aux = sim.gameplay.aux_rng;
    }
    let ui = std::mem::take(&mut *world.resource_mut::<MissionUi>());
    let view = *world.resource::<super::view::MapView>();
    let mode = world.resource::<State<Mode>>().get().clone();
    let (over, looking_on, setup) = {
        let menu = world.resource::<MenuState>();
        (menu.over, menu.looking_on, menu.setup.clone())
    };
    super::menu_ui::install_prepared(world, prepared, None);
    world.insert_resource(view);
    {
        let mut ui = ui;
        ui.hud.selected.retain(|&i| i < n);
        ui.paged.retain(|&i| i < n);
        for g in &mut ui.groups {
            g.retain(|&i| i < n);
        }
        world.insert_resource(ui);
        let mut menu = world.resource_mut::<MenuState>();
        (menu.over, menu.looking_on, menu.setup) = (over, looking_on, setup);
        menu.dirty = true;
    }
    if mode == Mode::Menu {
        world.resource_mut::<NextState<Mode>>().set(Mode::Menu);
    }
    let mut stash = None;
    let look = look(world, kingdom);
    if let Some(scene) = world.resource_mut::<Loaded>().scene.as_mut()
        && let Some(mut sim) = scene.mission.simulation.take()
    {
        let m = &mut scene.mission;
        sim.gameplay.aux_rng = aux;
        if let Some(eyes) = &mut eyes {
            eyes.join(&mut sim, m);
        }
        stash = Some(part(&mut sim, m, Some(kingdom)));
        if let Some((fog, memory)) = sight.or(seen)
            && fog.side == sim.fog.side
        {
            (sim.fog, sim.memory) = (fog, memory);
        }
        if let Some(eyes) = &eyes {
            eyes.show(&mut sim, m, kingdom, look);
        } else if revealed {
            super::gameplay::reveal(&mut sim, m);
        } else {
            sim.refresh_visibility(m, None);
        }
        scene.revealed = revealed;
        scene.mission.simulation = Some(sim);
    }
    let mut net = world.resource_mut::<Net>();
    if let Some(g) = net.game.as_mut() {
        g.stash = stash;
        g.eyes = eyes;
        g.applied = turn;
        g.real_ns = turn * TURN_NS;
        g.turns.retain(|t| t.0 >= turn);
        g.hold = None;
        g.go = true;
        g.paused = paused;
        let line = if g.spectator {
            "Stai guardando la partita come spettatore"
        } else {
            "La partita è di nuovo uguale per tutti"
        };
        g.lines.push(retzar::lang::t(line).into());
    }
}

/// Every now and then the way back to the game is written, for the case that
/// the program closes.
fn keep_way_back(world: &mut World) {
    let mut net = world.resource_mut::<Net>();
    let ticket = net.link.as_ref().and_then(|l| l.ticket());
    let Some(g) = net.game.as_mut().filter(|g| {
        g.ready && g.go && !g.left && !g.cut && g.kept.is_none_or(|t| t.elapsed() > KEEP_EVERY)
    }) else {
        return;
    };
    let Some(ticket) = ticket else {
        return;
    };
    g.kept = Some(Instant::now());
    let title = g.title.clone();
    let sight = (g.hold.is_none())
        .then(|| {
            let scene = world.resource::<Loaded>().scene.as_ref()?;
            let sim = scene.mission.simulation.as_ref()?;
            Some((sim.fog.clone(), sim.memory.clone()))
        })
        .flatten();
    let mut menu = world.resource_mut::<MenuState>();
    let kept = KeptTicket::new(ticket, title);
    kept.save(&menu.root);
    menu.net.kept_ticket = Some(kept);
    if let Some(sight) = sight {
        let root = menu.root.clone();
        let _ = std::thread::Builder::new()
            .name("Vista".into())
            .spawn(move || {
                if let Err(e) = write_sight(&root, &sight) {
                    warn!("{SIGHT_FILE}: {e}");
                }
            });
    }
}

/// Send the state of this game before its next turn, in parts.
fn send_state(link: Arc<dyn Transport>, state: GameState) {
    let _ = std::thread::Builder::new()
        .name("Stato della partita".into())
        .spawn(move || {
            let packed = match state.encode() {
                Ok(p) => p,
                Err(e) => return error!("Stato della partita: {e}"),
            };
            let parts = packed.len().div_ceil(PART) as u32;
            for (part, bytes) in packed.chunks(PART).enumerate() {
                link.send(&ToServer::State(StatePart {
                    turn: state.turn,
                    part: part as u32,
                    parts,
                    data: base64(bytes),
                }));
            }
        });
}

/// The server starts the room's game: open it.
fn begin(world: &mut World, net: &mut Net, game: serde_json::Value, seats: Vec<net::Member>) {
    let me = world.resource::<MenuState>().net.me;
    let by_id: Vec<(u32, u8)> = game
        .get("by_id")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let Ok(mut start) = serde_json::from_value::<GameStart>(game) else {
        world.resource_mut::<MenuState>().net.status =
            retzar::lang::t("Partita non valida: avete la stessa versione del gioco?").into();
        net.send(&ToServer::Quit);
        return;
    };
    // The mission by its id: this computer may number it otherwise.
    if let Some(id) = &start.mission {
        let menu = world.resource::<MenuState>();
        match menu.catalog.missions.iter().position(|m| &m.id == id) {
            Some(mission) => {
                start.selection = Selection::Scenario {
                    campaign: None,
                    mission,
                }
            }
            None => {
                let text = retzar::lang::fill(
                    "Ti manca la mappa «{}»: mettila nella cartella Maps accanto a ReTzar",
                    &[&start.title],
                );
                world.resource_mut::<MenuState>().net.status = text;
                net.send(&ToServer::Quit);
                return;
            }
        }
    }
    let seats: Vec<(u32, u8, String)> = seats
        .into_iter()
        .filter_map(|s| {
            let k = by_id.iter().find(|(id, _)| *id == s.id)?.1;
            Some((s.id, k, s.name))
        })
        .collect();
    let own = seats.iter().find(|s| s.0 == me);
    let spectator = own.is_none() && world.resource::<MenuState>().net.watching.is_some();
    // A spectator begins with the host's resources.
    let Some(&(_, kingdom, _)) = own.or(seats.first().filter(|_| spectator)) else {
        net.send(&ToServer::Quit);
        return;
    };
    let sight = net
        .returned
        .then(|| read_sight(&world.resource::<MenuState>().root))
        .flatten();
    net.game = Some(NetGame {
        spectator,
        over: None,
        title: start.title.clone(),
        hold: None,
        parts: Vec::new(),
        rebuilding: None,
        wanted: Vec::new(),
        sight,
        kept: None,
        told: None,
        history: (!spectator).then(|| {
            Keeper::new(
                &world.resource::<MenuState>().root,
                net.online,
                &start.title,
                &start.selection,
                kingdom,
                net.returned,
            )
        }),
        kingdom,
        seats,
        speed: start.speed,
        ready: false,
        go: false,
        waits: None,
        awaited: Vec::new(),
        gone: Vec::new(),
        turns: VecDeque::new(),
        received: 0,
        applied: 0,
        real_ns: 0,
        stash: None,
        eyes: None,
        lines: Vec::new(),
        cut: false,
        replied: None,
        paused: false,
        left: false,
    });
    {
        let mut menu = world.resource_mut::<MenuState>();
        menu.setup = start.setup.clone();
        menu.net.playing = true;
        menu.net.status = retzar::lang::fill("Caricamento di «{}»…", &[&start.title]);
    }
    if let Err(e) = super::menu_ui::start_load(world, start.selection, None) {
        let mut menu = world.resource_mut::<MenuState>();
        menu.net.status = e.to_string();
        menu.net.playing = false;
        net.game = None;
        net.send(&ToServer::Quit);
    }
}

/// The scene of the network game, just installed: its kingdom becomes the
/// interface's, and the server learns it is ready.
pub fn prepare_scene(world: &mut World, scene: &mut Scene) {
    let Some(mut net) = world.get_resource_mut::<Net>() else {
        return;
    };
    let Some(g) = net.game.as_mut().filter(|g| !g.ready) else {
        return;
    };
    let Some(mut sim) = scene.mission.simulation.take() else {
        return;
    };
    sim.speed = g.speed;
    let m = &mut scene.mission;
    m.network = true;
    if g.spectator {
        g.eyes.get_or_insert_default().join(&mut sim, m);
    }
    g.stash = Some(part(&mut sim, m, Some(g.kingdom)));
    if g.spectator {
        // They see all of the map, without touching what the players see.
        super::gameplay::reveal(&mut sim, m);
        scene.revealed = true;
        g.lines
            .push(retzar::lang::t("Stai guardando la partita come spettatore").into());
    }
    m.simulation = Some(sim);
    g.ready = true;
    net.send(&ToServer::Loaded);
}

/// How often the relay is told how a game goes that nobody has won yet.
const REPORT_EVERY: Duration = Duration::from_secs(60);
/// Tell the relay how the game stands, for the ranking: when a kingdom won
/// or lost, now and then, and before leaving (`last`).
fn report(net: &mut Net, scene: Option<&Scene>, last: bool) {
    let online = net.online;
    let (Some(link), Some(g), Some(scene)) = (net.link.clone(), net.game.as_mut(), scene) else {
        return;
    };
    if let Some(sim) = scene.mission.simulation.as_ref()
        && g.ready
        && !g.left
        && g.applied > 0
        && let Some(history) = &mut g.history
    {
        if last {
            history.look(sim, &scene.mission);
        } else if history.update(sim, &scene.mission)
            && let Some(Err(e)) = scene.recorder.as_ref().map(|r| r.write_own())
        {
            warn!("Replica della partita: {e}");
        }
    }
    // A game that waits for another's state may see something else.
    if !online || g.spectator || !g.ready || g.left || g.applied == 0 || g.hold.is_some() {
        return;
    }
    let Some(sim) = scene.mission.simulation.as_ref() else {
        return;
    };
    let ends = gameplay::tally::ends(sim, &scene.mission);
    let known = g
        .told
        .as_ref()
        .is_some_and(|(said, at)| *said == ends && at.elapsed() < REPORT_EVERY);
    if known && !last {
        return;
    }
    g.told = Some((ends, Instant::now()));
    let report = gameplay::tally::for_ranking(sim, &scene.mission);
    link.send(&ToServer::Report(report));
}

/// The player left the game for the menus (or the load failed): the
/// server learns it.
fn leave_if_gone(world: &mut World, net: &mut Net) {
    let Some(g) = &net.game else {
        return;
    };
    let loading = world.contains_resource::<LoadJob>();
    let menu = world.resource::<MenuState>();
    let in_game = *world.resource::<State<Mode>>().get() == Mode::Mission
        || matches!(
            menu.screen,
            Screen::Pause
                | Screen::Options
                | Screen::Help
                | Screen::Resign
                | Screen::Surrender
                | Screen::Save
                | Screen::Load
                | Screen::End
                | Screen::Stats
        );
    let failed = !g.ready && !loading;
    if (g.ready && !in_game) || failed {
        report(net, world.resource::<Loaded>().scene.as_ref(), true);
        net.send(&ToServer::Quit);
        let spectator = net.spectating();
        net.game = None;
        let mut menu = world.resource_mut::<MenuState>();
        // Someone else's game leaves alone the way back to one's own.
        if !spectator {
            forget_ticket(&mut menu);
        }
        menu.net.playing = false;
        menu.net.watching = None;
        menu.net.room = None;
        if failed {
            let notice = menu.notice.clone();
            menu.net.status = notice;
            let to = menu.search_screen();
            menu.open(to);
        }
        if let Some(scene) = world.resource_mut::<Loaded>().scene.as_mut() {
            scene.mission.network = false;
        }
    }
}

/// Run the network game for `dt` of real time, as far as the turns
/// received allow; the lines to show come back.
pub fn step(world: &mut World, dt: Duration) {
    let weather = world.resource::<MenuState>().current_settings().weather;
    world.resource_scope(|world, mut net: Mut<Net>| {
        let look = look(world, net.game.as_ref().map_or(0, |g| g.kingdom));
        let mut checks = Vec::new();
        let mut lines = Vec::new();
        let mut states = Vec::new();
        world.resource_scope(|world, game: Mut<Game>| {
            let mut loaded = world.resource_mut::<Loaded>();
            let Some(scene) = loaded.scene.as_mut() else {
                return;
            };
            let Some(g) = net.game.as_mut().filter(|g| g.ready && g.go && !g.left) else {
                return;
            };
            let Some(mut sim) = scene.mission.simulation.take() else {
                return;
            };
            run(
                g,
                scene,
                &mut sim,
                &game,
                dt,
                weather,
                look,
                &mut checks,
                &mut lines,
                &mut states,
            );
            scene.mission.simulation = Some(sim);
        });
        report(&mut net, world.resource::<Loaded>().scene.as_ref(), false);
        for (turn, hash) in checks {
            net.send(&ToServer::Check { turn, hash });
        }
        if let Some(link) = &net.link {
            for state in states {
                send_state(link.clone(), state);
            }
        }
        if let Some(g) = net.game.as_mut() {
            g.lines.extend(lines);
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn run(
    g: &mut NetGame,
    scene: &mut Scene,
    sim: &mut Simulation,
    game: &Game,
    dt: Duration,
    weather: bool,
    look: Look,
    checks: &mut Vec<(u64, u64)>,
    lines: &mut Vec<String>,
    states: &mut Vec<GameState>,
) {
    let Some(mut stash) = g.stash.take() else {
        return;
    };
    // The simulation's own fog, memory and stream; no interface kingdom.
    swap(sim, &mut stash);
    let viewer = scene.mission.viewer.take();
    let before = sim.ticks;
    // Behind the turns received, the game hurries; right at the last one,
    // it slows a little so as to keep one in hand.
    let ahead = (g.received * TURN_NS).saturating_sub(g.real_ns);
    let pace = match ahead / TURN_NS {
        0 => 0.85,
        1..=3 => 1.,
        4..=10 => 1.5,
        11..=30 => 3.,
        _ => 10.,
    };
    let budget = ((dt.as_nanos() as f64 * pace) as u64).min(60 * TURN_NS);
    // Whole pieces of the game's clock: every computer's add up the same.
    let mut budget = budget - budget % gameplay::PACE_NS;
    let anchor = scene.mission.player();
    loop {
        if g.real_ns == g.applied * TURN_NS {
            g.wanted.retain(|&t| t >= g.applied);
            if g.wanted.contains(&g.applied) {
                g.wanted.retain(|&t| t != g.applied);
                states.push(GameState::take(
                    g.applied,
                    scene.grid.clone(),
                    &scene.biome,
                    scene.mission.clone(),
                    sim.clone(),
                    scene.recorder.as_ref().map(|r| r.saved().0),
                    g.paused,
                ));
            }
            // Beyond this turn only another game's state leads.
            if g.hold.is_some_and(|t| g.applied >= t)
                || g.turns.front().is_none_or(|t| t.0 != g.applied)
            {
                break;
            }
            let Some((n, orders)) = g.turns.pop_front() else {
                break;
            };
            // For trying the mending: this game goes another way at a turn.
            if cfg!(debug_assertions)
                && std::env::var("RETZAR_STRAY").is_ok_and(|t| t.parse() == Ok(n))
            {
                sim.gameplay.game_rng = NativeRng(0xbad);
            }
            if n % net::CHECK_EVERY == 0 {
                checks.push((n, gameplay::fingerprint(sim, &scene.mission)));
            }
            for (id, data) in orders {
                let Some((_, kingdom, name)) = g.seats.iter().find(|s| s.0 == id) else {
                    continue;
                };
                let kingdom = *kingdom;
                let Ok(order) = serde_json::from_value::<Order>(data) else {
                    continue;
                };
                if let Order::Pause(on) = order {
                    if on != g.paused {
                        g.paused = on;
                        lines.push(if on {
                            retzar::lang::fill("{} ha messo in pausa la partita", &[name])
                        } else {
                            retzar::lang::fill("{} ha ripreso la partita", &[name])
                        });
                    }
                    continue;
                }
                // While the game stands still nobody does anything, and who
                // gave up gives no more orders. Every computer skips the
                // same orders.
                let gone = gameplay::resigned(&sim.gameplay.script, kingdom);
                if gone || (g.paused && !matches!(order, Order::Resign)) {
                    continue;
                }
                let agreed = scene.mission.cheats.agreed;
                apply(scene, sim, game, kingdom, order, viewer, lines);
                if scene.mission.cheats.agreed != agreed {
                    let (yes, all) =
                        gameplay::cheats::agreement(&sim.gameplay.script, &scene.mission);
                    lines.push(retzar::lang::fill(
                        "{} accetta i trucchi ({} di {})",
                        &[name, &yes, &all],
                    ));
                    if yes == all {
                        lines.push(retzar::lang::t("Trucchi attivi per tutti i giocatori").into());
                    }
                }
                // What the order told its kingdom.
                let notices = std::mem::take(&mut sim.gameplay.notices);
                if Some(kingdom) == viewer {
                    lines.extend(notices);
                }
                lines.extend(others(sim, viewer));
            }
            g.applied += 1;
        }
        let step = budget.min(g.applied * TURN_NS - g.real_ns);
        if step == 0 {
            break;
        }
        if g.paused {
            g.real_ns += step;
            budget -= step;
            continue;
        }
        let from = sim.ticks;
        gameplay::advance_with_diplomacy(
            sim,
            &mut scene.mission,
            &mut scene.grid,
            &scene.library,
            &game.gameplay,
            gameplay::game_clock(Duration::from_nanos(step)),
            g.speed,
            weather,
            None,
        );
        if let Some(r) = &mut scene.recorder {
            r.ran(sim, &scene.mission, from);
        }
        if let Some(eyes) = g.eyes.as_mut().filter(|_| sim.ticks != from) {
            eyes.look(sim, &mut scene.mission);
        }
        // The simulation's notices are for its own kingdom.
        let notices = std::mem::take(&mut sim.gameplay.notices);
        if viewer == Some(anchor) {
            lines.extend(notices);
        }
        lines.extend(others(sim, viewer));
        g.real_ns += step;
        budget -= step;
    }
    // Back to the interface's kingdom.
    scene.mission.viewer = viewer;
    swap(sim, &mut stash);
    if sim.ticks != before {
        if let Some(eyes) = &g.eyes {
            eyes.show(sim, &scene.mission, g.kingdom, look);
        } else if scene.revealed {
            sim.measure(&scene.mission);
        } else {
            sim.refresh_visibility(&scene.mission, None);
        }
        sim.fog.changed.clear();
    }
    g.stash = Some(stash);
}

/// The spectator's game gets no more turns, or the wait for one is over.
fn watch_over(world: &mut World, net: &mut Net, reason: &str) {
    let text = retzar::lang::tr(reason).into_owned();
    let mut menu = world.resource_mut::<MenuState>();
    menu.net.watching = None;
    menu.dirty = true;
    match &mut net.game {
        Some(g) if g.spectator => {
            g.over.get_or_insert((text, Instant::now()));
        }
        _ => menu.net.status = text,
    }
}
/// Once the last turns are carried out the spectator goes back to the
/// games, unless the end window came: it stays as long as they want.
fn end_watch(world: &mut World, net: &mut Net) {
    let Some(g) = net.game.as_mut().filter(|g| g.ready && !g.left) else {
        return;
    };
    let Some((reason, since)) = &g.over else {
        return;
    };
    let shown = world.resource::<MissionUi>().ended;
    let more = g.go && g.hold.is_none() && !g.turns.is_empty();
    if !shown && more && since.elapsed() < LAST_TURNS {
        return;
    }
    let decided = (world.resource::<Loaded>().scene.as_ref())
        .and_then(|s| Some(s.mission.simulation.as_ref()?.gameplay.script.decided))
        .unwrap_or(false);
    let playing = *world.resource::<State<Mode>>().get() == Mode::Mission;
    if !shown && decided && playing && since.elapsed() < LAST_TURNS {
        return;
    }
    let reason = reason.clone();
    g.left = true;
    g.paused = false;
    net.send(&ToServer::Quit);
    if shown {
        return;
    }
    net.game = None;
    if let Some(scene) = world.resource_mut::<Loaded>().scene.as_mut() {
        scene.mission.network = false;
    }
    let mut menu = world.resource_mut::<MenuState>();
    menu.net.playing = false;
    let to = menu.search_screen();
    menu.open(to);
    menu.net.status = retzar::lang::fill("Non guardi più la partita: {}", &[&reason]);
    menu.dirty = true;
    world.resource_mut::<NextState<Mode>>().set(Mode::Menu);
}

/// The interface of a spectator, just opened: the list of the players at the
/// top, whose resources and attitudes they choose to see.
pub fn spectate(world: &mut World, scene: &Scene) {
    if !world.resource::<Net>().spectating() {
        return;
    }
    let kingdoms = scene.mission.active_kingdoms().map(|(k, _)| k).collect();
    world.resource_mut::<MissionUi>().hud.watch = Some(retzar::hud::Watch {
        live: true,
        kingdoms,
        ..Default::default()
    });
    world.resource_mut::<MenuState>().watching = true;
}
/// The spectator chose another player, or how to see one of them: with the
/// fog or without it, and with what they explored or not. It is all of this
/// computer: nothing is sent, and the simulation's fog is aside.
pub fn view_as(world: &mut World) {
    let mut ui = world.resource_mut::<MissionUi>();
    let (chosen, again) = (ui.view_as.take(), std::mem::take(&mut ui.look_again));
    if chosen.is_none() && !again {
        return;
    }
    let looks = ui.hud.watch.as_ref().map(|w| w.looks.clone());
    let mut restricted = false;
    world.resource_scope(|world, mut net: Mut<Net>| {
        let Some(g) = net.game.as_mut() else {
            return;
        };
        if let Some(k) = chosen {
            g.kingdom = k;
        }
        let look = looks.and_then(|l| l.get(&g.kingdom).copied());
        let look = look.unwrap_or_default();
        restricted = !look.whole();
        if let Some(scene) = world.resource_mut::<Loaded>().scene.as_mut() {
            scene.mission.viewer = Some(g.kingdom);
            if let Some(eyes) = &g.eyes
                && let Some(mut sim) = scene.mission.simulation.take()
            {
                eyes.show(&mut sim, &scene.mission, g.kingdom, look);
                scene.mission.simulation = Some(sim);
            }
        }
    });
    if restricted {
        // Not left before a dark map: to where that player is.
        super::replay::turn(world);
    }
    world.resource_mut::<MenuState>().dirty = true;
}
/// How the spectator sees the player they look at.
fn look(world: &World, kingdom: u8) -> Look {
    let ui = world.resource::<MissionUi>();
    (ui.hud.watch.as_ref())
        .and_then(|w| w.looks.get(&kingdom).copied())
        .unwrap_or_default()
}

/// Look for games on the local network while the list of the TCP/IP mode
/// shows, and at once when asked to.
fn search(world: &mut World, net: &mut Net) {
    let mut menu = world.resource_mut::<MenuState>();
    if let Some(search) = net.search.take_if(|s| s.done()) {
        let near = (search.found().into_iter())
            .flat_map(|f| f.rooms.into_iter().map(move |r| (f.address.clone(), r)))
            .collect();
        menu.net.searching = false;
        menu.net.relist(|n| n.near = near);
        menu.dirty = true;
    }
    let due = net.searched.is_none_or(|t| t.elapsed() > SEARCH_EVERY);
    if menu.screen != Screen::Multiplayer || menu.net.online || net.search.is_some() || !due {
        return;
    }
    net.searched = Some(Instant::now());
    match Search::start(menu.draft.player_name.trim(), &version()) {
        Ok(search) => {
            net.search = Some(search);
            menu.net.searching = true;
            menu.dirty = true;
        }
        Err(e) => warn!("Ricerca nella rete locale: {e}"),
    }
}

/// Who is out of the game ends its session: the others go on without them,
/// and the end window follows.
pub fn stop_watching(world: &mut World) {
    world.resource_scope(|world, mut net: Mut<Net>| {
        report(&mut net, world.resource::<Loaded>().scene.as_ref(), true);
    });
    let mut net = world.resource_mut::<Net>();
    let Some(g) = net.game.as_mut().filter(|g| !g.left) else {
        return;
    };
    g.left = true;
    g.paused = false;
    net.send(&ToServer::Quit);
    world.resource_mut::<MissionUi>().ended = false;
    forget_ticket(&mut world.resource_mut::<MenuState>());
}

/// The lines the simulation left for `viewer` when it is not its own kingdom.
fn others(sim: &mut Simulation, viewer: Option<u8>) -> impl Iterator<Item = String> + use<> {
    std::mem::take(&mut sim.gameplay.others_notices)
        .into_iter()
        .filter(move |(owner, _)| Some(*owner) == viewer)
        .map(|(_, line)| line)
}

fn apply(
    scene: &mut Scene,
    sim: &mut Simulation,
    game: &Game,
    kingdom: u8,
    order: Order,
    viewer: Option<u8>,
    lines: &mut Vec<String>,
) {
    if let Some(r) = &mut scene.recorder {
        r.order(sim, Some(kingdom), &order);
    }
    // What the rules of the room refuse is always told.
    let told = matches!(&order, Order::Command(_))
        || matches!(&order, Order::Request(req) if matches!(req.order.as_str(), "cheat" | "tribute"));
    let result = retzar::replay::carry_out(
        sim,
        &mut scene.mission,
        &scene.grid,
        &scene.library,
        &game.gameplay,
        Some(kingdom),
        &order,
    );
    if let Err(e) = result
        && Some(kingdom) == viewer
        && (game.gameplay.said(&e) || told && !e.is_empty())
    {
        lines.push(retzar::lang::tr(&e).into_owned());
    }
}

/// How the chat says a line is for one side only, and that nobody is there
/// to read it.
fn side_words(side: net::ChatSide) -> [&'static str; 2] {
    match side {
        net::ChatSide::Allies => [
            "agli alleati",
            "Nessun giocatore è tuo alleato: messaggio non inviato",
        ],
        net::ChatSide::Enemies => [
            "ai nemici",
            "Nessun giocatore è tuo nemico: messaggio non inviato",
        ],
        net::ChatSide::Some => [
            "in privato",
            "Scegli prima i giocatori: messaggio non inviato",
        ],
    }
}
/// The players a line is for, as the chat window has them ticked: allies and
/// enemies are those of the player's own diplomacy.
pub fn chat_to(
    chat: &retzar::hud::ChatState,
    relations: &[u32],
    me: u8,
    seats: &[(u32, u8, String)],
) -> Option<net::ChatTo> {
    use retzar::hud::{Recipients, diplomacy};
    let toward = |k: u8| {
        (relations.get((me as usize).wrapping_sub(1) * 8 + (k as usize).wrapping_sub(1)))
            .map_or(0, |d| d & diplomacy::ATTITUDE)
    };
    let (side, wanted): (_, &dyn Fn(u8) -> bool) = match chat.to {
        Recipients::All => return None,
        Recipients::Allies => (net::ChatSide::Allies, &|k| toward(k) == diplomacy::ALLY),
        Recipients::Enemies => (net::ChatSide::Enemies, &|k| toward(k) == diplomacy::ENEMY),
        Recipients::Custom => (net::ChatSide::Some, &|k| {
            chat.custom.get((k as usize).wrapping_sub(1)) == Some(&true)
        }),
    };
    let players = (seats.iter())
        .filter(|(_, k, _)| *k != me && wanted(*k))
        .map(|(id, _, _)| *id)
        .collect();
    Some(net::ChatTo { side, players })
}

/// The local player's alert, for the allies of its own diplomacy; it comes
/// back to the player itself too.
pub fn send_alert(world: &World, cell: [u16; 2]) {
    let net = world.resource::<Net>();
    let to = (net.game.as_ref())
        .zip(world.resource::<Loaded>().scene.as_ref())
        .and_then(|(g, s)| {
            let allies = retzar::hud::ChatState {
                to: retzar::hud::Recipients::Allies,
                ..Default::default()
            };
            chat_to(&allies, &s.mission.diplomacy, g.kingdom, &g.seats)
        });
    if to.is_some() {
        net.alert(cell, to);
    }
}

/// The local player's orders of this frame, for the server: the commands,
/// the chat lines (an «AI …» line is also the command of the computer
/// players) and a new diplomacy.
pub fn send_orders(
    world: &mut World,
    requests: &[gameplay::Request],
    said: &[String],
    diplomacy: Option<&[u32]>,
) {
    let row = diplomacy.and_then(|d| {
        let scene = world.resource::<Loaded>().scene.as_ref()?;
        let v = scene.mission.viewer? as usize - 1;
        let row: [u32; 8] = d.get(v * 8..v * 8 + 8)?.try_into().ok()?;
        let now = scene.mission.diplomacy.get(v * 8..v * 8 + 8)?;
        (row[..] != *now).then_some(row)
    });
    let to = (world.resource::<Net>().game.as_ref())
        .zip(world.resource::<Loaded>().scene.as_ref())
        .and_then(|(g, s)| {
            let chat = &world.resource::<MissionUi>().hud.chat;
            chat_to(chat, &s.mission.diplomacy, g.kingdom, &g.seats)
        });
    let mut unread = false;
    let net = world.resource::<Net>();
    if net.spectating() {
        return;
    }
    for r in requests {
        net.order(&Order::Request(r.clone()));
    }
    for line in said {
        if gameplay::ai::chat_command(line) {
            net.order(&Order::Command(line.clone()));
        } else if !line.trim().is_empty() {
            if to.as_ref().is_some_and(|t| t.players.is_empty()) {
                unread = true;
            } else {
                net.chat(line.trim(), to.clone());
            }
        }
    }
    if let Some(row) = row {
        net.order(&Order::Diplomacy(row));
    }
    if let Some(to) = to.filter(|_| unread) {
        let line = retzar::lang::t(side_words(to.side)[1]).to_owned();
        if let Some(g) = world.resource_mut::<Net>().game.as_mut() {
            g.lines.push(line);
        }
    }
}

/// The lines the network game has for the message list.
pub fn take_lines(world: &mut World) -> Vec<String> {
    world
        .resource_mut::<Net>()
        .game
        .as_mut()
        .map(|g| std::mem::take(&mut g.lines))
        .unwrap_or_default()
}

/// The answer to the script's window, once for each window.
pub fn reply(world: &mut World, answer: usize) {
    let mut net = world.resource_mut::<Net>();
    let Some(g) = net.game.as_mut() else {
        return;
    };
    if g.spectator || g.replied == Some(g.applied) {
        return;
    }
    g.replied = Some(g.applied);
    net.order(&Order::Reply(answer));
}

#[cfg(test)]
mod tests {
    use super::*;
    use retzar::hud::{ChatState, Recipients, diplomacy};

    /// A line for the allies or the enemies names nobody else: the server
    /// goes by this list.
    #[test]
    fn the_chat_names_only_the_side_it_is_for() {
        let seats: Vec<(u32, u8, String)> = [(11, 1), (12, 2), (13, 3), (14, 4)]
            .map(|(id, k)| (id, k, String::new()))
            .into();
        let mut relations = vec![diplomacy::NEUTRAL; 64];
        relations[8] = diplomacy::ALLY | diplomacy::VISION; // 2 toward 1
        relations[8 + 2] = diplomacy::ENEMY; // 2 toward 3
        relations[2] = diplomacy::ALLY; // 1 toward 3 is not 2's business
        let mut chat = ChatState::default();
        let mut to = |side| {
            chat.to = side;
            chat.custom[3] = true;
            chat.custom[1] = true;
            chat_to(&chat, &relations, 2, &seats).map(|t| t.players)
        };
        assert_eq!(to(Recipients::All), None);
        assert_eq!(to(Recipients::Allies), Some(vec![11]));
        assert_eq!(to(Recipients::Enemies), Some(vec![13]));
        assert_eq!(to(Recipients::Custom), Some(vec![14]));
    }

    /// Computers that give the time in different pieces end at the same
    /// point, a fifth behind the real time.
    #[test]
    fn the_game_clock_loses_nothing_between_pieces() {
        let total = 60 * TURN_NS;
        for piece in [16_666_665, 7_000_005, 99_999_995] {
            let mut left = total;
            let mut clock = Duration::ZERO;
            while left > 0 {
                let step = left.min(piece);
                clock += gameplay::game_clock(Duration::from_nanos(step));
                left -= step;
            }
            assert_eq!(clock, Duration::from_millis(60 * net::TURN_MS * 4 / 5));
        }
        // A peasant's 8 seconds are 10 on the player's watch.
        let peasant = gameplay::game_clock(Duration::from_secs(10));
        assert_eq!(peasant, Duration::from_secs(8));
    }
}
