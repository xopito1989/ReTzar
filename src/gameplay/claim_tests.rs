//! The three states of a building that may change hands (rules of version
//! 23): of a kingdom, which only the peasants' Capture takes; of the nature
//! «Capturar» and still nobody's, which goes to the first unit that comes a
//! cell from it; and once taken that way, a building like the first.

use super::fix_tests::Table;
use super::save_stress_tests::round_trip;
use super::*;

fn class_of(name: &str) -> usize {
    CLASSES.iter().position(|&s| s == name).unwrap()
}
/// A finished building of owner 9 as a map brings it, waiting to be taken.
fn nobodys(t: &mut Table, class: usize, at: [u16; 2]) -> usize {
    let b = finished(t, class, 9, at);
    hold_prisoners(&mut t.sim, &mut t.m, &t.lib);
    assert!(t.sim.gameplay.actors[b].unclaimed);
    b
}
fn finished(t: &mut Table, class: usize, owner: u8, at: [u16; 2]) -> usize {
    let b = t.put(class, owner, 1, at);
    let o = &mut t.m.objects[b];
    o.flags &= !FLAG_CONSTRUCTION;
    o.health = o.max_health;
    b
}
/// A unit that stays where it is put.
fn still(t: &mut Table, class: usize, owner: u8, at: [u16; 2]) -> usize {
    let u = t.put(class, owner, 1, at);
    // Of any civilization, also one that does not train it.
    t.m.objects[u].health = t.m.objects[u].health.max(50);
    t.sim.gameplay.actors[u].stance = 2;
    u
}
fn gone(t: &mut Table, u: usize) {
    vanish(&mut t.sim, &mut t.m, u);
}
fn owner(t: &Table, b: usize) -> u8 {
    t.m.objects[b].owner
}
/// Foot, horse, archers, peasants, priests, machines and beasts.
const UNITS: [&str; 9] = [
    "footman",
    "knight",
    "chariot",
    "archer",
    "longbowman",
    "peon",
    "monk",
    "catapult",
    "trader",
];
fn units() -> Vec<usize> {
    let known: Vec<usize> = UNITS
        .iter()
        .filter_map(|n| CLASSES.iter().position(|s| s == n))
        .collect();
    assert!(known.len() >= 6, "{known:?}");
    known
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_building_of_a_kingdom_is_never_taken_by_walking_up_to_it() {
    for building in ["house", "castle", "tower_wood", "barrack", "farm"] {
        let Some(class) = CLASSES.iter().position(|&s| s == building) else {
            continue;
        };
        let mut t = Table::new(1);
        let b = finished(&mut t, class, 2, [30, 30]);
        assert!(!t.sim.gameplay.actors[b].unclaimed);
        for (k, class) in units().into_iter().enumerate() {
            // Peaceful, so that nobody pulls it down meanwhile.
            let u = still(&mut t, class, 1, [28, 28 + 2 * (k as u16 % 3)]);
            t.sim.gameplay.actors[u].hold_fire = true;
            t.ticks(30);
            assert_eq!(owner(&t, b), 2, "{building} by {}", CLASSES[class]);
            gone(&mut t, u);
        }
        // The loader's pass changes nothing in it.
        hold_prisoners(&mut t.sim, &mut t.m, &t.lib);
        assert!(!t.sim.gameplay.actors[b].unclaimed);
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_building_of_nobody_goes_to_whoever_comes_a_cell_from_it() {
    for building in [
        "house",
        "castle",
        "tower_wood",
        "barrack",
        "wall_stone",
        "bridge",
    ] {
        let Some(class) = CLASSES.iter().position(|&s| s == building) else {
            continue;
        };
        for unit in units() {
            let mut t = Table::new(1);
            let b = nobodys(&mut t, class, [30, 30]);
            let r = movement::footprint_rect(&t.lib, &t.m.objects[b]);
            let [w, h] = {
                let probe = t.put(unit, 1, 1, [5, 50]);
                let size = footprint(&t.lib, &t.m.objects[probe]).map(|n| n as i32);
                gone(&mut t, probe);
                size
            };
            // From every side and corner, `d` cells away.
            let round = |d: i32| {
                [
                    [r[0] - d - w + 1, r[1]],
                    [r[2] + d, r[3]],
                    [r[0], r[1] - d - h + 1],
                    [r[2], r[3] + d],
                    [r[0] - d - w + 1, r[1] - d - h + 1],
                    [r[2] + d, r[3] + d],
                ]
                .map(|p| [p[0] as u16, p[1] as u16])
            };
            let what = format!("{building} by {}", CLASSES[unit]);
            for at in round(2) {
                let u = still(&mut t, unit, 1, at);
                t.ticks(24);
                assert_eq!(owner(&t, b), 9, "{what} from {at:?}");
                gone(&mut t, u);
            }
            for at in round(1) {
                let u = still(&mut t, unit, 1, at);
                t.ticks(4);
                assert_eq!(owner(&t, b), 1, "{what} from {at:?}");
                assert!(!t.sim.gameplay.actors[b].unclaimed);
                gone(&mut t, u);
                // Nobody's again for the next side.
                t.m.objects[b].owner = 9;
                hold_prisoners(&mut t.sim, &mut t.m, &t.lib);
            }
        }
    }
}

/// The plain order to walk there is enough, and it goes to the kingdom of
/// who walks.
#[test]
#[ignore = "Requires the installed original game archives"]
fn it_is_taken_on_arriving_by_the_kingdom_of_who_arrives() {
    let mut t = Table::new(1);
    let b = nobodys(&mut t, class_of("house"), [30, 30]);
    let u = t.put(class::FOOTMAN, 2, 1, [22, 30]);
    let order = super::tests::request("move", vec![u], [29, 30], None);
    t.m.viewer = Some(2);
    t.order(&order).unwrap();
    let mut before = 0;
    while owner(&t, b) == 9 && before < 400 {
        t.ticks(1);
        before += 1;
    }
    assert_eq!(owner(&t, b), 2);
    assert_eq!(t.at(u), [29, 30]);
    // Who rides inside something, and a kingdom the map forbids it, take none.
    let mut t = Table::new(1);
    let b = nobodys(&mut t, class_of("house"), [30, 30]);
    t.sim.gameplay.no_rescue.insert(1);
    let u = still(&mut t, class::FOOTMAN, 1, [29, 30]);
    t.ticks(20);
    assert_eq!(owner(&t, b), 9);
    t.sim.gameplay.no_rescue.clear();
    t.sim.objects[u].holder = Some(0);
    t.ticks(8);
    assert_eq!(owner(&t, b), 9);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn it_happens_once_and_then_only_the_peasants_capture_takes_it() {
    let mut t = Table::new(1);
    let b = nobodys(&mut t, class_of("house"), [40, 30]);
    let u = still(&mut t, class::PEON, 2, [39, 30]);
    t.ticks(4);
    assert_eq!(owner(&t, b), 2);
    gone(&mut t, u);
    // Others beside it, for a long while: it stays whose it is.
    for class in units() {
        let u = still(&mut t, class, 1, [39, 31]);
        t.sim.gameplay.actors[u].hold_fire = true;
        t.ticks(20);
        assert_eq!(owner(&t, b), 2, "{}", CLASSES[class]);
        gone(&mut t, u);
    }
    // Peasants told to capture it wear its resistance down, as always: one
    // alone cannot against what the house gets back, five can.
    let men: Vec<usize> = (0..5)
        .map(|k| t.put(class::PEON, 1, 1, [37 + k % 2, 28 + k]))
        .collect();
    let act = right_click(
        &t.sim,
        &t.m,
        &t.g,
        &t.lib,
        &t.c,
        men[0],
        Some(b),
        Some([40, 30]),
    );
    assert_eq!(act, "capture");
    t.click_on(&men, b);
    assert_eq!(
        t.sim.gameplay.actors[men[0]].intent,
        Some(Intent::Capture(b))
    );
    let start = t.sim.objects[b].resistance;
    assert!(start > 0);
    let (mut least, mut waited) = (start, 0);
    while owner(&t, b) == 2 && waited < 6000 {
        least = least.min(t.sim.objects[b].resistance);
        t.ticks(1);
        waited += 1;
    }
    assert_eq!(owner(&t, b), 1);
    assert!(least < start / 2 && waited > 40, "{start} {least} {waited}");
    assert!(!t.sim.gameplay.actors[b].unclaimed);
    // Nor does it go back by standing there.
    for man in men {
        gone(&mut t, man);
    }
    let u = still(&mut t, class::FOOTMAN, 2, [39, 31]);
    t.sim.gameplay.actors[u].hold_fire = true;
    t.ticks(40);
    assert_eq!(owner(&t, b), 1);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_save_keeps_whether_it_was_taken() {
    let mut t = Table::new(1);
    let (one, two) = (class_of("house"), class_of("barrack"));
    let (a, b) = (
        nobodys(&mut t, one, [30, 30]),
        nobodys(&mut t, two, [40, 40]),
    );
    let u = still(&mut t, class::FOOTMAN, 1, [29, 30]);
    t.ticks(8);
    gone(&mut t, u);
    assert_eq!([owner(&t, a), owner(&t, b)], [1, 9]);
    let selection = crate::menu::Selection::Random { side: 64, seed: 1 };
    let (g, m, sim) = round_trip(&t.g, &t.m, &t.sim, selection).unwrap();
    (t.g, t.m, t.sim) = (g, m, sim);
    let state = |t: &Table| [a, b].map(|k| t.sim.gameplay.actors[k].unclaimed);
    assert_eq!(state(&t), [false, true]);
    still(&mut t, class::FOOTMAN, 2, [29, 30]);
    still(&mut t, class::FOOTMAN, 2, [39, 40]);
    t.ticks(8);
    assert_eq!([owner(&t, a), owner(&t, b)], [1, 2]);
    assert_eq!(state(&t), [false, false]);
    // A save from before has no such mark, reads without it, and its game
    // goes on by its own rules.
    let mut old = serde_json::to_value(&t.sim).unwrap();
    let actors = old["gameplay"]["actors"].as_array_mut().unwrap();
    for a in actors {
        a.as_object_mut().unwrap().remove("unclaimed");
    }
    old["gameplay"]["rules"] = 22.into();
    let sim: Simulation = serde_json::from_value(old).unwrap();
    assert!(!sim.gameplay.restored() && sim.gameplay.actors.iter().all(|a| !a.unclaimed));
}

/// Two computers of a network game, one of which loads it from a save now and
/// then, see the same buildings change hands at the same step.
#[test]
#[ignore = "Requires the installed original game archives"]
fn two_computers_agree_on_who_takes_what() {
    let table = || {
        let mut t = Table::new(1);
        for k in 0..5u16 {
            nobodys(&mut t, class_of("house"), [14 + 8 * k, 30]);
        }
        let (mut one, mut two) = (Vec::new(), Vec::new());
        for k in 0..6u16 {
            one.push(t.put(class::FOOTMAN, 1, 1, [16 + 6 * k, 20]));
            two.push(t.put(class::FOOTMAN, 2, 1, [16 + 6 * k, 40]));
        }
        t.m.diplomacy[1] = 0x41;
        t.m.diplomacy[8] = 0x41;
        t.m.viewer = Some(1);
        t.order(&super::tests::request("move", one, [50, 33], None))
            .unwrap();
        t.m.viewer = Some(2);
        t.order(&super::tests::request("move", two, [14, 28], None))
            .unwrap();
        t
    };
    let (mut a, mut b) = (table(), table());
    (a.m.network, b.m.network) = (true, true);
    (a.m.viewer, b.m.viewer) = (Some(1), Some(2));
    for step in 0..800 {
        if step % 61 == 30 {
            b.sim = serde_json::from_slice(&serde_json::to_vec(&b.sim).unwrap()).unwrap();
            b.m = serde_json::from_slice(&serde_json::to_vec(&b.m).unwrap()).unwrap();
        }
        a.ticks(1);
        b.ticks(1);
        assert_eq!(
            fingerprint(&a.sim, &a.m),
            fingerprint(&b.sim, &b.m),
            "at step {step}"
        );
    }
    let owners: Vec<u8> = (a.m.objects.iter())
        .filter(|o| o.class == class_of("house"))
        .map(|o| o.owner)
        .collect();
    assert!(owners.iter().any(|&o| o != 9), "{owners:?}");
}

/// A building the map's script brings in is nobody's too.
#[test]
#[ignore = "Requires the installed original game archives"]
fn the_loader_marks_only_the_buildings_of_that_nature() {
    let mut t = Table::new(1);
    let house = class_of("house");
    let mine = finished(&mut t, house, 1, [20, 40]);
    let theirs = finished(&mut t, house, 2, [30, 40]);
    // Owner 10, «Naturaleza», is another thing.
    let wild = finished(&mut t, house, 10, [40, 40]);
    let free = finished(&mut t, house, 9, [50, 40]);
    hold_prisoners(&mut t.sim, &mut t.m, &t.lib);
    let marks = [mine, theirs, wild, free].map(|b| t.sim.gameplay.actors[b].unclaimed);
    assert_eq!(marks, [false, false, false, true]);
    // By older rules nobody is.
    t.sim.gameplay.actors[free].unclaimed = false;
    t.sim.gameplay.rules = 22;
    hold_prisoners(&mut t.sim, &mut t.m, &t.lib);
    assert!(!t.sim.gameplay.actors[free].unclaimed);
}
