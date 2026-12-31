//! The fog of war on the screen: nothing of the others is drawn where the
//! player does not see, alive, falling or dead, in any frame.
use super::*;
use retzar::world::{FLAG_DYING, FLAG_INACTIVE, class};

/// A frame at 60 a second.
const FRAME: Duration = Duration::from_micros(16_667);

pub(super) fn game(root: &Path) -> App {
    let (mut app, _) = headless(root, (1280, 720).into());
    app.insert_resource(mission::StoryOnOpen(false));
    app.world_mut().resource_mut::<MenuState>().setup = Some(retzar::world::GameSetup {
        players: Some(3),
        human: Some(0),
        options: Some(retzar::world::GameRules {
            explored: true,
            ..Default::default()
        }),
        ..Default::default()
    });
    menu_ui::load_now(
        app.world_mut(),
        Selection::Random {
            side: 96,
            seed: 741,
        },
        None,
    )
    .unwrap();
    app.update();
    // Nobody orders anything but the test.
    with(&mut app, |sim, _, _, _| sim.gameplay.ai.players.clear());
    app
}

pub(super) fn with<T>(
    app: &mut App,
    f: impl FnOnce(
        &mut retzar::simulation::Simulation,
        &mut scene::Scene,
        &retzar::gameplay::Catalog,
        u8,
    ) -> T,
) -> T {
    app.world_mut().resource_scope(|world, game: Mut<Game>| {
        let mut loaded = world.resource_mut::<Loaded>();
        let scene = loaded.scene.as_mut().unwrap();
        let player = scene.mission.player();
        let mut sim = scene.mission.simulation.take().unwrap();
        let out = f(&mut sim, scene, &game.gameplay, player);
        scene.mission.simulation = Some(sim);
        out
    })
}

pub(super) fn spawn(app: &mut App, near: [u16; 2], class: usize, owner: u8) -> usize {
    with(app, |sim, scene, catalog, _| {
        for r in 0..14i32 {
            for (dx, dy) in (-r..=r).flat_map(|x| (-r..=r).map(move |y| (x, y))) {
                if dx.abs().max(dy.abs()) != r {
                    continue;
                }
                let at = [near[0] as i32 + dx, near[1] as i32 + dy];
                if at.iter().any(|&v| v < 1 || v >= scene.side as i32 - 1) {
                    continue;
                }
                let before = scene.mission.objects.len();
                let request = retzar::gameplay::Request {
                    order: "cheat".into(),
                    cell: Some(at.map(|v| v as u16)),
                    cheat: Some(retzar::gameplay::cheats::Cheat::Spawn {
                        class,
                        civ: 1,
                        owner,
                    }),
                    ..Default::default()
                };
                let made = retzar::gameplay::issue(
                    sim,
                    &mut scene.mission,
                    &scene.grid,
                    &scene.library,
                    catalog,
                    &request,
                );
                if made.is_ok() && scene.mission.objects.len() > before {
                    return before;
                }
            }
        }
        panic!("{class} not made")
    })
}

fn order(app: &mut App, who: &[usize], order: &str, cell: Option<[u16; 2]>, target: Option<usize>) {
    with(app, |sim, scene, catalog, _| {
        let request = retzar::gameplay::Request {
            order: order.into(),
            selected: who.to_vec(),
            cell,
            target,
            ..Default::default()
        };
        // On behalf of its kingdom, as the server's orders are.
        let owner = scene.mission.objects[who[0]].owner;
        let viewer = scene.mission.viewer.replace(owner);
        retzar::gameplay::issue(
            sim,
            &mut scene.mission,
            &scene.grid,
            &scene.library,
            catalog,
            &request,
        )
        .unwrap();
        scene.mission.viewer = viewer;
    });
}

/// What was seen of the others while the frames went by.
#[derive(Default, Debug)]
struct Seen {
    /// Frames in which an object was dying or dead under the fog.
    fallen: usize,
    /// Effects alive under the fog, all hidden.
    effects: usize,
    /// Frames each object was drawn.
    drawn: std::collections::HashMap<usize, usize>,
    /// Changes between drawn and hidden of each object.
    turns: std::collections::HashMap<usize, usize>,
    last: std::collections::HashMap<usize, bool>,
}

/// One frame, and what the screen shows in it against the fog of now.
fn look(app: &mut App, seen: &mut Seen) {
    app.world_mut().resource_mut::<Time>().advance_by(FRAME);
    app.update();
    let world = app.world_mut();
    let mut effects = world.query::<(Entity, &Transform, &Visibility)>();
    let loaded = world.resource::<Loaded>();
    let scene = loaded.scene.as_ref().unwrap();
    let m = &scene.mission;
    let sim = m.simulation.as_ref().unwrap();
    let player = m.player();
    let shown = |e: Entity| world.get::<Visibility>(e) != Some(&Visibility::Hidden);
    let mut now = std::collections::HashMap::new();
    for (v, &e) in scene.visuals.iter().zip(&scene.visual_entities) {
        let Some(o) = m.objects.get(v.object).filter(|o| o.owner != player) else {
            continue;
        };
        if !retzar::selection::unit(o) {
            continue;
        }
        // The cell it is drawn on: a step is taken in the grid at once, and
        // the picture is still on the cell it leaves.
        let offset = retzar::gameplay::motion_offset(sim, m, v.object);
        let cell = |n: u16, by: f32| ((n as f32 * 32. + by + 16.) / 32.).max(0.) as usize;
        let in_view = sim.fog.at(o.x as usize, o.y as usize).1
            || sim.fog.at(cell(o.x, offset[0]), cell(o.y, -offset[1])).1;
        *now.entry(v.object).or_insert(false) |= shown(e);
        assert!(
            in_view || !shown(e),
            "object {} ({}, flags {:x}) drawn in the fog at {},{} at tick {}",
            v.object,
            o.class_name(),
            o.flags,
            o.x,
            o.y,
            sim.ticks
        );
        if !in_view && o.flags & (FLAG_DYING | FLAG_INACTIVE) != 0 {
            seen.fallen += 1;
        }
    }
    for (i, drawn) in now {
        *seen.drawn.entry(i).or_default() += drawn as usize;
        if seen.last.insert(i, drawn).is_some_and(|was| was != drawn) {
            *seen.turns.entry(i).or_default() += 1;
        }
    }
    let own: std::collections::HashSet<Entity> = scene.entities.iter().copied().collect();
    for (e, t, v) in effects.iter(world) {
        // The depths of the missiles, impacts, spells and bolts.
        if own.contains(&e) || ![390.5, 395.].contains(&t.translation.z) {
            continue;
        }
        let (x, y) = (t.translation.x / 32., -t.translation.y / 32.);
        // Their pictures reach past the cell they belong to.
        let near = (-3..=3).any(|dx| {
            (-3..=3).any(|dy| {
                let (x, y) = (x as i32 + dx, y as i32 + dy);
                x >= 0 && y >= 0 && sim.fog.at(x as usize, y as usize).1
            })
        });
        if !near {
            seen.effects += 1;
            assert_eq!(*v, Visibility::Hidden, "an effect in the fog at {x},{y}");
        }
    }
}

/// A place far from everything the player sees.
fn dark(app: &mut App) -> [u16; 2] {
    with(app, |sim, scene, _, _| {
        let side = scene.side as i32;
        let mut best = ([0, 0], -1);
        for y in (8..side - 8).step_by(2) {
            for x in (8..side - 8).step_by(2) {
                let mut free = 0;
                for dy in -7..=7 {
                    for dx in -7..=7 {
                        let (cx, cy) = ((x + dx) as usize, (y + dy) as usize);
                        if sim.fog.at(cx, cy).1 {
                            free -= 1000;
                        }
                        let v = scene.grid.cells[cy * scene.side + cx];
                        let water = (v >> 4) & 7 == 0 && (v >> 7) & 7 == 0;
                        free += (v >> 11 == 0 && !water) as i32;
                    }
                }
                if free > best.1 {
                    best = ([x as u16, y as u16], free);
                }
            }
        }
        assert!(best.1 > 0);
        best.0
    })
}

#[test]
#[ignore = "Requires original assets; a battle in the fog without a window"]
fn a_battle_in_the_fog_shows_nothing_in_any_frame() {
    let root = test_root("fog-battle");
    let mut app = game(&root);
    let at = dark(&mut app);
    let mut one = Vec::new();
    let mut two = Vec::new();
    for k in 0..6 {
        let class = [3, 5, 17][k % 3];
        one.push(spawn(&mut app, [at[0] - 3, at[1]], class, 2));
        two.push(spawn(&mut app, [at[0] + 3, at[1]], class, 3));
    }
    order(&mut app, &one, "move", Some([at[0] + 3, at[1]]), None);
    order(&mut app, &two, "move", Some([at[0] - 3, at[1]]), None);
    let mut seen = Seen::default();
    for _ in 0..60 * 40 {
        look(&mut app, &mut seen);
    }
    assert!(seen.fallen > 0, "nobody fell: {seen:?}");
    assert!(seen.effects > 0, "no missile flew: {seen:?}");
    assert!(
        seen.drawn
            .iter()
            .all(|(i, &n)| !one.contains(i) && !two.contains(i) || n == 0)
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
#[ignore = "Requires original assets; units crossing the edge of the fog"]
fn units_come_out_of_the_fog_and_go_back_without_flickering() {
    let root = test_root("fog-edge");
    let mut app = game(&root);
    let at = dark(&mut app);
    // The player's scout stands still with its circle of light.
    let scout = with(&mut app, |_, _, _, player| player);
    let scout = spawn(&mut app, at, class::PEON, scout);
    let mut seen = Seen::default();
    for _ in 0..30 {
        look(&mut app, &mut seen);
    }
    let (at, from) = with(&mut app, |sim, scene, _, _| {
        let o = &scene.mission.objects[scout];
        let side = scene.side as i32;
        let from = [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (-1, 1),
            (1, -1),
            (-1, -1),
        ]
        .map(|(dx, dy)| [o.x as i32 + dx * 14, o.y as i32 + dy * 14])
        .into_iter()
        .find(|p| {
            p.iter().all(|v| (6..side - 6).contains(v))
                && (-5..=5).all(|dy| {
                    (-5..=5).all(|dx| !sim.fog.at((p[0] + dx) as usize, (p[1] + dy) as usize).1)
                })
        })
        .expect("a dark place by the light");
        ([o.x, o.y], from.map(|v| v as u16))
    });
    let enemy = spawn(&mut app, from, class::PEON, 2);
    for _ in 0..30 {
        look(&mut app, &mut seen);
    }
    assert_eq!(seen.drawn[&enemy], 0);
    order(
        &mut app,
        &[enemy],
        "move",
        Some([at[0] + 1, at[1] + 1]),
        None,
    );
    for _ in 0..60 * 25 {
        look(&mut app, &mut seen);
    }
    assert_eq!(seen.last[&enemy], true, "in view it is drawn: {seen:?}");
    assert_eq!(seen.turns[&enemy], 1, "it came out once: {seen:?}");
    // Its going away, and the player's own unit all along.
    order(&mut app, &[enemy], "move", Some(from), None);
    for _ in 0..60 * 25 {
        look(&mut app, &mut seen);
    }
    assert_eq!(seen.last[&enemy], false);
    assert_eq!(seen.turns[&enemy], 2, "it went back once: {seen:?}");
    // The one who fell in view is seen to fall; its scout's death too,
    // though the light goes with it.
    with(&mut app, |sim, scene, _, _| {
        assert!(sim.visible(&scene.mission.objects[scout]));
        scene.mission.objects[scout].flags |= FLAG_DYING;
        for v in &mut sim.fog.visible {
            *v = false;
        }
        assert!(sim.shown(&scene.mission, scout));
        scene.mission.objects[enemy].flags |= FLAG_DYING;
        assert!(!sim.shown(&scene.mission, enemy));
        sim.fog.visible.fill(true);
        assert!(sim.shown(&scene.mission, enemy));
    });
    let _ = std::fs::remove_dir_all(root);
}

/// Rubble of a building that fell out of sight is news the player does not
/// have: they go on seeing the building they remember, or nothing.
#[test]
#[ignore = "Requires original assets; a building that falls in the fog"]
fn rubble_waits_to_be_seen() {
    let root = test_root("fog-rubble");
    let mut app = game(&root);
    let at = dark(&mut app);
    let house = spawn(&mut app, at, 51, 2);
    let mut seen = Seen::default();
    for _ in 0..30 {
        look(&mut app, &mut seen);
    }
    let count = with(&mut app, |sim, scene, _, _| {
        // As the cheat panel removes and a siege razes: the ruin alone.
        let o = scene.mission.objects[house].clone();
        assert!(!sim.shown(&scene.mission, house), "{}", o.class_name());
        let mut rubble = o;
        rubble.class = class::DEBRIS;
        rubble.owner = 0;
        rubble.id = u32::MAX as _;
        let i = scene.mission.objects.len() - 1;
        sim.footprints.insert(rubble.id, [2, 2]);
        scene.mission.objects[i] = rubble;
        sim.look(&scene.mission, None);
        assert!(!sim.shown(&scene.mission, i), "unseen rubble");
        sim.fog.visible.fill(true);
        assert!(sim.shown(&scene.mission, i), "rubble in view");
        i
    });
    assert_eq!(count, house);
    let _ = std::fs::remove_dir_all(root);
}

/// The controls of a replay in the side panel: each player's button with
/// their civilization, the time, and what is explored and in the fog.
#[test]
#[ignore = "Requires original assets; a replay of eight players without a window"]
fn a_replay_is_watched_from_the_side_panel() {
    use retzar::hud::HudAction;
    let root = test_root("replay-side");
    for size in [(1920, 1080), (1280, 720)] {
        let (mut app, window) = headless(&root, size.into());
        app.insert_resource(mission::StoryOnOpen(false));
        app.world_mut().resource_mut::<MenuState>().setup = Some(retzar::world::GameSetup {
            players: Some(8),
            human: Some(0),
            options: Some(Default::default()),
            ..Default::default()
        });
        menu_ui::load_now(
            app.world_mut(),
            Selection::Random {
                side: 128,
                seed: 741,
            },
            None,
        )
        .unwrap();
        let mut run = |app: &mut App, frames: usize| {
            for _ in 0..frames {
                app.world_mut().resource_mut::<Time>().advance_by(FRAME * 3);
                app.update();
            }
        };
        run(&mut app, 600);
        let mut recording = {
            let loaded = app.world().resource::<Loaded>();
            let scene = loaded.scene.as_ref().unwrap();
            scene.recorder.as_ref().unwrap().saved().0
        };
        recording.meta.ticks = with(&mut app, |sim, _, _, _| sim.ticks);
        menu_ui::start_replay(app.world_mut(), recording).unwrap();
        for _ in 0..2000 {
            app.update();
            if replay::watching(app.world()) {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(replay::watching(app.world()));
        run(&mut app, 60);
        let shot = |app: &App, name: &str| {
            let Ok(to) = std::env::var("RETZAR_SHOTS") else {
                return;
            };
            let w = app.world();
            let (menu, game) = (w.resource::<MenuState>(), w.resource::<Game>());
            let scene = w.resource::<Loaded>().scene.as_ref().unwrap();
            let size = hud_layout(surface(app, window), &menu.settings).size;
            let (width, height) = (size.x as i32, size.y as i32);
            let panel = retzar::hud::PanelSide::from(menu.settings.layout);
            let b = hud::render(
                &game.skin,
                &game.classic,
                game.classic.background(width, height, panel, false),
                hud::HudView {
                    width,
                    height,
                    panel,
                    title: "",
                    description: "",
                    state: &w.resource::<MissionUi>().hud,
                    mission: &scene.mission,
                    library: &scene.library,
                    camera: [2048., -2048., 1.],
                    side: scene.side,
                    pixels: [size.x, size.y],
                    portraits: &scene.portraits,
                    messages: &[],
                    bulletins: Vec::new(),
                    status: "",
                    player_name: "",
                    selection: scene.selection_color,
                    map_text: 0,
                },
            );
            let mut out = format!(
                "P7\nWIDTH {}\nHEIGHT {}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n",
                b.width, b.height
            )
            .into_bytes();
            out.extend(&b.rgba);
            std::fs::write(format!("{to}/{name}-{height}.pam"), out).unwrap();
        };
        let click = |app: &mut App, action: HudAction| {
            let button = buttons::shown(app, window)
                .into_iter()
                .find(|b| b.action == action)
                .unwrap_or_else(|| panic!("no button for {action:?}"));
            let factor = hud_layout(
                surface(app, window),
                &app.world().resource::<MenuState>().settings,
            )
            .factor;
            let r = button.rect;
            let at = Vec2::new((r.x + r.w / 2) as f32, (r.y + r.h / 2) as f32) * factor;
            move_to(app, window, at);
            press(app, MouseButton::Left);
            app.update();
            release(app, MouseButton::Left);
            app.update();
            app.update();
        };
        // One button a player, with the list of the top bar still there.
        let kingdoms = with(&mut app, |_, scene, _, _| {
            scene
                .mission
                .active_kingdoms()
                .map(|(k, _)| k)
                .collect::<Vec<_>>()
        });
        assert_eq!(kingdoms.len(), 8);
        let shown = buttons::shown(&app, window);
        assert!(shown.iter().any(|b| b.action == HudAction::Viewers));
        for &k in &kingdoms {
            let ours: Vec<_> = (shown.iter())
                .filter(|b| b.action == HudAction::ViewAs(k))
                .collect();
            assert_eq!(ours.len(), 1, "player {k}");
            assert!(ours[0].rect.x < 150 || ours[0].rect.x > size.0 as i32 - 150);
        }
        shot(&app, "start");
        // Each player seen in turn, with the lit button theirs alone.
        for &k in kingdoms.iter().rev() {
            click(&mut app, HudAction::ViewAs(k));
            assert_eq!(with(&mut app, |_, _, _, player| player), k);
            let lit: Vec<_> = buttons::shown(&app, window)
                .into_iter()
                .filter(|b| b.active && matches!(b.action, HudAction::ViewAs(_)))
                .map(|b| b.action)
                .collect();
            assert_eq!(lit, [HudAction::ViewAs(k)]);
        }
        // What is explored and what is in view.
        let sight = |app: &mut App| {
            with(app, |sim, _, _, _| {
                let share = |v: &Vec<bool>| v.iter().filter(|&&x| x).count() * 100 / v.len();
                (share(&sim.fog.explored), share(&sim.fog.visible))
            })
        };
        let hash = |app: &mut App| with(app, |sim, _, _, _| sim.ticks);
        let own = sight(&mut app);
        assert!(own.0 < 60 && own.1 < 60, "{own:?}");
        click(&mut app, HudAction::ReplayStop);
        let still = hash(&mut app);
        click(&mut app, HudAction::ReplayExplore(true));
        assert_eq!(sight(&mut app), (100, own.1), "explored, in the fog");
        shot(&app, "explored");
        click(&mut app, HudAction::ReplayFog(false));
        assert_eq!(sight(&mut app), (100, 100), "all in view");
        click(&mut app, HudAction::ReplayExplore(false));
        assert_eq!(sight(&mut app), (own.0, own.0), "no fog where explored");
        click(&mut app, HudAction::ReplayFog(true));
        assert_eq!(sight(&mut app), own, "as at the start");
        run(&mut app, 20);
        assert_eq!(hash(&mut app), still, "it stands still");
        click(&mut app, HudAction::ReplayStop);
        run(&mut app, 20);
        assert!(hash(&mut app) > still, "it goes on");
        // Back to the start, and on again.
        let arrive = |app: &mut App| {
            for _ in 0..4000 {
                app.update();
                let w = app.world().resource::<MissionUi>().hud.watch.clone();
                if w.is_some_and(|w| w.seeking.is_none()) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            panic!("the jump never ended");
        };
        click(&mut app, HudAction::ReplayExplore(true));
        let before = hash(&mut app);
        click(&mut app, HudAction::ReplaySkip(-30));
        arrive(&mut app);
        assert!(hash(&mut app) < before, "back");
        assert_eq!(sight(&mut app).0, 100, "the choices outlive a jump");
        click(&mut app, HudAction::ReplaySkip(30));
        arrive(&mut app);
        assert!(hash(&mut app) >= before, "forward");
        // Nothing strayed from the recorded game.
        let said = format!("{:?}", app.world().resource::<MissionUi>().messages);
        assert!(
            !said.contains("si allontana") && !said.contains("aleja"),
            "{said}"
        );
    }
    let _ = std::fs::remove_dir_all(root);
}
