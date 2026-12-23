//! Replays in the window: the games on random maps and over the network
//! record themselves, and a replay
//! chosen on the load page runs here, at the pace of who watches it and with
//! the fog of who recorded it or none.
use super::{
    Game, MenuState, input,
    mission::MissionUi,
    net::{Stash, part, swap},
    scene::{Loaded, Scene},
};
use bevy::prelude::*;
use retzar::{
    hud::Panel,
    lang::{fill, t},
    replay::{Event, Meta, Playback, Recorder, Recording, clock},
    simulation::{Fog, Memory, NativeRng, Simulation, SpeedKey},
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
    /// The whole map shown: the fog and the memory of the kingdom, kept
    /// aside meanwhile.
    hidden: Option<(Fog, BTreeMap<usize, Memory>)>,
    /// The fog drawn changed by the key, not by the game.
    redraw: bool,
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
    let stash = part(&mut sim, &mut scene.mission, viewer);
    scene.mission.simulation = Some(sim);
    if meta.protocol != retzar::net::PROTOCOL || meta.version != env!("CARGO_PKG_VERSION") {
        let now = world.resource::<Time>().elapsed_secs();
        let line = fill("Replica registrata con ReTzar {}", &[&meta.version]);
        super::mission::post(&mut world.resource_mut::<MissionUi>(), line, now);
    }
    scene.watching = Some(Watching {
        playback: Playback::new(recording),
        stash: Some(stash),
        pace: NORMAL,
        hidden: None,
        redraw: false,
        revision: 0,
    });
}

/// The keys of a replay: those of the game's speed, or + and −, change its
/// pace; V shows the whole map and back.
pub fn keys(world: &mut World, speed: Option<SpeedKey>) {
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
    if reveal && let Some(sim) = m.simulation.as_mut() {
        match w.hidden.take() {
            Some((fog, memory)) => {
                sim.fog = fog;
                sim.memory = memory;
            }
            None => w.hidden = Some((sim.fog.clone(), sim.memory.clone())),
        }
        w.redraw = true;
    }
}

/// What the player sees after the simulation ran: the kingdom's fog, or the
/// whole map with the kingdom's kept up to date aside.
fn show(w: &mut Watching, sim: &mut Simulation, m: &MissionWorld) {
    if let Some((fog, memory)) = w.hidden.take() {
        sim.fog = fog;
        sim.memory = memory;
        sim.refresh_visibility(m, None);
        w.hidden = Some((sim.fog.clone(), std::mem::take(&mut sim.memory)));
        sim.fog.explore_all();
        sim.fog.visible.fill(true);
        sim.fog.visible_vertices.fill(true);
    } else {
        sim.refresh_visibility(m, None);
    }
    sim.fog.changed.clear();
    // Two fogs take turns on the screen: each drawing has its own number.
    w.revision += 1;
    sim.fog.revision = w.revision;
}

/// Run the replay for `dt` of real time.
pub fn step(world: &mut World, dt: Duration, focused: bool, weather: bool) {
    // The windows of the scripts are part of the replay; the others stop it,
    // as they do a game.
    let panel = world.resource::<MissionUi>().hud.panel;
    let script = matches!(panel, Some(Panel::Story | Panel::Narration | Panel::Say));
    let runs = focused && (panel.is_none() || script);
    let mut lines = Vec::new();
    let mut status = None;
    let mut closed = false;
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
                dt.min(Duration::from_millis(100)).mul_f64(PACES[w.pace])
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
            scene.mission.viewer = viewer;
            swap(&mut sim, &mut stash);
            if sim.ticks != before || w.redraw {
                w.redraw = false;
                show(&mut w, &mut sim, &scene.mission);
            }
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
                &[&clock(sim.ticks), &w.playback.recording.meta.length(), &pace],
            ));
            w.stash = Some(stash);
            scene.mission.simulation = Some(sim);
        }
        scene.watching = Some(w);
    });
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
