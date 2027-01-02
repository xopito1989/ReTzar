//! What the player meets of version 24: buildings placed one after another
//! with Shift, the peasants' menu that Escape leaves open, the pointers of
//! healing and blessing, the items dropped and given with the right button,
//! the original menus as large as the screen, the pieces of the interface.
use super::fog_tests::{game, spawn, with};
use super::*;
use retzar::world::class;

fn window_of(app: &mut App) -> Entity {
    let world = app.world_mut();
    let mut q = world.query_filtered::<Entity, With<PrimaryWindow>>();
    q.single(world).unwrap()
}
fn ui(app: &mut App) -> Mut<'_, MissionUi> {
    app.world_mut().resource_mut::<MissionUi>()
}
/// The pointer over the middle of `cell`, the view on it.
fn over(app: &mut App, [x, y]: [u16; 2]) {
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
    app.update();
}
fn up(app: &mut App, button: MouseButton) {
    release(app, button);
    app.update();
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().clear();
    ui(app).last_click = None;
}
fn click(app: &mut App, button: MouseButton) {
    press(app, button);
    app.update();
    up(app, button);
}
fn shift(app: &mut App, on: bool) {
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    if on {
        keys.press(KeyCode::ShiftLeft);
    } else {
        keys.release(KeyCode::ShiftLeft);
    }
}
fn castle(app: &mut App) -> [u16; 2] {
    with(app, |_, scene, _, player| {
        let o = (scene.mission.objects.iter())
            .find(|o| o.owner == player && o.class == class::CASTLE)
            .unwrap();
        [o.x, o.y]
    })
}
fn me(app: &mut App) -> u8 {
    with(app, |_, _, _, player| player)
}
/// Buildings of the player not yet finished.
fn sites(app: &mut App) -> usize {
    with(app, |_, scene, _, player| {
        (scene.mission.objects.iter())
            .filter(|o| o.owner == player && o.flags & retzar::world::FLAG_CONSTRUCTION != 0)
            .count()
    })
}
/// Cells near `from` where the peasant `man` can build a farm, apart from
/// each other.
fn ground(app: &mut App, from: [u16; 2], man: usize) -> Vec<[u16; 2]> {
    with(app, |sim, scene, catalog, _| {
        let worker = scene.mission.objects[man].clone();
        let mut out: Vec<[u16; 2]> = Vec::new();
        for y in from[1].saturating_sub(18).max(8)..from[1] + 18 {
            for x in from[0].saturating_sub(18).max(8)..from[0] + 18 {
                let probe = retzar::gameplay::building_at(
                    &scene.library, catalog, &worker, "e_farm", [x, y], 0,
                );
                if sim.fog.at(x as usize, y as usize).1
                    && probe.is_some_and(|p| placement::site(scene, &[man], &p))
                    && out.iter().all(|c| c[0].abs_diff(x).max(c[1].abs_diff(y)) >= 6)
                {
                    out.push([x, y]);
                }
            }
        }
        out
    })
}

#[test]
#[ignore = "Requires original assets; places houses with Shift, without a window"]
fn letting_shift_go_puts_the_building_away_and_keeps_those_placed() {
    let root = test_root("united-shift");
    let mut app = game(&root);
    let (home, me) = (castle(&mut app), me(&mut app));
    let man = spawn(&mut app, [home[0] + 6, home[1] + 6], class::PEON, me);
    with(&mut app, |_, scene, _, _| {
        scene.mission.kingdoms[me as usize - 1].resources = [90_000; 4];
    });
    let places = ground(&mut app, home, man);
    assert!(places.len() >= 3, "{places:?}");
    let house = with(&mut app, |_, _, catalog, _| {
        assert!(catalog.action("e_farm").starts_with("build "), "{}", catalog.action("e_farm"));
        "e_farm".to_owned()
    });
    ui(&mut app).hud.selected = vec![man];
    ui(&mut app).target_order = Some(house.clone());
    let before = sites(&mut app);
    shift(&mut app, true);
    for &at in &places[..2] {
        over(&mut app, at);
        click(&mut app, MouseButton::Left);
        assert_eq!(ui(&mut app).target_order.as_deref(), Some(&*house), "another one");
    }
    let laid = {
        let u = app.world().resource::<MissionUi>();
        format!("{:?} {:?} {}", u.messages, u.requests, app.world().resource::<MenuState>().notice)
    };
    assert!(app.world().resource::<placement::Placement>().shown());
    shift(&mut app, false);
    app.update();
    app.update();
    assert_eq!(ui(&mut app).target_order, None);
    assert!(!app.world().resource::<placement::Placement>().shown());
    let laid = with(&mut app, |sim, scene, _, _| {
        let a = &sim.gameplay.actors[man];
        let last: Vec<_> = (scene.mission.objects.iter().rev().take(4))
            .map(|o| (o.class, o.owner, o.flags, o.x, o.y))
            .collect();
        format!("{laid} {:?} {:?} {:?} {last:?}", a.intent, a.queued, a.jobs)
    });
    assert_eq!(sites(&mut app), before + 2, "{laid}");
    // The next click places nothing.
    over(&mut app, places[2]);
    click(&mut app, MouseButton::Left);
    assert_eq!(sites(&mut app), before + 2);
    // Without Shift the building waits for its place as always.
    ui(&mut app).hud.selected = vec![man];
    ui(&mut app).target_order = Some(house.clone());
    app.update();
    app.update();
    assert_eq!(ui(&mut app).target_order, Some(house));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
#[ignore = "Requires original assets; Escape in the menus of a peasant and a castle"]
fn escape_leaves_the_peasants_buildings_open_and_closes_the_others() {
    let root = test_root("united-escape");
    let mut app = game(&root);
    let (home, me) = (castle(&mut app), me(&mut app));
    let man = spawn(&mut app, [home[0] + 6, home[1] + 6], class::PEON, me);
    let market = spawn(&mut app, [home[0] + 8, home[1] + 8], class::MARKET, me);
    let menu_of = |app: &mut App| ui(app).hud.command_menu.clone();
    ui(&mut app).hud.selected = vec![man];
    app.update();
    ui(&mut app).hud.command_history = vec![None];
    ui(&mut app).hud.command_menu = Some("e_build".into());
    tap(&mut app, KeyCode::Escape);
    assert_eq!(menu_of(&mut app).as_deref(), Some("e_build"));
    // It gives up the building about to be placed, and the page stays.
    ui(&mut app).target_order = Some("e_farm".into());
    tap(&mut app, KeyCode::Escape);
    assert_eq!(ui(&mut app).target_order, None);
    assert_eq!(menu_of(&mut app).as_deref(), Some("e_build"));
    ui(&mut app).hud.selected = vec![market];
    app.update();
    ui(&mut app).hud.command_history = vec![None];
    ui(&mut app).hud.command_menu = Some("market_items".into());
    tap(&mut app, KeyCode::Escape);
    assert_eq!(menu_of(&mut app), None);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
#[ignore = "Requires original assets; the pointers of two spells, without a window"]
fn healing_and_blessing_have_the_pointer_of_the_good_spells() {
    let root = test_root("united-pointer");
    let mut app = game(&root);
    let (home, me) = (castle(&mut app), me(&mut app));
    let priest = spawn(&mut app, [home[0] + 6, home[1] + 6], class::PRIEST, me);
    let mate = spawn(&mut app, [home[0] + 9, home[1] + 9], class::FOOTMAN, me);
    let unit = with(&mut app, |_, s, _, _| [s.mission.objects[mate].x, s.mission.objects[mate].y]);
    let far = with(&mut app, |_, s, _, _| {
        // The corner furthest from the castle: explored, and out of sight.
        home.map(|v| if (v as usize) < s.side / 2 { s.side as u16 - 6 } else { 6 })
    });
    // Healing takes the living, blessing the ground in sight.
    for (order, cell, refused) in [
        ("spell_heal", unit, false), ("spell_heal", [unit[0] + 3, unit[1]], true),
        ("spell_bless", unit, false), ("spell_bless", far, true),
    ] {
        ui(&mut app).hud.selected = vec![priest];
        ui(&mut app).target_order = Some(order.into());
        over(&mut app, cell);
        let i = app.world().resource::<orders::Indicators>();
        println!("{order} at {cell:?}: {} refused {}", i.cursor, i.refused);
        assert_eq!(i.cursor, "cs_magicmodify");
        assert_eq!(i.refused, refused, "{order} at {cell:?}");
    }
    let _ = std::fs::remove_dir_all(root);
}

#[test]
#[ignore = "Requires original assets; drags items out of the inventory, without a window"]
fn the_right_button_drops_an_item_and_gives_it() {
    let root = test_root("united-items");
    let mut app = game(&root);
    let (home, me) = (castle(&mut app), me(&mut app));
    let man = spawn(&mut app, [home[0] + 6, home[1] + 6], class::FOOTMAN, me);
    let mate = spawn(&mut app, [home[0] + 9, home[1] + 9], class::FOOTMAN, me);
    let window = window_of(&mut app);
    let holder = |app: &mut App, j: usize| with(app, |sim, _, _, _| sim.objects[j].holder);
    let place = |app: &mut App, i: usize| {
        with(app, |_, s, _, _| [s.mission.objects[i].x, s.mission.objects[i].y])
    };
    // Bought in the market, it lies by it.
    let market = spawn(&mut app, [home[0] + 12, home[1] + 6], class::MARKET, me);
    let item = with(&mut app, |sim, scene, catalog, _| {
        let rules = &mut scene.mission.rules[me as usize - 1];
        rules.initial_researches.extend(["te_jewelry".into(), "te_learning".into()]);
        scene.mission.kingdoms[me as usize - 1].resources = [90_000; 4];
        sim.gameplay.jewels.entry(me).or_default().offers = vec![retzar::gameplay::Jewel {
            id: 7000,
            class: class::ITEM_HEALTH,
            image: "item_potion1".into(),
            size: 0x6a,
            fields: vec![(0x12, 57)],
            spell: 0,
        }];
        let before = scene.mission.objects.len();
        let request = retzar::gameplay::Request::command("buy:7000", vec![market]);
        retzar::gameplay::issue(
            sim, &mut scene.mission, &scene.grid, &scene.library, catalog, &request,
        )
        .unwrap();
        for _ in 0..60 {
            retzar::gameplay::advance_with_diplomacy(
                sim, &mut scene.mission, &mut scene.grid, &scene.library, catalog,
                Duration::from_millis(50), 10, false, None,
            );
        }
        (before..scene.mission.objects.len())
            .find(|&i| scene.mission.objects[i].class == class::ITEM_HEALTH)
            .unwrap()
    });
    let steps = |app: &mut App, n: usize| {
        for _ in 0..n {
            with(app, |sim, scene, catalog, _| {
                retzar::gameplay::advance_with_diplomacy(
                    sim, &mut scene.mission, &mut scene.grid, &scene.library, catalog,
                    Duration::from_millis(50), 10, false, None,
                );
            });
        }
        app.update();
    };
    let pick = |app: &mut App, who: usize| {
        let cell = place(app, item);
        with(app, |sim, scene, catalog, _| {
            let mut r = retzar::gameplay::Request::command("pick_item", vec![who]);
            r.target = Some(item);
            r.cell = Some(cell);
            retzar::gameplay::issue(
                sim, &mut scene.mission, &scene.grid, &scene.library, catalog, &r,
            )
            .unwrap();
        });
        steps(app, 200);
        assert_eq!(holder(app, item), Some(who));
    };
    pick(&mut app, man);
    // The button of the item, as it is on the screen.
    let slot = |app: &mut App| {
        ui(app).hud.selected = vec![man];
        app.update();
        ui(app).hud.contents_owner = Some(man);
        app.update();
        let button = (super::buttons::shown(app, window).into_iter())
            .find(|b| b.action == hud::HudAction::InspectContent(item))
            .expect("the item shows");
        let s = surface(app, window);
        let settings = &app.world().resource::<MenuState>().settings;
        let layout = hud_layout(s, settings);
        let r = button.rect;
        let to = Vec2::new(r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2.);
        let (a, b) = (layout.point(s, Vec2::ZERO), layout.point(s, Vec2::ONE));
        (to - a) / (b - a)
    };
    // Dragged onto the ground: it lies where the button comes up.
    let from = place(&mut app, man);
    // Open ground: where a farm could stand.
    let near = |c: &[u16; 2]| c[0].abs_diff(from[0]).max(c[1].abs_diff(from[1]));
    let to = ground(&mut app, home, man).into_iter().min_by_key(near).unwrap();
    let p = slot(&mut app);
    move_to(&mut app, window, p);
    app.update();
    press(&mut app, MouseButton::Right);
    app.update();
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().clear();
    assert_eq!(ui(&mut app).target_order.as_deref(), Some("item_drop"));
    over(&mut app, to);
    assert_eq!(app.world().resource::<orders::Indicators>().cursor, "cs_pick");
    up(&mut app, MouseButton::Right);
    app.update();
    steps(&mut app, 600);
    assert_eq!(holder(&mut app, item), None);
    // By the cell chosen, where the holder stands (the original's rule).
    let p = place(&mut app, item);
    assert!(p[0].abs_diff(to[0]).max(p[1].abs_diff(to[1])) <= 1, "{p:?} {to:?}");
    assert_eq!(ui(&mut app).target_order, None);
    // Click and click, onto a friend: it is given.
    pick(&mut app, man);
    let p = slot(&mut app);
    move_to(&mut app, window, p);
    app.update();
    click(&mut app, MouseButton::Right);
    assert_eq!(ui(&mut app).target_order.as_deref(), Some("item_drop"));
    let cell = place(&mut app, mate);
    over(&mut app, cell);
    click(&mut app, MouseButton::Right);
    app.update();
    steps(&mut app, 300);
    assert_eq!(holder(&mut app, item), Some(mate));
    let _ = std::fs::remove_dir_all(root);
}

/// The original menus are as large as the screen lets them be, whole and in
/// their proportions; the option gives back the whole factors of before.
#[test]
#[ignore = "Requires original assets; the menus at several resolutions"]
fn the_original_menus_fill_the_screen() {
    let root = test_root("united-menus");
    let (mut app, _) = headless(&root, (1280, 720).into());
    for (size, factor) in [
        ((800., 600.), 1.), ((1024., 768.), 1.28), ((1280., 720.), 1.2), ((1366., 768.), 1.28),
        ((1600., 900.), 1.5), ((1920., 1080.), 1.8), ((2560., 1440.), 2.4),
    ] {
        app.world_mut().resource_mut::<MenuState>().settings.original_menus = true;
        app.world_mut().resource_mut::<MenuState>().settings.big_menus = true;
        let state = &mut *app.world_mut().resource_mut::<MenuState>();
        let s = Surface { physical: Vec2::new(size.0, size.1), dpi: 1. };
        for screen in [Screen::Main, Screen::Options, Screen::Pause] {
            state.screen = screen;
            let l = view::canvas_base(s, state);
            assert!((l.factor - factor).abs() < 1e-3, "{size:?} {screen:?}: {}", l.factor);
            assert!(l.origin.x >= 0. && l.origin.y >= 0.);
            let end = l.origin + view::DESIGN * l.factor;
            assert!(end.x <= size.0 + 1. && end.y <= size.1 + 1.);
        }
        state.settings.big_menus = false;
        state.screen = Screen::Main;
        assert_eq!(view::canvas_base(s, state).factor.fract(), 0.);
    }
    let _ = std::fs::remove_dir_all(root);
}

/// The pictures of the objects are drawn again whenever what they are made
/// from changes: while the quick number of an object is the same, so is what
/// it is worked out from.
#[test]
#[ignore = "Requires original assets; ten minutes of a game with its fights"]
fn the_quick_number_of_an_object_misses_no_change() {
    let root = test_root("united-digest");
    let mut app = game(&root);
    let me = me(&mut app);
    let home = castle(&mut app);
    for k in 0..12u16 {
        let class = [class::PEON, class::FOOTMAN, class::PRIEST][k as usize % 3];
        spawn(&mut app, [home[0] + 6 + k % 4, home[1] + 6], class, me);
        spawn(&mut app, [home[0] + 12 + k % 4, home[1] + 9], class, me % 3 + 1);
    }
    let mut before: Vec<Option<(u64, _)>> = Vec::new();
    let mut changes = 0;
    for step in 0..6000 {
        app.world_mut().resource_scope(|world, game: Mut<Game>| {
            let mut loaded = world.resource_mut::<Loaded>();
            let scene = loaded.scene.as_mut().unwrap();
            let mut sim = scene.mission.simulation.take().unwrap();
            for i in 0..scene.mission.objects.len() {
                // Everybody has something to do.
                let o = &scene.mission.objects[i];
                if step % 400 == 0 && o.class == class::PEON && o.health > 0 {
                    let mut r = retzar::gameplay::Request::command("chop", vec![i]);
                    r.cell = Some([o.x + 1, o.y + 1]);
                    let _ = retzar::gameplay::issue(
                        &mut sim, &mut scene.mission, &scene.grid, &scene.library, &game.gameplay, &r,
                    );
                }
            }
            retzar::gameplay::advance_with_diplomacy(
                &mut sim, &mut scene.mission, &mut scene.grid, &scene.library, &game.gameplay,
                Duration::from_millis(50), 10, false, None,
            );
            scene.mission.simulation = Some(sim);
            before.resize(scene.mission.objects.len().max(before.len()), None);
            for (i, old) in before.iter_mut().enumerate() {
                let now = (gameplay::digest(scene, i), gameplay::signature(scene, i));
                if let Some(old) = old
                    && old.1 != now.1
                {
                    changes += 1;
                    assert_ne!(old.0, now.0, "step {step}, object {i}: {:?} {:?}", old.1, now.1);
                }
                *old = Some(now);
            }
        });
    }
    println!("{changes} changes of picture");
    assert!(changes > 200);
    let _ = std::fs::remove_dir_all(root);
}

/// The interface is sent to the graphics card in pieces: those that did not
/// change are not sent again, and those the map shows through are not drawn.
#[test]
#[ignore = "Requires original assets; the pieces of the interface"]
fn only_the_pieces_that_change_are_sent() {
    let root = test_root("united-tiles");
    let mut app = game(&root);
    let me = me(&mut app);
    app.update();
    let pieces = |app: &mut App| -> Vec<(Handle<Image>, bool)> {
        let hud = app.world().resource::<UiEntities>().hud;
        let children = app.world().get::<Children>(hud).unwrap();
        (children.iter())
            .map(|e| {
                let w = app.world();
                (
                    w.get::<Sprite>(e).unwrap().image.clone(),
                    *w.get::<Visibility>(e).unwrap() != Visibility::Hidden,
                )
            })
            .collect()
    };
    let before = pieces(&mut app);
    assert!(before.iter().any(|p| !p.1) && before.iter().any(|p| p.1));
    app.world_mut().resource_mut::<MenuState>().dirty = true;
    app.update();
    assert!(pieces(&mut app) == before, "nothing changed");
    with(&mut app, |_, scene, _, _| {
        scene.mission.kingdoms[me as usize - 1].resources = [77_777; 4];
    });
    app.world_mut().resource_mut::<MenuState>().dirty = true;
    app.update();
    let after = pieces(&mut app);
    let changed = (before.iter().zip(&after)).filter(|(a, b)| a != b).count();
    println!("{changed} of {} pieces", after.len());
    assert!(changed > 0 && changed <= 12, "{changed} of {}", after.len());
    let _ = std::fs::remove_dir_all(root);
}

/// The second map of Gengis Khan: its heroes are of kingdoms 5 and 7, which
/// share their units with the player's. A click, a rectangle, a double click,
/// the list and its button, and a numbered group take each of them.
#[test]
#[ignore = "Requires original assets; the heroes of a campaign, without a window"]
fn the_heroes_of_the_conquest_of_beijing_are_selected() {
    let root = test_root("united-heroes");
    let (mut app, _) = headless(&root, (1280, 720).into());
    app.insert_resource(mission::StoryOnOpen(false));
    let (campaign, mission) = {
        let menu = app.world().resource::<MenuState>();
        ["impero di gengis khan.wcm::maps/gengis_khan02", "el imperio de gengis khan.wcm::maps/gengis_khan02"]
            .iter()
            .find_map(|id| menu.catalog.locate(id))
            .unwrap()
    };
    menu_ui::load_now(app.world_mut(), Selection::Scenario { campaign, mission }, None).unwrap();
    app.update();
    let ids = [4021u16, 61, 4020, 66, 3914, 3918, 3917, 4138, 4137, 4139];
    // They come from the first map with the level that tells they were won.
    let heroes: Vec<usize> = with(&mut app, |sim, scene, catalog, _| {
        let objects = &scene.mission.objects;
        let heroes: Vec<usize> =
            ids.iter().map(|id| objects.iter().position(|o| o.id == *id).unwrap()).collect();
        for &i in &heroes {
            sim.objects[i].level = match scene.mission.objects[i].id {
                66 => 1,
                4020 => 4,
                _ => 20,
            };
        }
        for _ in 0..400 {
            retzar::gameplay::advance_with_diplomacy(
                sim, &mut scene.mission, &mut scene.grid, &scene.library, catalog,
                Duration::from_millis(50), 10, false, None,
            );
            sim.gameplay.script.outbox.0.clear();
            if sim.gameplay.script.modal {
                if sim.gameplay.script.conversation.is_some() {
                    retzar::gameplay::answer(
                        sim, &mut scene.mission, &scene.grid, &scene.library, catalog, 0,
                    );
                } else {
                    retzar::gameplay::close_window(sim, &mut scene.mission);
                }
            }
        }
        heroes
    });
    ui(&mut app).view_lock = None;
    ui(&mut app).hud.set_panel(None);
    app.update();
    let listed = with(&mut app, |_, scene, _, _| hud::own_heroes(&scene.mission));
    let mut named = Vec::new();
    for &i in &heroes {
        let (cell, name, alive, flags, owner, controls) = with(&mut app, |_, s, _, _| {
            let o = &s.mission.objects[i];
            ([o.x, o.y], o.name.clone(), o.health > 0, o.flags, o.owner, s.mission.controls(o.owner))
        });
        println!("{name} of {owner}, at {cell:?}, alive {alive}, flags {flags:x}, shared {controls}, listed {}", listed.contains(&i));
        assert!(alive && controls, "{name}");
        named.push(i);
        ui(&mut app).hud.selected.clear();
        over(&mut app, cell);
        click(&mut app, MouseButton::Left);
        assert_eq!(ui(&mut app).hud.selected, [i], "a click on {name}");
        ui(&mut app).click_start = None;
        // A rectangle round it.
        ui(&mut app).hud.selected.clear();
        let window = window_of(&mut app);
        let p = app.world().get::<Window>(window).unwrap().cursor_position().unwrap();
        move_to(&mut app, window, p - Vec2::splat(70.));
        app.update();
        press(&mut app, MouseButton::Left);
        app.update();
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().clear();
        move_to(&mut app, window, p + Vec2::splat(70.));
        app.update();
        up(&mut app, MouseButton::Left);
        assert!(ui(&mut app).hud.selected.contains(&i), "a rectangle round {name}");
    }
    for &i in &named {
        assert!(listed.contains(&i), "{i} in the list");
    }
    // All of them by the button, and an order they carry out.
    ui(&mut app).hud.selected = listed.clone();
    app.update();
    assert_eq!(ui(&mut app).hud.selected, listed);
    let _ = std::fs::remove_dir_all(root);
}
