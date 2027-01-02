//! The three panels of the original, what F12 keeps of them, the notices and
//! the keys of the buildings.
use super::*;
use crate::assets::Edition;

const SIZES: [(i32, i32); 11] = [
    (800, 600),
    (1024, 768),
    (1067, 600),
    (960, 600),
    (800, 640),
    (1280, 720),
    (1366, 768),
    (1600, 900),
    (1920, 1080),
    (2560, 1080),
    (3840, 2160),
];
fn apart(a: Rect, b: Rect) -> bool {
    a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y
}

#[test]
fn every_panel_keeps_its_controls_apart_on_every_screen() {
    for (width, height) in SIZES {
        for panel in [PanelSide::Right, PanelSide::Left, PanelSide::Bottom] {
            let l = Layout {
                width,
                height,
                panel,
            };
            let all: Vec<Rect> = l.controls().collect();
            let view = l.play();
            for (k, a) in all.iter().enumerate() {
                assert!(
                    a.x >= 0 && a.y >= 0 && a.x + a.w <= width && a.y + a.h <= height,
                    "{panel:?} {width}x{height}: {a:?}"
                );
                assert!(
                    apart(*a, view),
                    "{panel:?} {width}x{height}: {a:?} on {view:?}"
                );
                for b in &all[k + 1..] {
                    // The page arrows lie on the frame of the selection.
                    if apart(*a, *b) || l.arrows().contains(b) {
                        continue;
                    }
                    panic!("{panel:?} {width}x{height}: {a:?} and {b:?}");
                }
            }
        }
    }
}

#[test]
fn notices_take_turns_and_none_is_lost_or_covers_another() {
    let mut b = Bulletins::default();
    b.post("one".into(), false, 0.);
    assert_eq!(b.lines(), ["one"]);
    assert!(!b.update(4.9));
    assert!(b.update(5.));
    assert!(b.lines().is_empty());
    // Twelve at once: each is read a while, in order.
    for k in 0..12 {
        b.post(format!("{k}"), false, 10.);
    }
    assert_eq!(b.lines(), ["0", "1", "2", "3", "4"]);
    let mut seen: BTreeMap<String, f32> = BTreeMap::new();
    let mut now = 10.;
    while !b.lines().is_empty() {
        assert!(b.lines().len() <= Bulletins::LINES);
        for t in b.lines() {
            *seen.entry(t.to_owned()).or_default() += 0.1;
        }
        now += 0.1;
        b.update(now);
        assert!(now < 60.);
    }
    assert_eq!(seen.len(), 12);
    assert!(seen.values().all(|t| *t >= 1.4), "{seen:?}");
    // Fields and walls in a row are one line that stays.
    for k in 0..6 {
        b.post("field".into(), true, 100. + k as f32);
    }
    assert_eq!(b.lines(), ["field"]);
    b.update(109.);
    assert_eq!(b.lines(), ["field"]);
    // Two peasants are two lines.
    b.post("peasant".into(), false, 109.);
    b.post("peasant".into(), false, 109.);
    assert_eq!(b.lines(), ["field", "peasant", "peasant"]);
}

/// From the building menu and from each of its categories the key of every
/// building leads to it: its page, the peasant still selected.
#[test]
#[ignore = "Requires the game data (TZAR_DATA_ROOT) and ReTzar-extra.dat"]
fn the_keys_of_the_buildings_work_from_every_category() {
    let original = GameAssets::open(crate::vfs::test_root()).unwrap();
    for edition in [Edition::Original, Edition::Revised] {
        let assets = original.of_edition(edition).unwrap();
        let mut skin = HudSkin::load(&original).unwrap();
        skin.play(&assets).unwrap();
        let locale = MenuSkin::load(&original).unwrap().locale;
        for civ in 1..=3u8 {
            let mut w = crate::test_game::open(&original, 2, Default::default());
            let sim = w.sim;
            let i = (w.m.objects.iter())
                .position(|o| o.owner == w.m.player() && o.class == class::PEON)
                .unwrap();
            w.m.objects[i].civilization = civ;
            w.m.kingdoms[0].civilization = civ;
            w.m.simulation = Some(sim);
            let list = |s: &HudState| commands(&skin, &locale, s, &w.m, &w.lib);
            let mut state = HudState {
                selected: vec![i],
                ..Default::default()
            };
            let build = (list(&state).into_iter())
                .find_map(|c| {
                    c.submenu
                        .filter(|m| skin.menus.get(m, "capturekeys").is_some())
                })
                .expect("the menu of the buildings");
            state.command_history = vec![None];
            state.command_menu = Some(build.clone());
            let categories: Vec<String> =
                list(&state).into_iter().filter_map(|c| c.submenu).collect();
            assert!(categories.len() > 1, "{civ}");
            // Every building with its key.
            let mut all: Vec<(String, String, String)> = Vec::new();
            for m in std::iter::once(&build).chain(&categories) {
                let mut s = state.clone();
                if *m != build {
                    s.command_history.push(Some(build.clone()));
                    s.command_menu = Some(m.clone());
                }
                for c in list(&s) {
                    if c.submenu.is_none() && !c.hotkey.is_empty() {
                        all.push((m.clone(), c.order.clone(), c.hotkey.clone()));
                    }
                }
            }
            assert!(all.len() > 12, "{civ}: {}", all.len());
            let mut clash = Vec::new();
            for m in std::iter::once(&build).chain(&categories) {
                let mut s = state.clone();
                if *m != build {
                    s.command_history.push(Some(build.clone()));
                    s.command_menu = Some(m.clone());
                }
                let here = list(&s);
                let elsewhere = captured_commands(&skin, &locale, &s, &w.m, &w.lib);
                for (home, order, key) in &all {
                    let key = crate::keys::command_key(key);
                    let is = |c: &Command| crate::keys::command_key(&c.hotkey) == key;
                    if let Some(c) = here.iter().find(|c| is(c)) {
                        if c.order != *order {
                            clash.push(format!("{m}: {key} = {} / {order} of {home}", c.order));
                        }
                        continue;
                    }
                    let c = elsewhere.iter().find(|c| is(&c.command)).unwrap();
                    if c.command.order != *order {
                        clash.push(format!(
                            "{m}: {key} = {} / {order} of {home}",
                            c.command.order
                        ));
                        continue;
                    }
                    let mut t = s.clone();
                    c.open(&mut t);
                    assert_eq!(t.command_menu.as_ref(), Some(home));
                    assert_eq!(t.selected, [i]);
                    // Its button is there, with the same key.
                    assert!(list(&t).iter().any(|c| c.order == *order), "{order}");
                }
            }
            println!(
                "{edition:?} {civ}: {} buildings, {} clashes",
                all.len(),
                clash.len()
            );
            clash.sort();
            clash.dedup();
            for c in &clash {
                println!("  {c}");
            }
            assert!(clash.is_empty());
        }
    }
}

/// What is shown is what is charged, in both versions of the game.
#[test]
#[ignore = "Requires the game data (TZAR_DATA_ROOT) and ReTzar-extra.dat"]
fn the_price_of_the_arab_peasant_is_shown_as_charged() {
    let original = GameAssets::open(crate::vfs::test_root()).unwrap();
    for edition in [Edition::Original, Edition::Revised] {
        let assets = original.of_edition(edition).unwrap();
        let mut skin = HudSkin::load(&original).unwrap();
        skin.play(&assets).unwrap();
        let locale = MenuSkin::load(&original).unwrap().locale;
        let label = locale.label("viewmsg", "Food");
        let known = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        for (list, civ, food) in [
            (known(&[]), 2, 50),
            (known(&["te_feudalism"]), 2, 40),
            (known(&["te_feudalism", "te_slavery"]), 2, 32),
            (known(&["te_feudalism", "te_slavery"]), 1, 40),
            (known(&["te_feudalism"]), 3, 32),
            (known(&["te_feudalism", "te_slavery"]), 3, 32),
        ] {
            let name = ["", "euro", "arab", "asia"][civ as usize];
            let priced = crate::gameplay::known_for_price(true, civ, &list);
            let text = skin.researched_cost_text(&locale, name, "peon", &priced);
            assert_eq!(text, Some(format!("{label}:{food}")), "{civ} {list:?}");
        }
    }
}
