//! The points of a route and the square mines on the minimap, the pointers
//! over it and over the covered map, and the click of a peasant on a wood:
//! with the mouse and frame by frame, as the player meets them.
use super::fog_tests::{game, spawn, with};
use super::*;
use retzar::world::{FLAG_INACTIVE, class};
use std::time::Duration;

fn run(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(50));
        app.update();
    }
}
fn window_of(app: &mut App) -> Entity {
    let world = app.world_mut();
    let mut q = world.query_filtered::<Entity, With<PrimaryWindow>>();
    q.single(world).unwrap()
}
fn select(app: &mut App, units: &[usize]) {
    app.world_mut().resource_mut::<MissionUi>().hud.selected = units.to_vec();
}
/// The logical position of map cell `cell` on the minimap.
fn over_minimap(app: &mut App, cell: [u16; 2]) -> Vec2 {
    let window = window_of(app);
    let s = surface(app, window);
    let side = with(app, |_, scene, _, _| scene.side) as f32;
    let world = app.world();
    let settings = &world.resource::<MenuState>().settings;
    let layout = hud_layout(s, settings);
    let r = retzar::hud::map_rect(
        layout.size.x as i32,
        layout.size.y as i32,
        settings.layout.into(),
        world.resource::<MissionUi>().hud.frame(),
    );
    let to = Vec2::new(
        r.x as f32 + (cell[0] as f32 + 0.5) * r.w as f32 / side,
        r.y as f32 + (cell[1] as f32 + 0.5) * r.h as f32 / side,
    );
    let (a, b) = (layout.point(s, Vec2::ZERO), layout.point(s, Vec2::ONE));
    (to - a) / (b - a)
}
/// The logical position of the middle of `cell` on the map, the view on it.
fn over_map(app: &mut App, [x, y]: [u16; 2]) -> Vec2 {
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
    s.physical / s.dpi / 2. + Vec2::new(at.x - center.x, center.y - at.y) / 0.5
}
fn point_at(app: &mut App, p: Vec2) {
    let window = window_of(app);
    move_to(app, window, p);
    app.update();
}
fn click(app: &mut App, button: MouseButton) {
    press(app, button);
    app.update();
    release(app, button);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .clear();
    app.world_mut().resource_mut::<MissionUi>().last_click = None;
}
fn pointer(app: &App) -> (&'static str, bool) {
    let i = app.world().resource::<orders::Indicators>();
    (i.cursor, i.refused)
}
fn shift(app: &mut App, on: bool) {
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    if on {
        keys.press(KeyCode::ShiftLeft);
    } else {
        keys.release(KeyCode::ShiftLeft);
    }
}
/// The points the minimap shows for the selection.
fn points(app: &mut App) -> Vec<[u16; 2]> {
    app.world_mut()
        .resource_scope(|world, mut state: Mut<MinimapState>| {
            let loaded = world.resource::<Loaded>();
            state.routes.points(
                loaded.scene.as_ref().unwrap(),
                world.resource::<MissionUi>(),
            )
        })
}
/// White dots on the minimap as it is on the screen: round ones, for the
/// mark of a selected unit is a white square.
fn dots(app: &App) -> usize {
    let w = app.world();
    let sprite = w.get::<Sprite>(w.resource::<UiEntities>().minimap).unwrap();
    let image = w.resource::<Assets<Image>>().get(&sprite.image).unwrap();
    let (n, data) = (image.width() as usize, image.data.as_ref().unwrap());
    let mut white: Vec<bool> = (data.chunks_exact(4))
        .map(|p| p[..3] == mission::ROUTE_DOT[..3])
        .collect();
    let mut out = 0;
    while let Some(i) = white.iter().position(|&w| w) {
        let mut next = vec![i];
        let (mut count, mut x, mut y) = (0, [n, 0], [n, 0]);
        while let Some(i) = next.pop() {
            if std::mem::take(&mut white[i]) {
                count += 1;
                (x, y) = (
                    [x[0].min(i % n), x[1].max(i % n)],
                    [y[0].min(i / n), y[1].max(i / n)],
                );
                next.extend([i - 1, i + 1, i - n, i + n]);
            }
        }
        out += usize::from(count < (x[1] - x[0] + 1) * (y[1] - y[0] + 1));
    }
    out
}
fn castle(app: &mut App) -> [u16; 2] {
    with(app, |_, scene, _, player| {
        let o = (scene.mission.objects.iter())
            .find(|o| o.owner == player && o.class == class::CASTLE)
            .unwrap();
        [o.x, o.y]
    })
}
/// Cells near `from` a unit walks to, apart from each other.
fn stops(app: &mut App, from: [u16; 2]) -> Vec<[u16; 2]> {
    with(app, |_, scene, _, _| {
        let mut out: Vec<[u16; 2]> = Vec::new();
        for r in 5..30i32 {
            for (dx, dy) in [
                (r, 0),
                (r, r),
                (0, r),
                (-r, r),
                (-r, 0),
                (-r, -r),
                (0, -r),
                (r, -r),
            ] {
                let p = [from[0] as i32 + dx, from[1] as i32 + dy];
                let free = (-1..=1).all(|x| {
                    (-1..=1).all(|y| {
                        let q = [(p[0] + x).max(0) as u16, (p[1] + y).max(0) as u16];
                        let at = q[1] as usize * scene.side + q[0] as usize;
                        at < scene.side * scene.side
                            && !retzar::gameplay::tree_at(&scene.grid, &scene.library, q)
                            && !(scene.mission.objects.iter())
                                .any(|o| o.x.abs_diff(q[0]) < 3 && o.y.abs_diff(q[1]) < 3)
                    })
                });
                if p.iter().all(|&n| n > 2 && n < scene.side as i32 - 2)
                    && free
                    && out
                        .iter()
                        .all(|q| (q[0] as i32 - p[0]).abs().max((q[1] as i32 - p[1]).abs()) >= 5)
                {
                    out.push(p.map(|n| n as u16));
                }
            }
        }
        out
    })
}

/// SHIFT and right clicks on the map: a point for each, in their order; each
/// reached leaves, the last one when the unit stops, a new order takes them
/// all away, and nothing of it touches the game.
#[test]
#[ignore = "Requires original assets; a route with the mouse, without a window"]
fn a_route_with_shift_is_dotted_on_the_minimap() {
    let root = test_root("settled-routes");
    let mut app = game(&root);
    let home = castle(&mut app);
    let me = with(&mut app, |_, _, _, player| player);
    let unit = spawn(&mut app, [home[0] + 6, home[1] + 6], class::FOOTMAN, me);
    run(&mut app, 3);
    select(&mut app, &[unit]);
    run(&mut app, 2);
    assert_eq!((points(&mut app), dots(&app)), (vec![], 0));
    let route: Vec<_> = stops(&mut app, home).into_iter().take(4).collect();
    assert_eq!(route.len(), 4, "{route:?}");
    shift(&mut app, true);
    for &p in &route {
        let at = over_map(&mut app, p);
        point_at(&mut app, at);
        click(&mut app, MouseButton::Right);
    }
    let seen = points(&mut app);
    println!("{route:?} -> {seen:?}");
    assert_eq!(seen, route, "every point asked for, in order");
    shift(&mut app, false);
    run(&mut app, 2);
    assert_eq!(points(&mut app), route);
    assert_eq!(dots(&app), 4);
    // Another selection shows none of it, and this one again.
    select(&mut app, &[]);
    run(&mut app, 2);
    assert_eq!((points(&mut app), dots(&app)), (vec![], 0));
    select(&mut app, &[unit]);
    run(&mut app, 2);
    assert_eq!(dots(&app), 4);
    // One leaves after another.
    let mut left = 4;
    for _ in 0..4000 {
        run(&mut app, 1);
        let now = points(&mut app);
        assert_eq!(now[..], route[route.len() - now.len()..]);
        assert!(now.len() == left || now.len() + 1 == left);
        left = now.len();
        if left == 0 {
            break;
        }
    }
    assert_eq!(left, 0, "the end of the route");
    run(&mut app, 2);
    assert_eq!(dots(&app), 0);
    // A new route, and an order that replaces it.
    shift(&mut app, true);
    for &p in &route[..3] {
        let at = over_map(&mut app, p);
        point_at(&mut app, at);
        click(&mut app, MouseButton::Right);
    }
    shift(&mut app, false);
    run(&mut app, 2);
    assert_eq!(dots(&app), 3);
    let at = over_map(&mut app, route[3]);
    point_at(&mut app, at);
    click(&mut app, MouseButton::Right);
    run(&mut app, 2);
    assert_eq!((points(&mut app), dots(&app)), (vec![], 0));
    let _ = std::fs::remove_dir_all(root);
}

/// The marks of the mines are squares at every size of the minimap, gold and
/// grey, with their edge.
#[test]
#[ignore = "Requires original assets; headless minimap rendering"]
fn the_mines_are_squares_on_the_minimap() {
    let root = test_root("settled-mines");
    let mut app = game(&root);
    let palette = app.world().resource::<Game>().classic.minimap_colors;
    with(&mut app, |_, scene, _, _| {
        let all = std::mem::take(&mut scene.mission.objects);
        for (kind, color) in [
            (class::RES_GOLD, mission::GOLD_DOT),
            (class::RES_STONE, mission::STONE_DOT),
        ] {
            let mut one = all.iter().find(|o| o.class == kind).unwrap().clone();
            (one.x, one.y) = (40, 50);
            scene.mission.objects = vec![one];
            for size in [128u32, 160, 192, 256, 400] {
                let b = mission::minimap_image(scene, &palette, &[], size);
                let n = b.width as usize;
                let at: Vec<[usize; 2]> = (b.rgba.chunks_exact(4).enumerate())
                    .filter(|(_, p)| p[..3] == color[..3])
                    .map(|(i, _)| [i % n, i / n])
                    .collect();
                let ends = |k: usize| {
                    let v = at.iter().map(|p| p[k]);
                    [v.clone().min().unwrap(), v.max().unwrap()]
                };
                let ([x0, x1], [y0, y1]) = (ends(0), ends(1));
                assert_eq!(x1 - x0, y1 - y0, "{size}");
                assert_eq!(at.len(), (x1 - x0 + 1) * (y1 - y0 + 1), "{size}: full");
                assert!(n != 128 || x1 - x0 + 3 == mission::MINE_DOT as usize);
                for k in 0..=x1 - x0 + 2 {
                    for [x, y] in [
                        [x0 - 1 + k, y0 - 1],
                        [x0 - 1 + k, y1 + 1],
                        [x0 - 1, y0 - 1 + k],
                        [x1 + 1, y0 - 1 + k],
                    ] {
                        assert_eq!(b.rgba[(y * n + x) * 4..][..3], [0, 0, 0], "{size}");
                    }
                }
            }
        }
    });
    let _ = std::fs::remove_dir_all(root);
}

/// Exploring is chosen: its pointer is on the map and on the minimap, a
/// click on either gives the order there, and Escape or a right click brings
/// the usual one back.
#[test]
#[ignore = "Requires original assets; the pointer without a window"]
fn the_pointer_of_exploring_stays_over_the_minimap() {
    let root = test_root("settled-explore");
    let mut app = game(&root);
    let home = castle(&mut app);
    let me = with(&mut app, |_, _, _, player| player);
    let unit = spawn(&mut app, [home[0] + 6, home[1] + 6], class::FOOTMAN, me);
    run(&mut app, 3);
    let key = with(&mut app, |_, _, c, _| {
        ["explore", "ord_explore", "unit_explore"]
            .into_iter()
            .find(|k| c.action(k) == "explore")
            .unwrap()
            .to_string()
    });
    let to = stops(&mut app, home)[2];
    let choose = |app: &mut App| {
        select(app, &[unit]);
        app.world_mut().resource_mut::<MissionUi>().target_order = Some(key.clone());
    };
    choose(&mut app);
    let land = over_map(&mut app, to);
    point_at(&mut app, land);
    run(&mut app, 1);
    assert_eq!(pointer(&app).0, "cs_explore", "on the map");
    let there = over_minimap(&mut app, to);
    point_at(&mut app, there);
    run(&mut app, 1);
    assert_eq!(pointer(&app).0, "cs_explore", "on the minimap");
    click(&mut app, MouseButton::Left);
    run(&mut app, 2);
    let went = with(&mut app, |sim, _, _, _| {
        let a = &sim.gameplay.actors[unit];
        (a.intent.clone(), a.resume.clone())
    });
    println!("{to:?}: {went:?}");
    assert!(format!("{went:?}").contains("Explore"), "{went:?}");
    assert_eq!(app.world().resource::<MissionUi>().target_order, None);
    assert_eq!(pointer(&app).0, "", "back to the usual one");
    // Called off, over the minimap: nothing is ordered.
    for escape in [true, false] {
        choose(&mut app);
        point_at(&mut app, there);
        run(&mut app, 1);
        assert_eq!(pointer(&app).0, "cs_explore");
        if escape {
            tap(&mut app, KeyCode::Escape);
        } else {
            click(&mut app, MouseButton::Right);
        }
        run(&mut app, 1);
        assert_eq!(pointer(&app).0, "", "escape {escape}");
        assert_eq!(app.world().resource::<MissionUi>().target_order, None);
    }
    let _ = std::fs::remove_dir_all(root);
}

/// The pointer of a spell over what is in sight, over the covered ground,
/// over a unit in sight on it and over the unexplored.
#[test]
#[ignore = "Requires original assets; the pointer without a window"]
fn the_pointer_of_a_spell_is_red_over_the_fog() {
    let root = test_root("settled-spell");
    let mut app = game(&root);
    let home = castle(&mut app);
    let me = with(&mut app, |_, _, _, player| player);
    let mage = spawn(&mut app, [home[0] + 6, home[1] + 6], class::MAGE, me);
    run(&mut app, 3);
    let (dark, foe) = with(&mut app, |sim, scene, _, player| {
        let side = scene.side;
        let dark = (0..side * side)
            .map(|i| [(i % side) as u16, (i / side) as u16])
            .find(|p| {
                p.iter().all(|&n| n > 20 && n < 80) && !sim.fog.at(p[0] as usize, p[1] as usize).1
            })
            .unwrap();
        let foe = (scene.mission.objects.iter())
            .position(|o| o.class == class::PEON && o.owner != player && o.owner > 0)
            .unwrap();
        (dark, foe)
    });
    let near = with(&mut app, |_, scene, _, _| {
        let o = &scene.mission.objects[mage];
        [o.x + 1, o.y + 1]
    });
    select(&mut app, &[mage]);
    app.world_mut().resource_mut::<MissionUi>().target_order = Some("spell_flamebolt".into());
    for (cell, red) in [(near, false), (dark, true)] {
        let at = over_map(&mut app, cell);
        point_at(&mut app, at);
        run(&mut app, 1);
        let (name, refused) = pointer(&app);
        println!("{cell:?} {name} {refused}");
        assert!(!name.is_empty());
        assert_eq!(refused, red, "{cell:?}");
    }
    // An enemy hidden there tells nothing.
    let at = with(&mut app, |sim, scene, _, _| {
        assert!(!sim.visible(&scene.mission.objects[foe]));
        [scene.mission.objects[foe].x, scene.mission.objects[foe].y]
    });
    let at = over_map(&mut app, at);
    point_at(&mut app, at);
    run(&mut app, 1);
    assert!(pointer(&app).1);
    let _ = std::fs::remove_dir_all(root);
}

/// Right clicks of a peasant on trees: on the trunk, on the crown and a
/// little beside it, at several sizes of the view.
#[test]
#[ignore = "Requires original assets; clicks without a window"]
fn a_peasant_is_sent_to_the_tree_under_the_pointer() {
    let root = test_root("settled-trees");
    let mut app = game(&root);
    let home = castle(&mut app);
    let (peasant, trees) = with(&mut app, |_, scene, _, player| {
        for o in &mut scene.mission.objects {
            if o.class == class::COW {
                o.flags |= FLAG_INACTIVE;
            }
        }
        let peasant = (scene.mission.objects.iter())
            .position(|o| o.owner == player && o.class == class::PEON)
            .unwrap();
        let side = scene.side;
        let mut trees: Vec<[u16; 2]> = (0..side * side)
            .map(|i| [(i % side) as u16, (i / side) as u16])
            .filter(|&[x, y]| retzar::gameplay::tree_at(&scene.grid, &scene.library, [x, y]))
            .collect();
        trees.sort_by_key(|p| p[0].abs_diff(home[0]).max(p[1].abs_diff(home[1])));
        (peasant, trees)
    });
    let window = window_of(&mut app);
    let (mut tried, mut chopped, mut own) = (0, 0, 0);
    for &tree in trees.iter().take(12) {
        for scale in [0.5f32, 1., 1.5] {
            select(&mut app, &[peasant]);
            let at = Vec2::new(tree[0] as f32 * 32. + 16., -(tree[1] as f32) * 32. - 16.);
            app.world_mut().insert_resource(MapView {
                center: at,
                scale,
                frame: Default::default(),
            });
            app.update();
            let s = surface(&app, window);
            let center = app.world().resource::<MapView>().center;
            let p = s.physical / s.dpi / 2. + Vec2::new(at.x - center.x, center.y - at.y) / scale;
            point_at(&mut app, p);
            click(&mut app, MouseButton::Right);
            let got = with(&mut app, |sim, _, _, _| {
                sim.gameplay.actors[peasant].intent.clone()
            });
            tried += 1;
            if let Some(retzar::gameplay::Intent::Chop(q)) = got {
                chopped += 1;
                own += usize::from(q[0].abs_diff(tree[0]).max(q[1].abs_diff(tree[1])) <= 1);
            } else {
                println!("{tree:?} {scale}: {got:?}");
            }
        }
    }
    println!("{tried} clicks, {chopped} chop, {own} that tree or the next");
    assert_eq!(chopped, tried);
    assert_eq!(own, tried);
    let _ = std::fs::remove_dir_all(root);
}

/// The words the player reads: a potion on offer, bought and lying on the
/// land says the very figure its record holds, and a unit how far its next
/// level is.
#[test]
#[ignore = "Requires original assets; clicks without a window"]
fn the_labels_of_the_potions_say_what_they_give() {
    use retzar::gameplay::{Jewel, Request};
    let root = test_root("settled-labels");
    let mut app = game(&root);
    let home = castle(&mut app);
    let me = with(&mut app, |_, _, _, player| player);
    let market = spawn(&mut app, [home[0] + 8, home[1] + 8], class::MARKET, me);
    let soldier = spawn(&mut app, [home[0] + 6, home[1] - 6], class::FOOTMAN, me);
    let kinds = [
        ("health3", 0x12, 57),
        ("exp3", 0x1c, 31),
        ("manna3", 0x24, 43),
        ("defence3", 0x18, 19),
        ("attack3", 0x16, 9),
    ];
    with(&mut app, |sim, scene, _, _| {
        let rules = &mut scene.mission.rules[me as usize - 1];
        rules
            .initial_researches
            .extend(["te_jewelry".into(), "te_learning".into()]);
        scene.mission.kingdoms[me as usize - 1].resources = [90_000; 4];
        sim.gameplay.jewels.entry(me).or_default().offers = (kinds.iter().enumerate())
            .map(|(k, &(_, field, n))| Jewel {
                id: 7000 + k as u32,
                class: class::ITEM_HEALTH,
                image: "item_potion1".into(),
                size: 0x6a,
                fields: vec![(field, n)],
                spell: 0,
            })
            .collect();
    });
    let window = window_of(&mut app);
    for (k, (name, _, n)) in kinds.into_iter().enumerate() {
        let says = format!(
            "{} +{n}",
            app.world()
                .resource::<Game>()
                .skin
                .locale
                .label("misc", name)
        );
        select(&mut app, &[market]);
        app.world_mut().resource_mut::<MissionUi>().hud.command_menu = Some("market_items".into());
        let labels = |app: &App| -> Vec<String> {
            super::buttons::shown(app, window)
                .into_iter()
                .map(|b| b.label)
                .collect()
        };
        let offered = labels(&app);
        println!("{:?}", offered.iter().find(|l| l.contains(&says)));
        assert!(
            offered.iter().any(|l| l.contains(&says)),
            "{says}: {offered:?}"
        );
        // Bought, it lies by the market.
        let before = with(&mut app, |_, scene, _, _| scene.mission.objects.len());
        with(&mut app, |sim, scene, catalog, _| {
            let request = Request::command(&format!("buy:{}", 7000 + k), vec![market]);
            retzar::gameplay::issue(
                sim,
                &mut scene.mission,
                &scene.grid,
                &scene.library,
                catalog,
                &request,
            )
            .unwrap();
        });
        run(&mut app, 30);
        let item = with(&mut app, |_, scene, _, _| {
            (before..scene.mission.objects.len())
                .find(|&i| scene.mission.objects[i].class == class::ITEM_HEALTH)
                .unwrap()
        });
        app.world_mut().resource_mut::<MissionUi>().hud.command_menu = None;
        select(&mut app, &[item]);
        let lying = labels(&app);
        assert!(lying.iter().any(|l| l.contains(&says)), "{says}: {lying:?}");
    }
    select(&mut app, &[soldier]);
    let exp = app
        .world()
        .resource::<Game>()
        .skin
        .locale
        .label("misc", "exp3");
    let labels: Vec<String> = super::buttons::shown(&app, window)
        .into_iter()
        .map(|b| b.label)
        .collect();
    println!(
        "{:?}",
        labels.iter().find(|l| l.contains(&format!("{exp} 0/")))
    );
    assert!(
        labels.iter().any(|l| l.contains(&format!("{exp} 0/"))),
        "{labels:?}"
    );
    let _ = std::fs::remove_dir_all(root);
}

/// The colour and the rectangle, in map pixels, of the frame that blinks.
fn frame_shown(app: &App) -> Option<([u8; 3], [i32; 4])> {
    let w = app.world();
    let mut out: Option<([u8; 3], [i32; 4])> = None;
    for &e in w.resource::<orders::Indicators>().entities() {
        let (Some(s), Some(t)) = (w.get::<Sprite>(e), w.get::<Transform>(e)) else {
            continue;
        };
        let Some(size) = s
            .custom_size
            .filter(|v| v.x.min(v.y) < 4. && v.x.max(v.y) > 60.)
        else {
            continue;
        };
        let (a, b) = (
            t.translation.truncate() - size / 2.,
            t.translation.truncate() + size / 2.,
        );
        let r = [a.x, -b.y, b.x, -a.y].map(|n| n.round() as i32);
        let c = s.color.to_srgba().to_u8_array_no_alpha();
        out = Some(match out {
            Some((_, o)) => (
                c,
                [
                    o[0].min(r[0]),
                    o[1].min(r[1]),
                    o[2].max(r[2]),
                    o[3].max(r[3]),
                ],
            ),
            None => (c, r),
        });
    }
    out
}

/// A bridge being built, with the mouse: over each of its cells, whatever the
/// work done and also where nobody has looked yet, the peasants' pointer is
/// that of building and their right click builds it and leaves the green
/// frame round the very cells it stands on. A soldier gets neither.
#[test]
#[ignore = "Requires original assets; the pointer without a window"]
fn a_bridge_being_built_answers_the_peasants_on_all_its_cells() {
    for way in [0u8, 1] {
        let root = test_root(&format!("settled-bridge-{way}"));
        let mut app = game(&root);
        let me = with(&mut app, |_, _, _, player| player);
        let man = spawn(&mut app, [26, 30], class::PEON, me);
        let mate = spawn(&mut app, [25, 29], class::PEON, me);
        let soldier = spawn(&mut app, [24, 31], class::FOOTMAN, me);
        with(&mut app, |_, scene, _, _| {
            for r in &mut scene.mission.rules {
                r.initial_researches.push("te_architecture".into());
            }
            // Nobody comes to kill them meanwhile.
            for o in &mut scene.mission.objects {
                if (retzar::selection::unit(o) || o.building()) && o.owner != me {
                    o.flags |= FLAG_INACTIVE;
                }
            }
            for k in &mut scene.mission.kingdoms {
                k.resources = [50_000; 4];
            }
        });
        let bridge = with(&mut app, |sim, scene, catalog, _| {
            for r in 0..14i32 {
                for (dx, dy) in (-r..=r).flat_map(|x| (-r..=r).map(move |y| (x, y))) {
                    if dx.abs().max(dy.abs()) != r {
                        continue;
                    }
                    let request = retzar::gameplay::Request {
                        order: "bridge".into(),
                        selected: vec![man],
                        cell: Some([(30 + dx) as u16, (29 + dy) as u16]),
                        option: way,
                        ..Default::default()
                    };
                    let m = &mut scene.mission;
                    if retzar::gameplay::issue(
                        sim,
                        m,
                        &scene.grid,
                        &scene.library,
                        catalog,
                        &request,
                    )
                    .is_ok()
                    {
                        return m
                            .objects
                            .iter()
                            .position(|o| o.class == class::BRIDGE)
                            .unwrap();
                    }
                }
            }
            panic!("no place for a bridge");
        });
        let stop = |app: &mut App| {
            with(app, |sim, scene, catalog, _| {
                let r = retzar::gameplay::Request::command("stop", vec![man, mate]);
                retzar::gameplay::issue(
                    sim,
                    &mut scene.mission,
                    &scene.grid,
                    &scene.library,
                    catalog,
                    &r,
                )
                .unwrap();
            });
        };
        stop(&mut app);
        run(&mut app, 2);
        let (at, [w, h]) = with(&mut app, |_, scene, _, _| {
            let o = &scene.mission.objects[bridge];
            (
                [o.x, o.y],
                scene.library.cell_footprint(o).map(|n| n as u16),
            )
        });
        assert!(if way == 0 { w > h } else { h > w }, "{w}x{h}");
        let whole = {
            let [x, y] = at.map(|n| n as i32 * 32);
            [x + 1, y + 1, x + w as i32 * 32 - 1, y + h as i32 * 32 - 1]
        };
        // From the first stone to nearly done; then with its ground unseen.
        for (done, seen) in [(1u16, true), (40, true), (95, true), (40, false)] {
            with(&mut app, |sim, scene, _, _| {
                let o = &mut scene.mission.objects[bridge];
                o.health = (o.max_health / 100 * done).max(1);
                sim.fog.visible.fill(seen);
                sim.fog.explored.fill(seen);
            });
            for (x, y) in (0..w).flat_map(|x| (0..h).map(move |y| (x, y))) {
                let what = format!("{way} {done}% {seen} cell {x},{y}");
                let cell = [at[0] + x, at[1] + y];
                let p = over_map(&mut app, cell);
                select(&mut app, &[mate]);
                point_at(&mut app, p);
                assert_eq!(pointer(&app).0, "cs_harvest", "{what}");
                // With a soldier first in the selection too.
                select(&mut app, &[soldier, mate]);
                point_at(&mut app, p);
                assert_eq!(pointer(&app).0, "cs_harvest", "{what}");
                select(&mut app, &[mate]);
                click(&mut app, MouseButton::Right);
                let (color, frame) =
                    frame_shown(&app).unwrap_or_else(|| panic!("{what}: no frame"));
                assert_eq!((color, frame), (orders::GREEN, whole), "{what}");
                let f = app
                    .world()
                    .resource::<MissionUi>()
                    .order_feedback
                    .as_ref()
                    .unwrap();
                assert!(f.cross.is_none() && f.target == Some(bridge), "{what}");
                let does = with(&mut app, |sim, _, _, _| {
                    sim.gameplay.actors[mate].intent.clone()
                });
                assert!(
                    format!("{does:?}").contains(&format!("({bridge}")),
                    "{what}: {does:?}"
                );
                // Deselected, the frame goes with the peasant.
                select(&mut app, &[]);
                app.update();
                assert_eq!(frame_shown(&app), None, "{what}");
                assert_ne!(pointer(&app).0, "cs_harvest", "{what}");
                app.world_mut().resource_mut::<MissionUi>().order_feedback = None;
                stop(&mut app);
                app.update();
            }
            // The cell beside it is not the bridge.
            let p = over_map(&mut app, [at[0] - 1, at[1] - 1]);
            select(&mut app, &[mate]);
            point_at(&mut app, p);
            click(&mut app, MouseButton::Right);
            let f = app.world().resource::<MissionUi>().order_feedback.as_ref();
            assert!(f.is_none_or(|f| f.target != Some(bridge)));
            stop(&mut app);
            // A soldier: no building, no green frame.
            let p = over_map(&mut app, [at[0] + w / 2, at[1] + h / 2]);
            select(&mut app, &[soldier]);
            point_at(&mut app, p);
            assert_ne!(pointer(&app).0, "cs_harvest");
            click(&mut app, MouseButton::Right);
            assert_eq!(frame_shown(&app), None);
        }
        let _ = std::fs::remove_dir_all(root);
    }
}
