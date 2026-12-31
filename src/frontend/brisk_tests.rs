//! What the player meets of version 19: fish patches taken by any part of
//! their picture, allies that take no orders, the original's zoom locked and
//! the classic interface; with the mouse and frame by frame.
use super::fog_tests::{game, spawn, with};
use super::*;
use retzar::world::class;

const SCALES: [f32; 4] = [0.5, 1., 1.6, 2.4];

fn window_of(app: &mut App) -> Entity {
    let world = app.world_mut();
    let mut q = world.query_filtered::<Entity, With<PrimaryWindow>>();
    q.single(world).unwrap()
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
/// Puts the pointer over the map point `p`, the view near it.
fn point_at(app: &mut App, p: Vec2, scale: f32) {
    let window = window_of(app);
    app.world_mut().insert_resource(MapView {
        center: p + Vec2::new(37., -21.),
        scale,
        frame: Default::default(),
    });
    app.update();
    let s = surface(app, window);
    let view = *app.world().resource::<MapView>();
    let d = (p - view.center) / view.scale;
    move_to(app, window, s.physical / s.dpi / 2. + Vec2::new(d.x, -d.y));
    app.update();
}
fn scroll(app: &mut App, lines: f32) {
    let set = |app: &mut App, y| {
        app.world_mut()
            .resource_mut::<AccumulatedMouseScroll>()
            .delta = Vec2::new(0., y);
    };
    set(app, lines);
    app.update();
    set(app, 0.);
}
fn settings(app: &mut App, change: impl FnOnce(&mut Settings)) {
    change(&mut app.world_mut().resource_mut::<MenuState>().settings);
    app.update();
}
fn magnification(app: &mut App) -> f32 {
    let window = window_of(app);
    let s = surface(app, window);
    app.world().resource::<MapView>().magnification(s)
}
/// Water of the map with room for a patch, or some made there.
fn water(app: &mut App) -> [u16; 2] {
    with(app, |_, scene, _, _| {
        let side = scene.side;
        let at = [side / 2, side / 2];
        for y in at[1] - 4..at[1] + 5 {
            for x in at[0] - 4..at[0] + 5 {
                scene.grid.cells[y * side + x] = 0;
            }
        }
        at.map(|v| v as u16)
    })
}

/// Every opaque point of the picture takes the patch, at any zoom: with the
/// left button it is selected, with the right one a boat goes to fish in it.
#[test]
#[ignore = "Requires original assets; clicks on a fish patch, without a window"]
fn a_fish_patch_is_taken_by_any_part_of_its_picture() {
    let root = test_root("brisk-fish");
    let mut app = game(&root);
    let at = water(&mut app);
    let patch = spawn(&mut app, at, class::FISHPATCH, 0);
    app.update();
    let bounds = {
        let scene = app.world().resource::<Loaded>().scene.as_ref().unwrap();
        let v = (scene.visuals.iter()).find(|v| v.object == patch).unwrap();
        v.bounds
    };
    let [x, y, w, h] = bounds;
    for scale in SCALES {
        for (i, j) in (0..5).flat_map(|i| (0..5).map(move |j| (i, j))) {
            let p = Vec2::new(
                x + 1. + (w - 2.) * i as f32 / 4.,
                y + 1. + (h - 2.) * j as f32 / 4.,
            );
            app.world_mut()
                .resource_mut::<MissionUi>()
                .hud
                .selected
                .clear();
            point_at(&mut app, p, scale);
            click(&mut app, MouseButton::Left);
            let chosen = app.world().resource::<MissionUi>().hud.selected.clone();
            assert_eq!(chosen, [patch], "at {p} of {bounds:?}, scale {scale}");
        }
    }
    // Well away from it there is nothing to take.
    point_at(&mut app, Vec2::new(x - 40., y - 40.), 0.5);
    click(&mut app, MouseButton::Left);
    assert!(app.world().resource::<MissionUi>().hud.selected.is_empty());
}

/// A right click with an ally's units selected orders nothing and shows
/// nothing; with the player's own, or an ally's that shares them, all is as
/// it was.
#[test]
#[ignore = "Requires original assets; right clicks with an ally selected, without a window"]
fn an_allys_units_take_no_orders_and_show_none() {
    let root = test_root("brisk-ally");
    let mut app = game(&root);
    let (home, me) = with(&mut app, |_, scene, _, player| {
        let o = (scene.mission.objects.iter())
            .find(|o| o.owner == player && o.class == class::CASTLE)
            .unwrap();
        ([o.x + 9, o.y + 9], player)
    });
    let friend = (1..=3u8).find(|&k| k != me).unwrap();
    let relate = |app: &mut App, word: u32| {
        with(app, |_, scene, _, _| {
            for (a, b) in [(friend, me), (me, friend)] {
                scene.mission.diplomacy[(a as usize - 1) * 8 + b as usize - 1] = word;
            }
        });
    };
    relate(&mut app, hud::diplomacy::ALLY | hud::diplomacy::VISION);
    let theirs = spawn(&mut app, home, class::FOOTMAN, friend);
    let mine = spawn(&mut app, home, class::FOOTMAN, me);
    app.update();
    let to = Vec2::new(
        (home[0] + 4) as f32 * 32. + 16.,
        -((home[1] + 4) as f32) * 32. - 16.,
    );
    // A network game answers at once, before the order is carried out: there
    // the voice and the cross came for anybody's units.
    let right_click = |app: &mut App, who: usize, shift: bool| {
        app.world_mut().resource_mut::<MissionUi>().hud.selected = vec![who];
        point_at(app, to, 0.5);
        app.world_mut().resource_mut::<MissionUi>().order_feedback = None;
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        if shift {
            keys.press(KeyCode::ShiftLeft);
        }
        press(app, MouseButton::Right);
        app.update();
        let flags = app.world().resource::<MissionUi>().waypoints.len();
        release(app, MouseButton::Right);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::ShiftLeft);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();
        let shown = app.world().resource::<MissionUi>().order_feedback.is_some();
        let ordered = with(app, |sim, _, _, _| {
            sim.gameplay.actors[who].intent.take().is_some()
        });
        (shown, ordered, flags)
    };
    assert_eq!(right_click(&mut app, theirs, false), (false, false, 0));
    assert_eq!(right_click(&mut app, theirs, true), (false, false, 0));
    assert_eq!(right_click(&mut app, mine, false), (true, true, 0));
    assert_eq!(right_click(&mut app, mine, true).2, 1);
    // Units shared by their owner answer, as the original has it.
    relate(&mut app, hud::diplomacy::ALLY | hud::diplomacy::UNITS);
    assert_eq!(right_click(&mut app, theirs, false), (true, true, 0));
}

/// With the option on nothing changes the scale of the map; off, the wheel
/// works as ever.
#[test]
#[ignore = "Requires original assets; the wheel with the zoom locked, without a window"]
fn the_original_zoom_stays_whatever_is_done() {
    let root = test_root("brisk-zoom");
    let mut app = game(&root);
    point_at(&mut app, Vec2::new(1600., -1600.), 0.5);
    let window = window_of(&mut app);
    let s = surface(&app, window);
    for classic in [false, true] {
        settings(&mut app, |s| {
            s.classic_interface = classic;
            s.original_zoom = true;
        });
        let hud = hud_layout(s, &app.world().resource::<MenuState>().settings);
        let usual = view::opening_zoom(&hud);
        assert_eq!(usual, if classic { hud.factor } else { 1. });
        // As much map as the original's 1024×768, whatever the interface.
        let original = view::original_zoom(s);
        let seen = s.physical / original;
        assert!((seen.x * seen.y - 1024. * 768.).abs() < 20.);
        for smooth in [false, true] {
            settings(&mut app, |s| s.smooth_zoom = smooth);
            for lines in [1., 1., 3., -1., -5., 0.5] {
                scroll(&mut app, lines);
                app.update();
                assert!((magnification(&mut app) - original).abs() < 1e-4);
            }
            click(&mut app, MouseButton::Middle);
            // A view from elsewhere: a saved game, a replay, a window resized.
            app.world_mut().resource_mut::<MapView>().scale = 2.;
            app.update();
            assert!((magnification(&mut app) - original).abs() < 1e-4);
        }
        settings(&mut app, |s| {
            s.original_zoom = false;
            s.smooth_zoom = false;
        });
        app.update();
        assert!((magnification(&mut app) - usual).abs() < 1e-3);
        scroll(&mut app, 1.);
        assert!((magnification(&mut app) - 1.5 * usual).abs() < 1e-3);
        scroll(&mut app, -1.);
    }
}

/// The classic interface is 1024×768 enlarged as a whole on any screen, all
/// its controls on it and answering where they are drawn.
#[test]
#[ignore = "Requires original assets; the classic interface, without a window"]
fn the_classic_interface_keeps_its_proportions_and_its_controls() {
    let on = Settings {
        classic_interface: true,
        ..Settings::default()
    };
    for (w, h, factor) in [
        (1024., 768., 1.),
        (1280., 720., 0.9375),
        (1920., 1080., 1.40625),
        (2560., 1440., 1.875),
        (1280., 1024., 1.25),
        (2048., 1536., 2.),
    ] {
        let s = Surface {
            physical: Vec2::new(w, h),
            dpi: 1.,
        };
        let hud = hud_layout(s, &on);
        assert_eq!(hud.factor, factor, "{w}x{h}");
        assert_eq!(hud.crisp, factor.fract() == 0.);
        assert!(hud.size.x >= 1024. && hud.size.y >= 768., "{:?}", hud.size);
        assert!(hud.size.x == 1024. || hud.size.y == 768., "{:?}", hud.size);
    }
    let root = test_root("brisk-classic");
    let mut app = game(&root);
    for side in [0, 1] {
        settings(&mut app, |s| {
            s.classic_interface = true;
            s.layout = side;
        });
        let window = window_of(&mut app);
        let s = surface(&app, window);
        let hud = hud_layout(s, &app.world().resource::<MenuState>().settings);
        let (w, h) = (hud.size.x as i32, hud.size.y as i32);
        let game = app.world().resource::<Game>();
        // At its own size it is the original's picture, point by point.
        let art = game
            .classic
            .background(1024, 768, retzar::hud::PanelSide::from(side), true);
        let name = ["SCREEN 1024 RIGHT", "SCREEN 1024 LEFT"][side];
        let picture = game.classic.art_1024(side == 1);
        assert_eq!((picture.width, picture.height), (1024, 768));
        // The map shows where the picture is green.
        let green = &picture.rgba[(300 * 1024 + 512) * 4..][..3];
        let off = (art.rgba.chunks_exact(4).zip(picture.rgba.chunks_exact(4)))
            .filter(|(a, b)| if a[3] == 0 { b[..3] != *green } else { a != b })
            .count();
        // (Under the bar the original's picture has a speck of ten pixels.)
        assert!(off <= 10, "{name}: {off}");
        // The menu, diplomacy and chat buttons answer where they are.
        for (action, panel) in [
            (
                hud::HudAction::Panel(hud::Panel::Diplomacy),
                Some(hud::Panel::Diplomacy),
            ),
            (hud::HudAction::Chat, Some(hud::Panel::Chat(false))),
        ] {
            app.world_mut()
                .resource_mut::<MissionUi>()
                .hud
                .set_panel(None);
            regressions::regression_hud_click(&mut app, window, action);
            assert_eq!(
                app.world().resource::<MissionUi>().hud.panel,
                panel,
                "{w}x{h}"
            );
            app.world_mut()
                .resource_mut::<MissionUi>()
                .hud
                .set_panel(None);
        }
    }
}

/// The arrows in the chat window write the lines sent again, older and newer,
/// and the map does not scroll with them.
#[test]
#[ignore = "Requires original assets; types in the chat window, without a window"]
fn the_arrows_walk_the_chat_lines_sent() {
    let root = test_root("brisk-chat");
    let mut app = game(&root);
    let key = |app: &mut App, code: KeyCode, logical: Key, text: Option<&str>| {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(code);
        app.world_mut().write_message(KeyboardInput {
            key_code: code,
            logical_key: logical,
            state: ButtonState::Pressed,
            text: text.map(Into::into),
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(code);
        keys.clear();
        drop(keys);
        app.update();
    };
    let open = |app: &mut App| {
        app.world_mut()
            .resource_mut::<MissionUi>()
            .hud
            .set_panel(Some(hud::Panel::Chat(false)));
        app.update();
    };
    let typed = |app: &App| app.world().resource::<MissionUi>().hud.chat.text.clone();
    let say = |app: &mut App, line: &str| {
        for c in line.chars() {
            let c = c.to_string();
            key(
                app,
                KeyCode::KeyA,
                Key::Character(c.as_str().into()),
                Some(&c),
            );
        }
    };
    open(&mut app);
    // Nothing sent yet: the arrow leaves what is being written.
    say(&mut app, "ola");
    key(&mut app, KeyCode::ArrowDown, Key::ArrowDown, None);
    assert_eq!(typed(&app), "ola");
    key(&mut app, KeyCode::Enter, Key::Enter, None);
    assert!(app.world().resource::<MissionUi>().hud.panel.is_none());
    open(&mut app);
    assert_eq!(typed(&app), "");
    let center = app.world().resource::<MapView>().center;
    key(&mut app, KeyCode::ArrowDown, Key::ArrowDown, None);
    assert_eq!(typed(&app), "ola");
    assert_eq!(
        app.world().resource::<MapView>().center,
        center,
        "the map scrolled"
    );
    // It can be corrected and sent, and an empty line does not lose it.
    say(&mut app, "s");
    key(&mut app, KeyCode::Enter, Key::Enter, None);
    open(&mut app);
    key(&mut app, KeyCode::Enter, Key::Enter, None);
    open(&mut app);
    key(&mut app, KeyCode::ArrowDown, Key::ArrowDown, None);
    assert_eq!(typed(&app), "olas");
    let up = |app: &mut App| key(app, KeyCode::ArrowUp, Key::ArrowUp, None);
    let down = |app: &mut App| key(app, KeyCode::ArrowDown, Key::ArrowDown, None);
    // Up goes back to the first and stops; Down comes to the last and stops.
    for (back, line) in [
        (true, "ola"),
        (true, "ola"),
        (false, "olas"),
        (false, "olas"),
    ] {
        if back {
            up(&mut app)
        } else {
            down(&mut app)
        }
        assert_eq!(typed(&app), line);
    }
    key(&mut app, KeyCode::Enter, Key::Enter, None);
    // Up opens on the last one too; what was being written is not lost.
    open(&mut app);
    say(&mut app, "eh");
    for (back, line) in [
        (true, "olas"),
        (true, "ola"),
        (false, "olas"),
        (false, "eh"),
        (false, "olas"),
    ] {
        if back {
            up(&mut app)
        } else {
            down(&mut app)
        }
        assert_eq!(typed(&app), line);
    }
    assert_eq!(
        app.world().resource::<MapView>().center,
        center,
        "the map scrolled"
    );
    let _ = std::fs::remove_dir_all(root);
}

/// The classic interface changes the game's screen alone: every menu, page
/// and window keeps its look, its place and its size.
#[test]
#[ignore = "Requires original assets; the menus with the classic interface, without a window"]
fn the_classic_interface_leaves_the_menus_as_they_are() {
    let root = test_root("brisk-menus");
    let mut app = game(&root);
    let window = window_of(&mut app);
    let s = surface(&app, window);
    let looks = |app: &mut App, classic: bool| {
        settings(app, |s| s.classic_interface = classic);
        let mut menu = app.world_mut().resource_mut::<MenuState>();
        let before = menu.screen;
        let mut out = vec![format!("{}", menu.shows_windows())];
        for screen in Screen::ALL {
            menu.screen = screen;
            let c = view::canvas_layout(s, &menu);
            out.push(format!(
                "{screen:?} {} {} {:?} {:?} {}",
                menu.shows_definitive(),
                c.factor,
                c.size,
                c.origin,
                c.crisp
            ));
        }
        menu.screen = before;
        out
    };
    let usual = looks(&mut app, false);
    assert_eq!(looks(&mut app, true), usual);
    let _ = std::fs::remove_dir_all(root);
}

/// Both options are switched in the menu, applied, and still on when the game
/// starts again.
#[test]
#[ignore = "Requires original assets; the options kept on disk, without a window"]
fn the_new_options_are_kept_after_a_restart() {
    use retzar::menu::OptionKey;
    let root = test_root("brisk-options");
    let mut app = game(&root);
    let file = root.join("settings.json");
    for on in [true, false] {
        let act = |app: &mut App, a: Action| {
            app.world_mut()
                .resource_mut::<MenuState>()
                .activate(a)
                .unwrap();
            app.update();
        };
        act(&mut app, Action::Open(Screen::Options));
        act(&mut app, Action::Change(OptionKey::OriginalZoom, 1));
        act(&mut app, Action::Change(OptionKey::ClassicInterface, 1));
        act(&mut app, Action::Apply);
        act(&mut app, Action::Back);
        let (kept, warning) = Settings::load_or_default(&file);
        assert!(warning.is_none());
        assert_eq!((kept.original_zoom, kept.classic_interface), (on, on));
    }
    // Settings of an older version have neither: both are off.
    std::fs::write(&file, b"{\"language\":4}").unwrap();
    let (old, warning) = Settings::load_or_default(&file);
    assert!(warning.is_none() && !old.original_zoom && !old.classic_interface);
    let _ = std::fs::remove_dir_all(root);
}
