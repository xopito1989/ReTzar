//! Alt and a double click: every fighter in view, whatever the size of the
//! army.
use super::*;
use retzar::{
    gameplay::{Request, cheats::Cheat, issue},
    selection,
    world::{Layer, class},
};

/// `n` objects of `classes` in turn for `owner`, on the free cells nearest
/// to `near`, with room to walk between them.
fn army(app: &mut App, near: [u16; 2], owner: u8, classes: &[usize], n: usize) -> Vec<usize> {
    app.world_mut().resource_scope(|world, game: Mut<Game>| {
        let mut loaded = world.resource_mut::<Loaded>();
        let scene = loaded.scene.as_mut().unwrap();
        let mut sim = scene.mission.simulation.take().unwrap();
        let mut cells: Vec<[u16; 2]> = (0..scene.side as u16)
            .step_by(2)
            .flat_map(|y| (0..scene.side as u16).step_by(2).map(move |x| [x, y]))
            .collect();
        cells.sort_by_key(|c| {
            (c[0] as i32 - near[0] as i32).pow(2) + (c[1] as i32 - near[1] as i32).pow(2)
        });
        let mut made = Vec::new();
        for at in cells {
            if made.len() == n {
                break;
            }
            let request = Request {
                order: "cheat".into(),
                cell: Some(at),
                cheat: Some(Cheat::Spawn {
                    class: classes[made.len() % classes.len()],
                    civ: 1,
                    owner,
                }),
                ..Default::default()
            };
            let first = scene.mission.objects.len();
            if issue(
                &mut sim,
                &mut scene.mission,
                &scene.grid,
                &scene.library,
                &game.gameplay,
                &request,
            )
            .is_ok()
                && scene.mission.objects.len() > first
            {
                made.push(first);
            }
        }
        scene.mission.simulation = Some(sim);
        made
    })
}
fn step(app: &mut App) {
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_millis(17));
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .clear();
}
fn scene(app: &App) -> &super::super::scene::Scene {
    app.world().resource::<Loaded>().scene.as_ref().unwrap()
}
fn selected(app: &App) -> Vec<usize> {
    app.world().resource::<MissionUi>().hud.selected.clone()
}

#[test]
#[ignore = "Requires this installation's original game data; still creates no window"]
fn alt_and_a_double_click_take_every_fighter_in_view_and_no_one_else() {
    let root = test_root("army-in-view");
    let (mut app, window) = headless(&root, (2560, 1440).into());
    app.insert_resource(mission::StoryOnOpen(false));
    menu_ui::load_now(
        app.world_mut(),
        Selection::Random { side: 128, seed: 7 },
        None,
    )
    .unwrap();
    app.update();
    let (player, home) = {
        let m = &scene(&app).mission;
        let player = m.player();
        let o = (m.objects.iter())
            .find(|o| o.owner == player && o.building())
            .unwrap();
        (player, [o.x, o.y])
    };
    let own = army(&mut app, home, player, &[3, 4, 5, 6, 7, 8], 120);
    army(&mut app, home, player, &[class::PEON], 6);
    // Another kingdom's men, in view but too far to start a fight.
    let aside = [home[0].saturating_sub(24), home[1]];
    army(&mut app, aside, player % 8 + 1, &[class::FOOTMAN], 6);
    // Out of view, at the other end of the map.
    let away = home.map(|v| if v < 64 { 120 } else { 8 });
    let far = army(&mut app, away, player, &[class::FOOTMAN], 3);
    app.world_mut().insert_resource(MapView {
        center: Vec2::new(home[0] as f32 * 32., -(home[1] as f32 * 32.)),
        scale: 1.,
        frame: Default::default(),
    });
    for _ in 0..20 {
        step(&mut app);
    }
    let aim = |app: &mut App| {
        let b = (scene(app).visuals.iter())
            .find(|v| v.layer == Layer::Body && v.object == own[0])
            .unwrap()
            .bounds;
        let s = surface(app, window);
        let view = app.world().resource::<MapView>();
        let at = Vec2::new(b[0] + b[2] / 2. - view.center.x, b[1] + b[3] / 2.);
        let at = Vec2::new(at.x, view.center.y - at.y) / view.scale;
        move_to(app, window, s.physical / s.dpi / 2. + at);
    };
    let alt = |app: &mut App, down: bool| {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        if down {
            keys.press(KeyCode::AltLeft);
        } else {
            keys.release(KeyCode::AltLeft);
        }
    };
    alt(&mut app, true);
    for _ in 0..2 {
        aim(&mut app);
        press(&mut app, MouseButton::Left);
        step(&mut app);
        release(&mut app, MouseButton::Left);
        step(&mut app);
    }
    alt(&mut app, false);
    let taken = selected(&app);
    {
        let m = &scene(&app).mission;
        let unique: std::collections::BTreeSet<_> = taken.iter().collect();
        assert_eq!(unique.len(), taken.len(), "no unit twice");
        assert!(own.iter().all(|i| unique.contains(i)), "the whole army");
        assert!(far.iter().all(|i| !unique.contains(i)), "only what is seen");
        for &i in &taken {
            let o = &m.objects[i];
            assert!(o.owner == player && selection::combat(o), "{}", o.class);
        }
    }
    // Eight lines of four corners round each of them.
    assert_eq!(
        mission::outline_corners(app.world_mut()).len(),
        taken.len() * 32
    );
    // An order reaches them all.
    let hold = |app: &App| {
        let sim = scene(app).mission.simulation.as_ref().unwrap();
        (taken.iter())
            .map(|&i| format!("{:?}", sim.gameplay.actors[i].intent))
            .collect::<Vec<_>>()
    };
    let before = hold(&app);
    // Seven cells to the right of the first, by the right button.
    let from = app.world().get::<Window>(window).unwrap();
    let to = from.cursor_position().unwrap() + Vec2::new(224., 0.);
    move_to(&mut app, window, to);
    press(&mut app, MouseButton::Right);
    step(&mut app);
    release(&mut app, MouseButton::Right);
    step(&mut app);
    // One already in its place there has nothing left to do; the point is
    // seven cells from the first.
    let goal = scene(&app).mission.objects[taken[0]].x as i32 + 7;
    let idle: Vec<i32> = (hold(&app).iter().zip(&before).zip(&taken))
        .filter(|((a, b), _)| a == b)
        .map(|(_, &i)| (scene(&app).mission.objects[i].x as i32 - goal).abs())
        .collect();
    eprintln!("IDLE {idle:?}");
    assert!(idle.len() <= 4 && idle.iter().all(|&d| d <= 9), "the order reaches every one: {idle:?}");
    // The marks go with those that walk, and leave those that die.
    let first = mission::outline_corners(app.world_mut());
    for _ in 0..40 {
        step(&mut app);
    }
    assert_ne!(first, mission::outline_corners(app.world_mut()));
    app.world_mut()
        .resource_mut::<MissionUi>()
        .requests
        .push(Request::command("die", taken[..10].to_vec()));
    step(&mut app);
    step(&mut app);
    let left = selected(&app);
    assert_eq!(left, taken[10..], "the dead leave the selection");
    assert_eq!(
        mission::outline_corners(app.world_mut()).len(),
        left.len() * 32
    );
    let _ = std::fs::remove_dir_all(root);
}
