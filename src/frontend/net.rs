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
use super::{
    Game, MenuState, Mode,
    menu_ui::LoadJob,
    scene::{Loaded, Scene},
};
use bevy::prelude::*;
use retzar::{
    gameplay,
    menu::{NetRequest, Screen, Selection},
    net::{self, Connection, FromServer, GameStart, Order, ToServer},
    simulation::{Fog, Memory, NativeRng, Simulation},
    world::MissionWorld,
};
use std::{
    collections::{BTreeMap, VecDeque},
    time::{Duration, Instant},
};

const TURN_NS: u64 = net::TURN_MS * 1_000_000;

#[derive(Resource, Default)]
pub struct Net {
    link: Option<Connection>,
    server: Option<net::server::Handle>,
    pub game: Option<NetGame>,
    last_list: Option<Instant>,
}

/// A network game being played.
pub struct NetGame {
    /// This computer's kingdom.
    pub kingdom: u8,
    /// Each player's number on the server, kingdom and name.
    seats: Vec<(u32, u8, String)>,
    speed: u8,
    /// The scene is open and the server knows it.
    pub ready: bool,
    /// Every player opened it: the turns run.
    go: bool,
    turns: VecDeque<(u64, Vec<(u32, serde_json::Value)>)>,
    received: u64,
    applied: u64,
    /// Real time given to the simulation since the first turn.
    real_ns: u64,
    stash: Option<Stash>,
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
    fn send(&self, m: &ToServer) {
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
    pub fn chat(&self, text: &str) {
        self.send(&ToServer::Chat { text: text.into() });
    }
}

/// The link, opened when the screens first need it.
fn connect(net: &mut Net, menu: &mut retzar::menu::Menu) -> bool {
    if net.link.is_some() {
        return true;
    }
    let address = match menu.net.server.trim() {
        "" if net.server.is_some() => "127.0.0.1".to_owned(),
        "" => {
            menu.net.status = retzar::lang::t("Scrivi l'indirizzo del server").into();
            return false;
        }
        a => a.to_owned(),
    };
    let name: String = menu.draft.player_name.trim().to_owned();
    match Connection::open(&address, &name, &version()) {
        Ok(link) => {
            menu.net.status = retzar::lang::fill("Connessione a {}…", &[&link.address]);
            net.link = Some(link);
            menu.net.save(&menu.root);
            true
        }
        Err(e) => {
            menu.net.status = retzar::lang::fill(
                "Impossibile collegarsi a {}: {}",
                &[&address, &e.to_string()],
            );
            false
        }
    }
}

fn disconnect(net: &mut Net, menu: &mut retzar::menu::Menu) {
    net.link = None;
    menu.net.connected = false;
    menu.net.room = None;
    menu.net.rooms.clear();
    menu.net.picked = None;
    menu.net.choice = None;
}

/// The menu's requests, the server's messages, and the end of a game.
pub fn update(world: &mut World) {
    world.resource_scope(|world, mut net: Mut<Net>| {
        requests(world, &mut net);
        messages(world, &mut net);
        leave_if_gone(world, &mut net);
        // On the search screen the list stays fresh.
        let menu = world.resource::<MenuState>();
        if menu.screen == Screen::Multiplayer
            && menu.net.connected
            && net
                .last_list
                .is_none_or(|t| t.elapsed() > Duration::from_secs(4))
        {
            net.send(&ToServer::List);
            net.last_list = Some(Instant::now());
        }
    });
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
            Screen::End | Screen::Stats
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
                if connect(net, menu) {
                    net.send(&ToServer::List);
                }
            }
            NetRequest::Create => {
                if connect(net, menu) {
                    let name = menu.draft.player_name.trim().to_owned();
                    net.send(&ToServer::Create {
                        name: retzar::lang::fill("Partita di {}", &[&name]),
                        password: menu.net.password.clone(),
                    });
                    menu.net.choice = None;
                    menu.net.chat.clear();
                }
            }
            NetRequest::Join(room) => {
                if connect(net, menu) {
                    net.send(&ToServer::Join {
                        room,
                        password: menu.net.password.clone(),
                    });
                    menu.net.choice = None;
                    menu.net.chat.clear();
                }
            }
            NetRequest::Leave => {
                net.send(&ToServer::Leave);
                menu.net.room = None;
                menu.net.choice = None;
            }
            NetRequest::Disconnect => disconnect(net, menu),
            NetRequest::Chat(text) => net.chat(&text),
            NetRequest::Describe(text) => net.send(&ToServer::Describe { text }),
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
        }
    }
}

/// The host starts the game: the seats get kingdoms, the people's rows
/// their names.
fn start(net: &mut Net, menu: &mut retzar::menu::Menu) {
    let (Some(room), Some(choice)) = (menu.net.room.clone(), menu.net.choice.clone()) else {
        return;
    };
    let Some(mut setup) = choice.setup.clone() else {
        return;
    };
    let Some(human) = setup.human else {
        return;
    };
    // The rows that take part, the host's first.
    let mut rows: Vec<usize> = vec![human];
    rows.extend(
        setup
            .kingdoms
            .iter()
            .map(|k| k.record)
            .filter(|&r| r != human),
    );
    if let Some(n) = setup.players {
        rows.truncate(n.max(1));
    }
    // The host's seat is the first; the others follow the server's order.
    let mut seats = room.members.clone();
    if let Some(i) = seats.iter().position(|m| m.id == room.host) {
        let host = seats.remove(i);
        seats.insert(0, host);
    }
    if seats.len() > rows.len() {
        menu.net.status = retzar::lang::fill(
            "La mappa ha {} regni per {} giocatori: scegline un'altra",
            &[&rows.len(), &seats.len()],
        );
        return;
    }
    let kingdoms: Vec<u8> = rows[..seats.len()].iter().map(|&r| r as u8 + 1).collect();
    setup.humans = rows[..seats.len()].to_vec();
    for (seat, &row) in seats.iter().zip(&rows).skip(1) {
        if let Some(k) = setup.kingdoms.iter_mut().find(|k| k.record == row) {
            k.name = Some(seat.name.clone());
            k.ai.clear();
        }
    }
    let game = GameStart {
        selection: choice.selection.clone(),
        setup: Some(setup),
        kingdoms,
        speed: menu.settings.speed,
        title: choice.title.clone(),
        mission: match choice.selection {
            Selection::Scenario {
                campaign: None,
                mission,
            } => menu.catalog.missions.get(mission).map(|m| m.id.clone()),
            _ => None,
        },
    };
    // The order of the seats the server will give is that of the room:
    // send the kingdoms by player number.
    let by_id: Vec<(u32, u8)> = seats
        .iter()
        .zip(&game.kingdoms)
        .map(|(s, &k)| (s.id, k))
        .collect();
    if let Ok(mut value) = serde_json::to_value(&game) {
        value["by_id"] = serde_json::json!(by_id);
        net.send(&ToServer::Start { game: value });
    }
}

fn post(world: &mut World, net: &mut Net, line: String) {
    if net.game.is_some() {
        if let Some(g) = net.game.as_mut() {
            g.lines.push(line.clone());
        }
    }
    world.resource_mut::<MenuState>().net.say(line);
    world.resource_mut::<MenuState>().dirty = true;
}

fn messages(world: &mut World, net: &mut Net) {
    let Some(link) = &net.link else {
        return;
    };
    let incoming = link.poll();
    let closed = if incoming.is_empty() {
        link.closed()
    } else {
        None
    };
    for m in incoming {
        world.resource_mut::<MenuState>().dirty = true;
        match m {
            FromServer::Welcome { id, .. } => {
                let mut menu = world.resource_mut::<MenuState>();
                menu.net.me = id;
                menu.net.connected = true;
                menu.net.status = retzar::lang::t("Connesso al server").into();
                net.send(&ToServer::List);
                net.last_list = Some(Instant::now());
            }
            FromServer::Rooms { rooms } => {
                let mut menu = world.resource_mut::<MenuState>();
                let picked = menu
                    .net
                    .picked
                    .and_then(|i| menu.net.rooms.get(i))
                    .map(|r| r.id);
                menu.net.picked = picked.and_then(|id| rooms.iter().position(|r| r.id == id));
                menu.net.rooms = rooms;
            }
            FromServer::Room { room } => {
                let mut menu = world.resource_mut::<MenuState>();
                if let Some(old) = &menu.net.room {
                    let joined: Vec<String> = room
                        .members
                        .iter()
                        .filter(|m| !old.members.contains(m))
                        .map(|m| m.name.clone())
                        .collect();
                    for name in joined {
                        menu.net
                            .say(retzar::lang::fill("{} è entrato nella stanza", &[&name]));
                    }
                }
                menu.net.room = Some(room);
                if menu.screen == Screen::Multiplayer {
                    menu.net.status.clear();
                    menu.open(Screen::Lobby);
                }
            }
            FromServer::Left { reason } => {
                let mut menu = world.resource_mut::<MenuState>();
                menu.net.room = None;
                menu.net.choice = None;
                if !reason.is_empty() {
                    menu.net.status = retzar::lang::tr(&reason).into_owned();
                }
                if menu.screen == Screen::Lobby {
                    menu.open(Screen::Multiplayer);
                }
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
            FromServer::Chat { from, text } => post(world, net, format!("{from}: {text}")),
            FromServer::Gone { name, .. } => {
                let line = retzar::lang::fill("{} ha lasciato la partita", &[&name]);
                post(world, net, line);
            }
            FromServer::Desync { turn } => {
                let text = world
                    .resource::<Game>()
                    .skin
                    .locale
                    .label("err", "netasyncbad");
                warn!("Partita in rete non più sincronizzata al turno {turn}");
                post(world, net, text);
            }
            FromServer::Error { text } => {
                let text = retzar::lang::tr(&text).into_owned();
                if net.game.is_some() {
                    post(world, net, text);
                } else {
                    world.resource_mut::<MenuState>().net.status = text;
                }
            }
            FromServer::Pong => {}
        }
    }
    if let Some(reason) = closed {
        let mut menu = world.resource_mut::<MenuState>();
        disconnect(net, &mut menu);
        let text = retzar::lang::fill("Connessione persa: {}", &[&retzar::lang::tr(&reason)]);
        menu.net.status = text.clone();
        if menu.screen == Screen::Lobby {
            menu.open(Screen::Multiplayer);
        }
        if let Some(g) = net.game.as_mut() {
            g.cut = true;
            g.lines.push(text);
        }
    }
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
    let Some(&(_, kingdom, _)) = seats.iter().find(|s| s.0 == me) else {
        net.send(&ToServer::Quit);
        return;
    };
    net.game = Some(NetGame {
        kingdom,
        seats,
        speed: start.speed,
        ready: false,
        go: false,
        turns: VecDeque::new(),
        received: 0,
        applied: 0,
        real_ns: 0,
        stash: None,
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
    g.stash = Some(part(&mut sim, m, Some(g.kingdom)));
    m.simulation = Some(sim);
    g.ready = true;
    net.send(&ToServer::Loaded);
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
        net.send(&ToServer::Quit);
        net.game = None;
        let mut menu = world.resource_mut::<MenuState>();
        menu.net.playing = false;
        menu.net.room = None;
        menu.net.choice = None;
        if failed {
            let notice = menu.notice.clone();
            menu.net.status = notice;
            menu.open(Screen::Multiplayer);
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
        let mut checks = Vec::new();
        let mut lines = Vec::new();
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
                &mut checks,
                &mut lines,
            );
            scene.mission.simulation = Some(sim);
        });
        for (turn, hash) in checks {
            net.send(&ToServer::Check { turn, hash });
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
    checks: &mut Vec<(u64, u64)>,
    lines: &mut Vec<String>,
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
    let mut budget = ((dt.as_nanos() as f64 * pace) as u64).min(60 * TURN_NS);
    let anchor = scene.mission.player();
    loop {
        if g.real_ns == g.applied * TURN_NS {
            let Some((n, orders)) = g.turns.pop_front() else {
                break;
            };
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
            Duration::from_nanos(step),
            g.speed,
            weather,
            None,
        );
        if let Some(r) = &mut scene.recorder {
            r.ran(sim, &scene.mission, from);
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
        if scene.revealed {
            sim.measure(&scene.mission);
        } else {
            sim.refresh_visibility(&scene.mission, None);
        }
        sim.fog.changed.clear();
    }
    g.stash = Some(stash);
}

/// Who is out of the game ends its session: the others go on without them,
/// and the end window follows.
pub fn stop_watching(world: &mut World) {
    let mut net = world.resource_mut::<Net>();
    let Some(g) = net.game.as_mut().filter(|g| !g.left) else {
        return;
    };
    g.left = true;
    g.paused = false;
    net.send(&ToServer::Quit);
    world.resource_mut::<super::mission::MissionUi>().ended = false;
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
    let cheat = matches!(&order, Order::Request(req) if req.order == "cheat");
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
        && (game.gameplay.said(&e) || cheat && !e.is_empty())
    {
        lines.push(retzar::lang::tr(&e).into_owned());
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
    let net = world.resource::<Net>();
    for r in requests {
        net.order(&Order::Request(r.clone()));
    }
    for line in said {
        if gameplay::ai::chat_command(line) {
            net.order(&Order::Command(line.clone()));
        } else if !line.trim().is_empty() {
            net.chat(line.trim());
        }
    }
    if let Some(row) = row {
        net.order(&Order::Diplomacy(row));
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
    if g.replied == Some(g.applied) {
        return;
    }
    g.replied = Some(g.applied);
    net.order(&Order::Reply(answer));
}
