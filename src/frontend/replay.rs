//! Replays in the window: the games on random maps and over the network
//! record themselves, and a replay chosen on the load page runs here, at the
//! pace of who watches it and with the fog of the player they choose, or
//! none.
use super::{
    Game, MapView, MenuState, input,
    mission::MissionUi,
    net::{Stash, part, swap},
    scene::{Loaded, Scene},
    view::{Surface, hud_layout},
};
use bevy::{prelude::*, window::PrimaryWindow};
use retzar::{
    hud::{Panel, Watch},
    lang::{fill, t},
    replay::{Event, Meta, Playback, Recorder, Recording, clock},
    simulation::{Fog, NativeRng, Simulation, SpeedKey},
    world::{GameSetup, MissionWorld},
};
use std::{collections::BTreeMap, time::Duration};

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
    /// The whole map shown.
    whole: bool,
    /// What is drawn changed by who watches, not by the game.
    redraw: bool,
    /// The kingdom changed: the view goes to it if it does not see the
    /// place shown.
    turned: bool,
    revision: u64,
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
    if menu.editing || !Meta::kept(&scene.selection, scene.mission.network) {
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
    let playback = Playback::new(recording, &mut sim, &mut scene.mission);
    let stash = part(&mut sim, &mut scene.mission, Some(recorder));
    world.resource_mut::<MissionUi>().hud.watch = Some(Watch {
        kingdoms,
        open: false,
    });
    scene.mission.simulation = Some(sim);
    scene.watching = Some(Watching {
        playback,
        stash: Some(stash),
        pace: NORMAL,
        recorder,
        homes,
        whole: false,
        redraw: false,
        turned: false,
        revision: 0,
    });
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
    if reveal {
        w.whole = !w.whole;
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
    if w.whole {
        sight.memory.clear();
        sight.fog.explore_all();
        sight.fog.visible.fill(true);
        sight.fog.visible_vertices.fill(true);
    }
    // Two fogs take turns on the screen: each drawing has its own number.
    w.revision += 1;
    sight.fog.revision = w.revision;
    sight.fog.changed.clear();
    swap(sim, stash);
    sim.fog = sight.fog;
    sim.memory = sight.memory;
    // Only in a network game: in one of one player the simulation reads
    // them, and they must be those of the recorded game.
    if m.network {
        sim.measure(m);
    }
}

/// The view moves to the kingdom now watched, unless it has someone where
/// the view is: a battle can be followed from one side and from the other.
fn turn(world: &mut World) {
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
    // The windows of the scripts are part of the replay; the others stop it,
    // as they do a game.
    let hud = &world.resource::<MissionUi>().hud;
    let panel = hud.panel;
    let script = matches!(panel, Some(Panel::Story | Panel::Narration | Panel::Say));
    let runs = focused && hud.paused.is_none() && (panel.is_none() || script);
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
            let dt = if runs {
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
            status = Some(fill(
                "Replica {} / {} · {} · + e -: velocità · V: tutta la mappa",
                &[&clock(sim.played()), &w.playback.recording.meta.length(), &pace],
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
    if dirty {
        world.resource_mut::<MenuState>().dirty = true;
    }
}
