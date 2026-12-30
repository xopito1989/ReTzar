//! Replays in the window: the games on random maps and over the network
//! record themselves, and a replay chosen on the load page runs here, at the
//! pace of who watches it and with the fog of the player they choose, or
//! none.
use super::{
    Game, MapView, MenuState, Mode, input,
    mission::{MissionUi, Travel},
    net::{Stash, part, swap},
    scene::{Loaded, PreparedScene, Scene},
    view::{Surface, hud_layout},
};
use bevy::{prelude::*, window::PrimaryWindow};
use retzar::{
    hud::{Panel, Watch},
    lang::{fill, t},
    net::state::GameState,
    replay::{Event, Meta, Playback, Position, Recorder, Recording, clock},
    simulation::{Fog, NativeRng, Simulation, SpeedKey},
    world::{GameSetup, MissionWorld, ObjectLibrary},
};
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread::JoinHandle,
    time::Duration,
};

/// The paces of a replay, in times the game's, and the one it starts at.
const PACES: [f64; 6] = [0., 0.5, 1., 2., 4., 8.];
const NORMAL: usize = 2;
/// The simulation's share of a frame, at the most: a pace the computer
/// cannot keep slows down instead of stopping the window.
const FRAME: Duration = Duration::from_millis(30);

/// How the game being installed was opened.
#[derive(Default)]
pub struct Origin {
    pub setup: Option<GameSetup>,
    /// The simulation's stream of sounds and pictures as it was, before the
    /// first pictures of the scene drew from it.
    pub aux: Option<NativeRng>,
    /// A loaded game, with the replay its save kept: saves of earlier
    /// versions have none, and their games record nothing.
    pub saved: Option<Option<Recording>>,
}

/// A replay on the screen.
pub struct Watching {
    pub playback: Playback,
    stash: Option<Stash>,
    pace: usize,
    /// The kingdom of who recorded it: the end window is theirs, whoever
    /// the replay is watched as.
    pub recorder: u8,
    /// Where the kingdoms started, for those with nothing left.
    homes: BTreeMap<u8, [u16; 2]>,
    /// The whole land shown as explored, and the fog of war over it. They
    /// are of who watches: nothing of the recorded game changes.
    explored: bool,
    fog: bool,
    /// What is drawn changed by who watches, not by the game.
    redraw: bool,
    /// The kingdom changed: the view goes to it if it does not see the
    /// place shown.
    turned: bool,
    revision: u64,
    /// The pace it goes on at after a stop.
    resume: usize,
    seek: Option<Seek>,
}

pub fn watching(world: &World) -> bool {
    world
        .resource::<Loaded>()
        .scene
        .as_ref()
        .is_some_and(|s| s.watching.is_some())
}

/// The game just installed starts recording itself, if it is of those that do.
pub fn record(world: &mut World, scene: &mut Scene, origin: Origin) {
    world.resource_mut::<MenuState>().watching = false;
    let menu = world.resource::<MenuState>();
    // Nor does a spectator keep others' games.
    let spectator = world.resource::<super::net::Net>().spectating();
    if spectator || menu.editing || !Meta::kept(&scene.selection, scene.mission.network) {
        return;
    }
    let Some(sim) = scene.mission.simulation.as_mut() else {
        return;
    };
    let (recording, loaded) = match origin.saved {
        Some(None) => return,
        Some(Some(r)) => (r, true),
        None => (
            Recording {
                meta: Meta {
                    version: env!("CARGO_PKG_VERSION").into(),
                    protocol: retzar::net::PROTOCOL,
                    title: scene.title.clone(),
                    selection: scene.selection.clone(),
                    scenario: scene.scenario_id.clone(),
                    setup: origin.setup,
                    network: scene.mission.network,
                    viewer: scene.mission.viewer,
                    speed: if scene.mission.network {
                        sim.speed
                    } else {
                        retzar::simulation::NORMAL_SPEED
                    },
                    ticks: 0,
                    played_ms: None,
                },
                events: Vec::new(),
                checks: Vec::new(),
            },
            false,
        ),
    };
    let mut recorder = Recorder::new(&menu.root, recording);
    recorder.kept_at = world.resource::<super::net::Net>().replay_file();
    if !scene.mission.network {
        if let Some(aux) = origin.aux {
            sim.gameplay.aux_rng = aux;
        }
        recorder.swap(sim);
    }
    if loaded {
        recorder.event(sim, Event::Loaded);
    }
    scene.recorder = Some(recorder);
}

/// The game just installed is that of a replay.
pub fn watch(world: &mut World, scene: &mut Scene, recording: Recording) {
    world.resource_mut::<MenuState>().watching = true;
    let Some(mut sim) = scene.mission.simulation.take() else {
        return;
    };
    let meta = &recording.meta;
    let viewer = meta.viewer.filter(|k| (1..=8).contains(k));
    sim.speed = meta.speed.min(20);
    scene.mission.network = meta.network;
    scene.mission.viewer = None;
    let recorder = viewer.unwrap_or_else(|| scene.mission.player());
    let mut homes = BTreeMap::new();
    let kingdoms: Vec<u8> = scene.mission.active_kingdoms().map(|(k, _)| k).collect();
    for &k in &kingdoms {
        scene.mission.viewer = Some(k);
        homes.extend(scene.mission.home().map(|at| (k, at)));
    }
    scene.mission.viewer = None;
    let old = meta.protocol != retzar::net::PROTOCOL || meta.version != env!("CARGO_PKG_VERSION");
    if old {
        let now = world.resource::<Time>().elapsed_secs();
        let line = fill("Replica registrata con ReTzar {}", &[&meta.version]);
        super::mission::post(&mut world.resource_mut::<MissionUi>(), line, now);
    }
    // An older recording runs by the rules of its version.
    sim.gameplay.rules = meta.protocol.min(retzar::gameplay::RULES);
    let playback = Playback::new(recording, &mut sim, &mut scene.mission);
    let stash = part(&mut sim, &mut scene.mission, Some(recorder));
    world.resource_mut::<MissionUi>().hud.watch = Some(Watch {
        kingdoms,
        fog: true,
        ..Default::default()
    });
    scene.mission.simulation = Some(sim);
    scene.watching = Some(Watching {
        playback,
        stash: Some(stash),
        pace: NORMAL,
        recorder,
        homes,
        explored: false,
        fog: true,
        redraw: false,
        turned: false,
        revision: 0,
        resume: NORMAL,
        seek: None,
    });
}

/// A jump in time on its way: the game runs apart, from the last moment kept
/// before the place asked for, while the one on the screen waits.
struct Seek {
    /// Where it goes, and where it is.
    to: u64,
    at: Arc<AtomicU64>,
    /// Another place was asked for meanwhile.
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<retzar::Result<Option<Arrival>>>>,
}
impl Drop for Seek {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
type Arrival = (PreparedScene, Playback);

impl Seek {
    /// `sim` and `scene` as the replay has them, the simulation's own sight
    /// in place and nobody's eyes on them.
    fn new(
        to: u64,
        playback: &Playback,
        sim: &Simulation,
        scene: &Scene,
        game: &Game,
        weather: bool,
    ) -> Self {
        let mut playback = playback.clone();
        // From here when it is on the way and nothing nearer was kept.
        let here = (sim.ticks <= to && playback.kept_before(to).is_none_or(|t| t <= sim.ticks))
            .then(|| Playback::position(sim, &scene.mission, &scene.grid));
        let at = Arc::new(AtomicU64::new(sim.ticks));
        let stop = Arc::new(AtomicBool::new(false));
        let (reached, given_up) = (at.clone(), stop.clone());
        let (assets, catalog) = (game.assets.clone(), game.gameplay.clone());
        let biome = scene.biome.clone();
        let rules = scene.mission.game_rules.edition;
        let handle = std::thread::Builder::new()
            .name("Salto nella replica".into())
            .spawn(move || {
                let edition = assets.of_edition(rules)?;
                let library = ObjectLibrary::load(&edition, &biome)?;
                let mut position = match here {
                    Some(p) => p,
                    None => playback
                        .back_to(to)
                        .ok_or("La replica non ha ancora un momento a cui tornare")?,
                };
                let slice = Duration::from_millis(50);
                while !playback.run_to(to, &mut position, &library, &catalog, weather, slice) {
                    if given_up.load(Ordering::Relaxed) {
                        return Ok(None);
                    }
                    reached.store(position.sim.ticks, Ordering::Relaxed);
                }
                reached.store(position.sim.ticks, Ordering::Relaxed);
                let Position { sim, mission, grid } = position;
                let state = GameState::take(sim.ticks, grid, &biome, mission, sim, None, false);
                Ok(Some((
                    super::scene::prepare_state(&assets, state)?,
                    playback,
                )))
            })
            .ok();
        Self {
            to,
            at,
            stop,
            handle,
        }
    }
}

/// The jump is done: its game takes the place of the one on the screen,
/// which keeps the view, the pace and whose eyes it is watched with.
fn arrive(world: &mut World) {
    if world.contains_resource::<super::menu_ui::LoadJob>() {
        return;
    }
    let mut loaded = world.resource_mut::<Loaded>();
    let Some(scene) = loaded.scene.as_mut() else {
        return;
    };
    let done = (scene.watching.as_mut()).and_then(|w| {
        w.seek
            .take_if(|s| s.handle.as_ref().is_none_or(|h| h.is_finished()))
    });
    let Some(mut seek) = done else {
        return;
    };
    let (mut prepared, playback) = match seek.handle.take().map(JoinHandle::join) {
        Some(Ok(Ok(Some(arrival)))) => arrival,
        Some(Ok(Ok(None))) => return,
        e => {
            let why = match e {
                Some(Ok(Err(e))) => e.to_string(),
                _ => t("Il caricamento si è interrotto").to_owned(),
            };
            error!("Salto nella replica: {why}");
            let mut menu = world.resource_mut::<MenuState>();
            menu.notice = retzar::lang::tr(&why).into_owned();
            menu.dirty = true;
            return;
        }
    };
    let Some(old) = scene.watching.take() else {
        return;
    };
    prepared.title = std::mem::take(&mut scene.title);
    prepared.description = std::mem::take(&mut scene.description);
    prepared.source_entries = std::mem::take(&mut scene.source_entries);
    prepared.portraits = std::mem::take(&mut scene.portraits);
    prepared.selection = scene.selection.clone();
    prepared.scenario_id = scene.scenario_id.take();
    let viewer = scene.mission.viewer;
    if let Some(r) = &mut prepared.restored {
        r.visual_time = scene.visual_time;
    }
    // The first pictures of the scene draw from the simulation's stream,
    // which only the replay may do.
    let aux = (prepared.mission.simulation.as_ref()).map(|s| s.gameplay.aux_rng);
    let mut ui = std::mem::take(&mut *world.resource_mut::<MissionUi>());
    let view = *world.resource::<MapView>();
    let bars = world.resource::<super::mission::Overlay>().bars_kept();
    let mode = world.resource::<State<Mode>>().get().clone();
    let (over, setup) = {
        let menu = world.resource::<MenuState>();
        (menu.over, menu.setup.clone())
    };
    super::menu_ui::install_prepared(world, prepared, None);
    world.insert_resource(view);
    world
        .resource_mut::<super::mission::Overlay>()
        .keep_bars(bars);
    if mode == Mode::Menu {
        world.resource_mut::<NextState<Mode>>().set(Mode::Menu);
    }
    let mut loaded = world.resource_mut::<Loaded>();
    let Some(scene) = loaded.scene.as_mut() else {
        return;
    };
    let Some(mut sim) = scene.mission.simulation.take() else {
        return;
    };
    if let Some(aux) = aux {
        sim.gameplay.aux_rng = aux;
    }
    // Only what is there at that moment stays selected.
    let m = &scene.mission;
    let there = |i: usize| m.objects.get(i).is_some_and(|o| o.selectable());
    ui.hud.selected.retain(|&i| there(i));
    ui.hud.selection_changed();
    ui.paged = ui.hud.selected.clone();
    ui.hud.tree = None;
    for g in &mut ui.groups {
        g.retain(|&i| there(i));
    }
    if matches!(
        ui.hud.panel,
        Some(Panel::Story | Panel::Narration | Panel::Say)
    ) {
        ui.hud.set_panel(None);
    }
    ui.ended = false;
    let stash = part(&mut sim, &mut scene.mission, viewer);
    scene.mission.simulation = Some(sim);
    scene.watching = Some(Watching {
        playback,
        stash: Some(stash),
        redraw: true,
        turned: false,
        revision: old.revision + 1,
        seek: None,
        homes: old.homes.clone(),
        ..old
    });
    world.insert_resource(ui);
    let mut menu = world.resource_mut::<MenuState>();
    menu.over = over && mode == Mode::Menu;
    menu.setup = setup;
    menu.watching = true;
    menu.dirty = true;
}

/// The keys of a replay: those of the game's speed, or + and −, change its
/// pace; V shows the whole map and back. A kingdom chosen in the bar at the
/// top becomes the one the replay is watched as.
pub fn keys(world: &mut World, speed: Option<SpeedKey>) {
    let chosen = world.resource_mut::<MissionUi>().view_as.take();
    let keys = world.resource::<ButtonInput<KeyCode>>();
    let typed = world.resource::<input::TypedKeys>();
    let free = world.resource::<MissionUi>().hud.panel.is_none();
    let pressed = |c: &str| free && input::hit(keys, typed, c);
    let faster = matches!(speed, Some(SpeedKey::Faster | SpeedKey::Turbo)) || pressed("char:+");
    let slower = matches!(speed, Some(SpeedKey::Slower)) || pressed("char:-");
    let reveal = free && keys.just_pressed(KeyCode::KeyV);
    let travel = [
        (KeyCode::KeyJ, Travel::Skip(-30)),
        (KeyCode::KeyL, Travel::Skip(30)),
        (KeyCode::KeyK, Travel::Stop),
    ]
    .into_iter()
    .find(|(key, _)| free && keys.just_pressed(*key))
    .map(|(_, travel)| travel);
    if travel.is_some() {
        world.resource_mut::<MissionUi>().replay = travel;
    }
    let mut loaded = world.resource_mut::<Loaded>();
    let Some((w, m)) = loaded
        .scene
        .as_mut()
        .and_then(|s| Some((s.watching.as_mut()?, &mut s.mission)))
    else {
        return;
    };
    if faster {
        w.pace = (w.pace + 1).min(PACES.len() - 1);
    } else if slower {
        w.pace = w.pace.saturating_sub(1);
    }
    if w.pace != 0 {
        w.resume = w.pace;
    }
    if reveal {
        // The whole map, or back to the eyes of who is watched.
        let whole = w.explored && !w.fog;
        (w.explored, w.fog) = (!whole, whole);
        w.redraw = true;
    }
    if let Some(k) = chosen.filter(|&k| m.viewer != Some(k)) {
        m.viewer = Some(k);
        w.redraw = true;
        w.turned = true;
        // What was open belonged to the kingdom before.
        let mut ui = world.resource_mut::<MissionUi>();
        ui.hud.selected.clear();
        ui.hud.tree = None;
        ui.hud.diplomacy_draft = None;
        ui.hud.tribute = Default::default();
        ui.hud.selection_changed();
        ui.target_order = None;
        ui.idle = 0;
        world.resource_mut::<MenuState>().dirty = true;
    }
}

/// Put on the screen the sight of the kingdom watched, or the whole map.
/// The simulation's own sight is in place, and goes to `stash`.
fn show(w: &mut Watching, sim: &mut Simulation, m: &MissionWorld, stash: &mut Stash) {
    let mut sight = w.playback.sights.of(sim, m.player());
    if w.explored {
        sight.fog.explore_all();
    }
    if !w.fog {
        // All of what is explored is in view, as it is now.
        sight.memory.clear();
        sight.fog.visible.clone_from(&sight.fog.explored);
        (sight.fog.visible_vertices).clone_from(&sight.fog.explored_vertices);
    }
    // Two fogs take turns on the screen: each drawing has its own number.
    w.revision += 1;
    sight.fog.revision = w.revision;
    sight.fog.changed.clear();
    swap(sim, stash);
    sim.fog = sight.fog;
    sim.memory = sight.memory;
    sim.unveiled = w.explored && !w.fog;
    // Only in a network game: in one of one player the simulation reads
    // them, and they must be those of the recorded game.
    if m.network {
        sim.measure(m);
    }
}

/// The view moves to the kingdom now watched, unless it has someone where
/// the view is: a battle can be followed from one side and from the other.
pub(super) fn turn(world: &mut World) {
    let surface = world
        .query_filtered::<&Window, With<PrimaryWindow>>()
        .single(world)
        .map(Surface::of);
    let Ok(surface) = surface else {
        return;
    };
    let settings = world.resource::<MenuState>().current_settings().clone();
    let hud = hud_layout(surface, &settings);
    let mut view = *world.resource::<MapView>();
    let Some(scene) = &world.resource::<Loaded>().scene else {
        return;
    };
    let Some(sim) = &scene.mission.simulation else {
        return;
    };
    // By its own eyes: without fog, or with the whole map shown, everything
    // is in view.
    let at = [view.center.x / 32., -view.center.y / 32.].map(|v| v.round() as i32);
    if sim.fog.sources.iter().any(|&s| Fog::covers(s, at)) {
        return;
    }
    let started = |w: &Watching| w.homes.get(&scene.mission.player()).copied();
    let home = scene.mission.home();
    if let Some([x, y]) = home.or_else(|| scene.watching.as_ref().and_then(started)) {
        let to = Vec2::new(x as f32 * 32., -(y as f32) * 32.);
        super::mission::center_on(&mut view, surface, &hud, &settings, to);
        super::mission::clamp(&mut view, surface, &hud, &settings, scene.side);
        world.insert_resource(view);
    }
}

/// Run the replay for `dt` of real time.
pub fn step(world: &mut World, dt: Duration, focused: bool, weather: bool) {
    arrive(world);
    let travel = world.resource_mut::<MissionUi>().replay.take();
    let mut bar = None;
    // The windows of the scripts are part of the replay; the others stop it,
    // as they do a game.
    let hud = &world.resource::<MissionUi>().hud;
    let panel = hud.panel;
    let script = matches!(panel, Some(Panel::Story | Panel::Narration | Panel::Say));
    let runs = focused && hud.paused.is_none() && !hud.over && (panel.is_none() || script);
    let mut lines = Vec::new();
    let mut status = None;
    let mut closed = false;
    let mut turned = false;
    world.resource_scope(|world, game: Mut<Game>| {
        let mut loaded = world.resource_mut::<Loaded>();
        let Some(scene) = loaded.scene.as_mut() else {
            return;
        };
        let Some(mut w) = scene.watching.take() else {
            return;
        };
        if let Some(mut sim) = scene.mission.simulation.take()
            && let Some(mut stash) = w.stash.take()
        {
            swap(&mut sim, &mut stash);
            let viewer = scene.mission.viewer.take();
            let (before, modal) = (sim.ticks, sim.gameplay.script.modal);
            let to = match travel {
                Some(Travel::Stop) => {
                    w.pace = if w.pace == 0 { w.resume.max(1) } else { 0 };
                    None
                }
                Some(Travel::To(share)) => Some(w.playback.tick_at(share.into())),
                Some(Travel::Skip(seconds)) => {
                    // From where it is going, when it is on its way.
                    let from = w.seek.as_ref().map_or(sim.ticks, |s| s.to);
                    let by = w
                        .playback
                        .ticks_of(Duration::from_secs(seconds.unsigned_abs().into()));
                    Some(if seconds < 0 {
                        from.saturating_sub(by)
                    } else {
                        (from + by).min(w.playback.recording.meta.ticks)
                    })
                }
                Some(Travel::Explore(on)) => {
                    w.explored = on;
                    w.redraw = true;
                    None
                }
                Some(Travel::Fog(on)) => {
                    w.fog = on;
                    w.redraw = true;
                    None
                }
                None => None,
            };
            if let Some(to) = to {
                // The one before, if any, gives up.
                w.seek = None;
                w.seek = Some(Seek::new(to, &w.playback, &sim, scene, &game, weather));
            }
            let dt = if runs && w.seek.is_none() {
                retzar::gameplay::game_clock(dt.min(Duration::from_millis(100)))
                    .mul_f64(PACES[w.pace])
            } else {
                Duration::ZERO
            };
            let progress = if dt.is_zero() {
                Default::default()
            } else {
                w.playback.advance(
                    &mut sim,
                    &mut scene.mission,
                    &mut scene.grid,
                    &scene.library,
                    &game.gameplay,
                    dt,
                    weather,
                    FRAME,
                )
            };
            closed = modal && !sim.gameplay.script.modal;
            // The notices are those of the simulation's kingdom.
            if viewer.is_some_and(|v| v != scene.mission.player()) {
                sim.gameplay.notices.clear();
            }
            let others = std::mem::take(&mut sim.gameplay.others_notices);
            sim.gameplay
                .notices
                .extend(others.into_iter().filter(|o| Some(o.0) == viewer).map(|o| o.1));
            scene.mission.viewer = viewer;
            if sim.ticks != before || w.redraw {
                w.redraw = false;
                show(&mut w, &mut sim, &scene.mission, &mut stash);
            } else {
                swap(&mut sim, &mut stash);
            }
            turned = std::mem::take(&mut w.turned);
            if progress.strayed {
                lines.push(
                    t("La replica si allontana dalla partita registrata: la versione del gioco o la mappa sono cambiate")
                        .to_owned(),
                );
            }
            if progress.finished {
                lines.push(t("Fine della replica").to_owned());
            }
            let pace = match PACES[w.pace] {
                0. => t("in pausa").to_owned(),
                p => format!("×{p}"),
            };
            let whole = w.playback.recording.meta.ticks.max(1);
            let part = |tick: u64| (tick.min(whole) * 1000 / whole) as u16;
            let length = w.playback.recording.meta.length();
            status = Some(match &w.seek {
                Some(s) => {
                    let (from, at) = (s.at.load(Ordering::Relaxed), s.to.max(1));
                    fill("Salto nella replica… {} %", &[&(from.min(at) * 100 / at)])
                }
                None => fill(
                    "Replica {} / {} · {} · + e -: velocità · J, L: 30 secondi indietro o avanti · K: pausa · V: tutta la mappa",
                    &[&clock(sim.played()), &length, &pace],
                ),
            });
            bar = Some((
                part(sim.ticks),
                clock(sim.played()),
                length,
                w.pace == 0,
                w.seek.as_ref().map(|s| part(s.to)),
                [w.explored, w.fog],
            ));
            w.stash = Some(stash);
            scene.mission.simulation = Some(sim);
        }
        scene.watching = Some(w);
    });
    if turned {
        turn(world);
    }
    let now = world.resource::<Time>().elapsed_secs();
    let mut ui = world.resource_mut::<MissionUi>();
    let mut dirty = !lines.is_empty();
    for line in lines {
        super::mission::post(&mut ui, line, now);
    }
    // The recorded answer closes the window of a story or a message; a
    // conversation closes its own.
    if closed && matches!(ui.hud.panel, Some(Panel::Story | Panel::Narration)) {
        ui.hud.set_panel(None);
        dirty = true;
    }
    if let Some(text) = status {
        dirty |= ui.status.as_ref().is_none_or(|s| s.0 != text);
        ui.status = Some((text, now + 5.));
    }
    if let (Some((at, clock, length, stopped, seeking, [explored, fog])), Some(w)) = (bar, &mut ui.hud.watch) {
        let now = Watch {
            live: false,
            kingdoms: std::mem::take(&mut w.kingdoms),
            open: w.open,
            at,
            clock,
            length,
            stopped,
            seeking,
            explored,
            fog,
            ..Default::default()
        };
        // Only the kingdoms and the list are not made anew.
        dirty |= Watch {
            kingdoms: now.kingdoms.clone(),
            ..w.clone()
        } != now;
        *w = now;
    }
    if dirty {
        world.resource_mut::<MenuState>().dirty = true;
    }
}
