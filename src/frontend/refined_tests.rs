//! The minimap that never stops, the marks of the mines, Ctrl on a peasant,
//! the click on a site, and the game that stands still behind its last
//! window: as the player meets them, with the mouse and frame by frame.
use super::fog_tests::{game, spawn, with};
use super::*;
use retzar::gameplay::Intent;
use retzar::world::{FLAG_CONSTRUCTION, FLAG_INACTIVE, class};
use std::time::Duration;

const STEP: Duration = Duration::from_millis(50);

fn run(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.world_mut().resource_mut::<Time>().advance_by(STEP);
        app.update();
    }
}
/// What the minimap shows on the screen.
fn minimap(app: &App) -> Vec<u8> {
    let w = app.world();
    let sprite = w.get::<Sprite>(w.resource::<UiEntities>().minimap).unwrap();
    let image = w.resource::<Assets<Image>>().get(&sprite.image).unwrap();
    image.data.clone().unwrap()
}
fn window_of(app: &mut App) -> Entity {
    let world = app.world_mut();
    let mut q = world.query_filtered::<Entity, With<PrimaryWindow>>();
    q.single(world).unwrap()
}
fn selected(app: &App) -> Vec<usize> {
    app.world().resource::<MissionUi>().hud.selected.clone()
}
/// A real click on the middle of a cell, with the view over it.
fn click_cell(app: &mut App, [x, y]: [u16; 2], ctrl: bool) {
    let window = window_of(app);
    let at = Vec2::new(x as f32 * 32. + 16., -(y as f32) * 32. - 16.);
    app.world_mut().insert_resource(MapView {
        center: at,
        scale: 0.5,
        frame: Default::default(),
    });
    app.update();
    let s = surface(app, window);
    let center = app.world().resource::<MapView>().center;
    let p = s.physical / s.dpi / 2. + Vec2::new(at.x - center.x, center.y - at.y) / 0.5;
    move_to(app, window, p);
    let key = |app: &mut App, on: bool| {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        if on {
            keys.press(KeyCode::ControlLeft);
        } else {
            keys.release(KeyCode::ControlLeft);
        }
    };
    key(app, ctrl);
    press(app, MouseButton::Left);
    app.update();
    release(app, MouseButton::Left);
    app.update();
    key(app, false);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .clear();
    // The next click is not a double one.
    app.world_mut().resource_mut::<MissionUi>().last_click = None;
}

/// With the whole map in view the fog does not change, and the minimap goes
/// on with the units: every second of a long game, without touching
/// anything. It is not drawn again when the game stands still.
#[test]
#[ignore = "Requires original assets; the minimap of a long game without a window"]
fn the_minimap_goes_on_with_the_whole_map_in_view() {
    let root = test_root("refined-minimap");
    let mut app = game(&root);
    let scout = with(&mut app, |sim, scene, _, _| {
        scene.mission.game_rules.no_fog = true;
        sim.fog.explore_all();
        (scene.mission.objects.iter())
            .position(|o| o.class == class::PEON && o.owner == 2)
            .unwrap()
    });
    run(&mut app, 5);
    let (mut last, mut frozen, mut longest) = (minimap(&app), 0, 0);
    let mut changes = 0;
    for second in 0..240 {
        // It walks up and down the map.
        if second % 30 == 0 {
            with(&mut app, |sim, scene, _, _| {
                // To its castle and to the next kingdom's.
                let k = if second % 60 == 0 { 3 } else { 2 };
                let to = (scene.mission.objects.iter())
                    .find(|o| o.owner == k && o.class == class::CASTLE)
                    .map(|o| [o.x - 2, o.y])
                    .unwrap();
                let a = &mut sim.gameplay.actors[scout];
                a.intent = Some(Intent::Move(to));
                a.queued.clear();
            });
        }
        run(&mut app, 20);
        let now = minimap(&app);
        if now == last {
            frozen += 1;
        } else {
            (frozen, changes) = (0, changes + 1);
        }
        longest = longest.max(frozen);
        last = now;
    }
    println!("{changes} of 240 seconds changed it, {longest} s the longest without");
    assert!(changes > 60 && longest < 30, "{changes} {longest}");
    // One that falls leaves it at once, and one that comes is there.
    let before = minimap(&app);
    with(&mut app, |_, scene, _, _| {
        for o in &mut scene.mission.objects {
            if o.owner == 2 {
                o.flags |= FLAG_INACTIVE;
            }
        }
    });
    run(&mut app, 20);
    assert_ne!(minimap(&app), before);
    let _ = std::fs::remove_dir_all(root);
}

/// The marks of the mines at every size of the minimap: in the middle of the
/// mine, wider than any other, gold and grey, and none of a spent one.
#[test]
#[ignore = "Requires original assets; headless minimap rendering"]
fn the_mines_stand_out_on_every_minimap() {
    let root = test_root("refined-mines");
    let mut app = game(&root);
    let palette = app.world().resource::<Game>().classic.minimap_colors;
    with(&mut app, |sim, scene, _, _| {
        sim.fog.explore_all();
        sim.fog.visible.fill(true);
        sim.fog.visible_vertices.fill(true);
        let mines: Vec<usize> = (0..scene.mission.objects.len())
            .filter(|&i| {
                matches!(
                    scene.mission.objects[i].class,
                    class::RES_GOLD | class::RES_STONE
                )
            })
            .collect();
        assert!(mines.len() >= 6, "{}", mines.len());
        scene.mission.simulation = Some(sim.clone());
        for size in [128u32, 160, 192, 256] {
            let b = mission::minimap_image(scene, &palette, &[], size);
            // In the texture's own pixels: it is drawn at a logical size and
            // grown to the asked one.
            let count = |c: [u8; 4]| {
                (b.rgba.chunks_exact(4)).filter(|p| p[..3] == c[..3]).count()
            };
            for (kind, color) in [
                (class::RES_GOLD, mission::GOLD_DOT),
                (class::RES_STONE, mission::STONE_DOT),
            ] {
                let n = (mines.iter())
                    .filter(|&&i| scene.mission.objects[i].class == kind)
                    .count();
                let seen = count(color);
                println!("{size}: {n} mines of {kind}, {seen} pixels, {} wide", b.width);
                // At least half of them clear of the others' marks.
                assert!(n == 0 || seen >= 11 * n / 2, "{size} {kind}: {seen} of {n}");
            }
        }
        // A spent mine is not marked.
        let one = mines[0];
        let color = if scene.mission.objects[one].class == class::RES_GOLD {
            mission::GOLD_DOT
        } else {
            mission::STONE_DOT
        };
        let kept = scene.mission.objects[one].clone();
        scene.mission.objects = vec![kept];
        let drawn = |scene: &scene::Scene| {
            let b = mission::minimap_image(scene, &palette, &[], 128);
            (b.rgba.chunks_exact(4)).filter(|p| p[..3] == color[..3]).count()
        };
        scene.mission.simulation = None;
        assert!(drawn(scene) >= 13, "{}", drawn(scene));
        assert_eq!(mission::minimap_marker(&scene.mission.objects[0]), mission::MINE_DOT);
    });
    let _ = std::fs::remove_dir_all(root);
}

/// Ctrl and a click on a peasant takes those of its trade: every trade is
/// asked for in turn, with all of them side by side.
#[test]
#[ignore = "Requires original assets; clicks without a window"]
fn ctrl_and_a_click_takes_one_trade_of_the_peasants() {
    let root = test_root("refined-trades");
    let mut app = game(&root);
    let me = with(&mut app, |_, _, _, player| player);
    let home = with(&mut app, |_, scene, _, player| {
        let castle = (scene.mission.objects.iter())
            .find(|o| o.owner == player && o.class == class::CASTLE)
            .unwrap();
        [castle.x + 2, castle.y + 8]
    });
    let cow = spawn(&mut app, [home[0] + 9, home[1]], class::COW, me);
    let field = spawn(&mut app, [home[0] - 9, home[1] + 4], class::FIELD, me);
    let house = spawn(&mut app, [home[0], home[1] + 9], class::HOUSE, me);
    let (gold, stone, tree) = with(&mut app, |_, scene, _, _| {
        let find = |c| (scene.mission.objects.iter()).position(|o| o.class == c).unwrap();
        let tree = (0..scene.grid.cells.len())
            .find(|&n| scene.grid.cells[n] >> 11 > scene.library.trunks as u16)
            .unwrap();
        (find(class::RES_GOLD), find(class::RES_STONE), tree)
    });
    let side = with(&mut app, |_, scene, _, _| scene.side);
    let works = [
        ("cows", Intent::Harvest(cow)),
        ("fields", Intent::Harvest(field)),
        ("gold", Intent::Harvest(gold)),
        ("stone", Intent::Harvest(stone)),
        ("wood", Intent::Chop([(tree % side) as u16, (tree / side) as u16])),
        ("building", Intent::Repair(house)),
        ("exploring", Intent::Explore([5, 5])),
    ];
    let mut bands: Vec<Vec<usize>> = Vec::new();
    for _ in &works {
        bands.push(Vec::new());
    }
    for _ in 0..2 {
        for band in &mut bands {
            band.push(spawn(&mut app, home, class::PEON, me));
        }
    }
    let idle = spawn(&mut app, home, class::PEON, me);
    // All in one place, each at its work, with the game standing still.
    let work = |app: &mut App| {
        with(app, |sim, _, _, _| {
            for ((_, intent), band) in works.iter().zip(&bands) {
                for &i in band {
                    sim.gameplay.actors[i].intent = Some(intent.clone());
                }
            }
        });
    };
    app.update();
    for ((name, _), band) in works.iter().zip(&bands) {
        work(&mut app);
        let at = with(&mut app, |_, scene, _, _| {
            let o = &scene.mission.objects[band[0]];
            [o.x, o.y]
        });
        click_cell(&mut app, at, false);
        assert_eq!(selected(&app), [band[0]], "{name}: a plain click takes one");
        work(&mut app);
        click_cell(&mut app, at, true);
        let mut got = selected(&app);
        got.sort_unstable();
        assert_eq!(&got, band, "{name}");
    }
    let _ = idle;
    let _ = std::fs::remove_dir_all(root);
}

/// A site with nobody near is taken by a click on any of its cells and says
/// that it is being built; the enemy's in the dark is not.
#[test]
#[ignore = "Requires original assets; clicks without a window"]
fn a_site_is_selected_by_a_click_and_the_enemys_is_not() {
    let root = test_root("refined-site");
    let mut app = game(&root);
    let me = with(&mut app, |_, _, _, player| player);
    for (class, owner) in [
        (class::HOUSE, 2),
        (class::HOUSE, me),
        (class::TOWER_WOOD, me),
        (class::BARRACK, me),
        (class::TAVERN, me),
    ] {
        let far = with(&mut app, |sim, scene, _, _| {
            let side = scene.side as i32;
            (4..side - 8)
                .flat_map(|y| (4..side - 8).map(move |x| [x, y]))
                .find(|&[x, y]| {
                    (-1..6).all(|dy| {
                        (-1..6).all(|dx| {
                            let (cx, cy) = ((x + dx) as usize, (y + dy) as usize);
                            let v = scene.grid.cells[cy * scene.side + cx];
                            !sim.fog.at(cx, cy).1
                                && v >> 11 == 0
                                && !((v >> 4) & 7 == 0 && (v >> 7) & 7 == 0)
                                && !(scene.mission.objects.iter()).any(|o| {
                                    [o.x as usize, o.y as usize] == [cx, cy]
                                })
                        })
                    })
                })
                .unwrap()
                .map(|v| v as u16)
        });
        let site = spawn(&mut app, far, class, owner);
        with(&mut app, |_, scene, _, _| {
            let o = &mut scene.mission.objects[site];
            o.flags |= FLAG_CONSTRUCTION;
            o.health = o.max_health / 4;
        });
        run(&mut app, 20);
        let (at, size) = with(&mut app, |sim, scene, _, _| {
            let o = &scene.mission.objects[site];
            ([o.x, o.y], sim.objects[site].size.unwrap())
        });
        let cells: Vec<[u16; 2]> = (0..size[1] as u16)
            .flat_map(|dy| (0..size[0] as u16).map(move |dx| [at[0] + dx, at[1] + dy]))
            .collect();
        let mut taken = 0;
        for &cell in &cells {
            app.world_mut().resource_mut::<MissionUi>().hud.selected.clear();
            click_cell(&mut app, cell, false);
            taken += (selected(&app) == [site]) as usize;
        }
        println!("class {class} of {owner}: {taken} of {} cells", cells.len());
        if owner == me {
            // The pictures of some buildings leave a corner free, as when
            // they are finished.
            let done = with(&mut app, |_, scene, _, _| {
                scene.mission.objects[site].flags & FLAG_CONSTRUCTION == 0
            });
            assert!(!done);
            assert!(2 * taken >= cells.len(), "class {class}: {taken}");
        } else {
            assert_eq!(taken, 0);
        }
        with(&mut app, |_, scene, _, _| {
            scene.mission.objects[site].flags |= FLAG_INACTIVE;
        });
        run(&mut app, 5);
    }
    let _ = std::fs::remove_dir_all(root);
}

/// Won or lost, the game stands still with its window and without it: the
/// ticks, the animations and the script. It is not a pause, and one that is
/// not over goes on after closing a window.
#[test]
#[ignore = "Requires original assets; the end of a game without a window"]
fn hiding_the_last_window_does_not_start_the_game_again() {
    use retzar::hud::Panel;
    for won in [true, false] {
        let root = test_root("refined-end");
        let mut app = game(&root);
        let ticks = |app: &mut App| with(app, |sim, _, _, _| sim.ticks);
        let state = |app: &mut App| {
            with(app, |sim, scene, _, _| {
                retzar::gameplay::fingerprint(sim, &scene.mission)
            })
        };
        run(&mut app, 40);
        // An ordinary window stops it, and closing it lets it go on.
        let panel = |app: &mut App, p: Option<Panel>| {
            app.world_mut().resource_mut::<MissionUi>().hud.set_panel(p);
            app.update();
        };
        panel(&mut app, Some(Panel::Diplomacy));
        let stopped = ticks(&mut app);
        run(&mut app, 20);
        assert_eq!(ticks(&mut app), stopped);
        panel(&mut app, None);
        run(&mut app, 20);
        assert!(ticks(&mut app) > stopped);
        with(&mut app, |sim, scene, _, player| {
            if won {
                for o in &mut scene.mission.objects {
                    if o.owner != player && (1..=8).contains(&o.owner) {
                        o.flags |= FLAG_INACTIVE;
                    }
                }
                sim.gameplay.script.end_due = true;
            } else {
                retzar::gameplay::resign(sim, &scene.mission, player);
            }
        });
        let mut shown = None;
        for _ in 0..400 {
            run(&mut app, 1);
            let ui = app.world().resource::<MissionUi>();
            if ui.ended {
                shown = Some(app.world().resource::<MenuState>().screen);
                break;
            }
        }
        println!("won {won}: {shown:?}");
        assert_eq!(shown, Some(retzar::menu::Screen::End));
        let (at, before) = (ticks(&mut app), state(&mut app));
        run(&mut app, 40);
        assert_eq!((ticks(&mut app), state(&mut app)), (at, before));
        // Hidden, as its button does.
        app.world_mut()
            .resource_mut::<NextState<Mode>>()
            .set(Mode::Mission);
        run(&mut app, 200);
        assert_eq!((ticks(&mut app), state(&mut app)), (at, before), "won {won}");
        let ui = app.world().resource::<MissionUi>();
        assert!(ui.hud.panel.is_none() && ui.hud.paused.is_none());
        assert!(ui.hud.over && ui.hud.still());
        let _ = std::fs::remove_dir_all(root);
    }
}
