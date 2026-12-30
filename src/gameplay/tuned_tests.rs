//! The rules of version 22: gates, sharing, resources without end, what is
//! invisible, captures, teaching, healing, ships and gatherings.

use super::fix_tests::Table;
use super::travel_tests::{Field, TREE};
use super::*;

const PRIEST: usize = class::PRIEST;

fn class_of(name: &str) -> usize {
    CLASSES
        .iter()
        .position(|&s| s == name)
        .unwrap_or(CLASSES.len())
}

fn req(order: &str, i: usize, target: Option<usize>, cell: [u16; 2]) -> Request {
    Request {
        order: order.into(),
        selected: vec![i],
        cell: Some(cell),
        target,
        ..Default::default()
    }
}
/// Water on every cell of the rect, its corners included.
fn flood(t: &mut Table, r: [usize; 4]) {
    for y in r[1]..=r[3] {
        for x in r[0]..=r[2] {
            t.g.cells[y * t.g.side + x] = 0;
        }
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_wooden_gate_wants_dry_land() {
    let mut t = Table::new(1);
    flood(&mut t, [30, 20, 40, 40]);
    let by = t.m.objects[1].clone();
    let fits = |t: &mut Table, order: &str, p: [u16; 2], way: u8| {
        let probe = building_at(&t.lib, &t.c, &by, order, p, way).unwrap();
        t.m.simulation = Some(t.sim.clone());
        can_place(&t.g, &t.m, &t.lib, &probe)
    };
    for way in 0..4 {
        assert!(fits(&mut t, "gate_wood", [20, 30], way), "land {way}");
        assert!(!fits(&mut t, "gate_wood", [35, 30], way), "water {way}");
        // Half of it over the shore.
        assert!(!fits(&mut t, "gate_wood", [30, 30], way), "edge {way}");
    }
    // The order itself is refused too, and nothing is paid for it.
    let before = t.m.kingdoms[0].resources;
    let n = t.m.objects.len();
    let _ = t.order(&req("gate_wood", 1, None, [35, 30]));
    t.ticks(40);
    assert_eq!((t.m.kingdoms[0].resources, t.m.objects.len()), (before, n));
    // The bridge still goes over water.
    assert!(fits(&mut t, "bridge", [35, 30], 0));
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_bridge_turns_and_opens_its_way() {
    for way in 0..2u8 {
        let mut t = Table::new(1);
        let by = t.m.objects[1].clone();
        let probe = building_at(&t.lib, &t.c, &by, "bridge", [32, 32], way).unwrap();
        let [w, h] = footprint(&t.lib, &probe);
        // Water under its deck alone, land at both ends and more water
        // beside it all along the map.
        if w > h {
            flood(
                &mut t,
                [probe.x as usize + 1, 0, probe.x as usize + w - 2, 63],
            );
        } else {
            flood(
                &mut t,
                [0, probe.y as usize + 1, 63, probe.y as usize + h - 2],
            );
        }
        t.m.simulation = Some(t.sim.clone());
        assert!(can_place(&t.g, &t.m, &t.lib, &probe));
        // The pointer stays over its middle whichever way it lies.
        assert_eq!([probe.x + w as u16 / 2, probe.y + h as u16 / 2], [32, 32]);
        let j = lay_site(
            &mut t.sim,
            &mut t.m,
            &t.lib,
            &t.c,
            &by,
            class::BRIDGE,
            [probe.x, probe.y],
            way,
        )
        .unwrap();
        assert_eq!(footprint(&t.lib, &t.m.objects[j]), [w, h]);
        assert_eq!(t.sim.objects[j].size, Some([w as u8, h as u8]));
        // A soldier's right click on it gives no order at all.
        let (from, to) = if w > h {
            ([probe.x - 3, 32], [probe.x + w as u16 + 3, 32])
        } else {
            ([32, probe.y - 3], [32, probe.y + h as u16 + 3])
        };
        let walker = t.put(class::FOOTMAN, 1, 1, from);
        t.click(&[walker], Some(j), [32, 32]);
        assert_eq!(t.sim.gameplay.actors[walker].intent, None);
        // A peasant's builds it.
        t.click(&[1], Some(j), [32, 32]);
        assert_eq!(t.sim.gameplay.actors[1].intent, Some(Intent::Build(j)));
        complete_site(&mut t.sim, &mut t.m, &t.lib, j);
        t.click(&[walker], None, to);
        t.ticks(600);
        assert_eq!(t.at(walker), to.map(i32::from), "way {way}");
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn only_real_allies_share() {
    let mut t = Table::new(1);
    let mut row: [u32; 8] = t.m.diplomacy[..8].try_into().unwrap();
    // An enemy gets nothing, whatever is sent.
    row[1] = 0x10 | 7;
    change_diplomacy(&mut t.sim, &mut t.m, 1, row);
    assert_eq!(t.m.diplomacy[1] & 7, 0);
    // Nor one who does not hold the alliance too.
    row[1] = 0x40 | 7;
    change_diplomacy(&mut t.sim, &mut t.m, 1, row);
    assert_eq!(t.m.diplomacy[1] & 7, 0, "{:x}", t.m.diplomacy[1]);
    // Both allies: what each grants.
    let mut other: [u32; 8] = t.m.diplomacy[8..16].try_into().unwrap();
    other[0] = 0x40;
    change_diplomacy(&mut t.sim, &mut t.m, 2, other);
    change_diplomacy(&mut t.sim, &mut t.m, 1, row);
    assert_eq!(t.m.diplomacy[1], 0x47);
    // The other breaks it: nothing is shared any more.
    other[0] = 0x10;
    change_diplomacy(&mut t.sim, &mut t.m, 2, other);
    assert_eq!((t.m.diplomacy[1] & 7, t.m.diplomacy[8] & 7), (0, 0));
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn resources_without_end_pay_for_anything() {
    let mut t = Table::new(1);
    t.m.game_rules.game_type = 1;
    t.m.game_rules.resource_level = 2;
    t.m.kingdoms[0].resources = [10; 4];
    let before = t.m.kingdoms[0].resources;
    let n = t.m.objects.len();
    t.order(&req("e_house", 1, None, [30, 30])).unwrap();
    t.ticks(400);
    assert!(t.m.objects.len() > n, "the house is laid");
    // Nothing leaves the stock nor enters it, and it is never a sum that
    // could run over.
    assert_eq!(t.m.kingdoms[0].resources, before);
    assert_eq!(purse(&t.m, 1), [u32::MAX; 4]);
    credit(&mut t.m, 1, [u32::MAX; 4]);
    assert_eq!(t.m.kingdoms[0].resources, before);
    for level in [0, 1] {
        t.m.game_rules.resource_level = level;
        assert_ne!(purse(&t.m, 1), [u32::MAX; 4]);
    }
}

/// An enemy ninja that nobody but its own side sees.
fn cloaked(t: &mut Table, cell: [u16; 2]) -> usize {
    let j = t.put(class::NINJA, 2, 3, cell);
    t.sim.gameplay.actors[j].effect_until = u64::MAX;
    t.sim.gameplay.actors[j].stance = 2;
    t.ticks(1);
    j
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn what_is_invisible_is_not_there_for_the_enemy() {
    let mut t = Table::new(1);
    let guard = t.put(class::FOOTMAN, 1, 1, [32, 30]);
    let ninja = cloaked(&mut t, [35, 30]);
    assert!(hidden_from(&t.sim, &t.m, 1, ninja) && !hidden_from(&t.sim, &t.m, 2, ninja));
    assert!(t.sim.unseen(&t.m, ninja));
    assert!(!t.sim.shown(&t.m, ninja) && !t.sim.at_hand(&t.m, ninja));
    assert!(!target_known(&t.sim, &t.m, 1, ninja));
    let _ = t.order(&req("attack", guard, Some(ninja), [35, 30]));
    t.ticks(100);
    assert_eq!(t.sim.gameplay.actors[guard].intent, None);
    assert_eq!(t.m.objects[ninja].health, t.m.objects[ninja].max_health);
    // For an ally it is there, invisible as it is.
    t.ally(0);
    assert!(!hidden_from(&t.sim, &t.m, 1, ninja) && t.sim.shown(&t.m, ninja));
    assert!(t.sim.gameplay.actors[ninja].effect_until > t.sim.ticks);
    t.m.diplomacy[1] = 0x10;
    t.m.diplomacy[8] = 0x10;
    assert!(t.sim.unseen(&t.m, ninja));
    // A look at the whole map shows it.
    t.sim.unveiled = true;
    assert!(t.sim.shown(&t.m, ninja));
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_spy_finds_them_from_wherever_it_is() {
    let mut t = Table::new(1);
    let ninjas = [[33, 30], [34, 32], [33, 34]].map(|p| cloaked(&mut t, p));
    let far = cloaked(&mut t, [60, 60]);
    let spy = t.put(class::SPY, 1, 1, [30, 32]);
    let seen = |t: &Table| ninjas.map(|j| !hidden_from(&t.sim, &t.m, 1, j));
    t.ticks(1);
    assert_eq!(seen(&t), [true; 3]);
    assert!(hidden_from(&t.sim, &t.m, 1, far));
    // They stay invisible for the rest, and the spy's kingdom may fight them.
    assert!(
        ninjas
            .iter()
            .all(|&j| t.sim.gameplay.actors[j].effect_until > t.sim.ticks)
    );
    assert!(target_known(&t.sim, &t.m, 1, ninjas[0]));
    // It goes: they are lost again. It comes back: found again.
    position(&mut t.m.objects[spy], [8, 50]);
    t.ticks(1);
    assert_eq!(seen(&t), [false; 3]);
    // Inside whatever holds it, from there.
    let carpet = class_of("carpet");
    let mut holders = vec![class::CASTLE, class::TOWER_STONE, 2];
    if carpet < CLASSES.len() {
        holders.push(carpet);
    }
    for class in holders {
        let h = t.put(class, 1, 1, [27, 30]);
        t.sim.objects[h].contents.push(spy);
        t.sim.objects[spy].holder = Some(h);
        t.m.objects[spy].flags |= FLAG_HELD;
        t.ticks(1);
        assert_eq!(seen(&t), [true; 3], "inside {}", CLASSES[class]);
        // The holder moved off with it.
        let back = [t.m.objects[h].x, t.m.objects[h].y];
        position(&mut t.m.objects[h], [6, 54]);
        t.ticks(1);
        assert_eq!(seen(&t), [false; 3], "gone with {}", CLASSES[class]);
        position(&mut t.m.objects[h], back);
        t.ticks(1);
        assert_eq!(seen(&t), [true; 3]);
        // It comes out somewhere else.
        t.sim.objects[h].contents.clear();
        t.sim.objects[spy].holder = None;
        t.m.objects[spy].flags &= !FLAG_HELD;
        position(&mut t.m.objects[spy], [8, 50]);
        t.m.objects[h].health = 0;
        t.m.objects[h].flags |= FLAG_INACTIVE;
        t.ticks(1);
        assert_eq!(seen(&t), [false; 3]);
    }
    // Two spies: one gone, the other still sees them.
    let second = t.put(class::SPY, 1, 1, [30, 33]);
    position(&mut t.m.objects[spy], [30, 31]);
    t.ticks(1);
    assert_eq!(seen(&t), [true; 3]);
    t.m.objects[spy].health = 0;
    t.ticks(1);
    assert_eq!(seen(&t), [true; 3]);
    t.m.objects[second].health = 0;
    t.ticks(1);
    assert_eq!(seen(&t), [false; 3]);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn in_the_games_of_version_22_a_peasant_beside_a_building_takes_it() {
    // The rule is gone, but a game saved or recorded with it goes on with it.
    let old = || {
        let mut t = Table::new(1);
        t.sim.gameplay.rules = 22;
        t
    };
    let house = class_of("house");
    for (what, class, takes) in [
        ("house", house, true),
        ("wall", class_of("wall_stone"), false),
    ] {
        let mut t = old();
        let b = t.put(class, 2, 1, [30, 30]);
        let [w, _] = footprint(&t.lib, &t.m.objects[b]);
        let edge = 30 + w as u16;
        // Two cells away nothing happens; a soldier beside it takes nothing.
        let man = t.put(class::PEON, 1, 1, [edge + 1, 30]);
        let soldier = t.put(class::FOOTMAN, 1, 1, [29, 30]);
        t.sim.gameplay.actors[soldier].stance = 2;
        t.ticks(20);
        assert_eq!(t.m.objects[b].owner, 2, "{what}");
        // The order to walk beside it is enough.
        t.click(&[man], None, [edge, 30]);
        t.ticks(60);
        assert_eq!(t.m.objects[b].owner == 1, takes, "{what}");
        assert_eq!(t.sim.objects[man].holder, None);
        if takes {
            assert_eq!(
                t.m.objects
                    .iter()
                    .filter(|o| o.class == class && o.owner == 2)
                    .count(),
                0
            );
        }
    }
    // Its own soldier or peasant beside it keeps it from being taken so.
    for class in [class::FOOTMAN, class::PEON] {
        let mut t = old();
        let b = t.put(house, 2, 1, [30, 30]);
        let guard = t.put(class, 2, 1, [29, 29]);
        t.sim.gameplay.actors[guard].stance = 2;
        let _man = t.put(class::PEON, 1, 1, [29, 31]);
        t.ticks(12);
        assert_eq!(t.m.objects[b].owner, 2);
        t.m.objects[guard].health = 0;
        t.ticks(8);
        assert_eq!(t.m.objects[b].owner, 1);
    }
    // An ally takes nothing.
    let mut t = old();
    t.ally(0);
    let b = t.put(house, 2, 1, [30, 30]);
    t.put(class::PEON, 1, 1, [29, 31]);
    t.ticks(40);
    assert_eq!(t.m.objects[b].owner, 2);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_magic_gateway_sends_its_creatures_to_its_flag() {
    let mut t = Table::new(1);
    let gate = t.put(class::MAGIC_GATEWAY, 1, 1, [30, 30]);
    assert!(rally_building(class::MAGIC_GATEWAY));
    t.click(&[gate], None, [45, 40]);
    assert_eq!(t.sim.gameplay.actors[gate].rally, Some([45, 40]));
    let n = t.m.objects.len();
    t.order(&req("build_orc", gate, None, [30, 30])).unwrap();
    // Another flag before it comes out.
    t.click(&[gate], None, [20, 45]);
    t.ticks(3000);
    let orc = (n..t.m.objects.len())
        .find(|&i| t.m.objects[i].owner == 1)
        .unwrap();
    let [x, y] = t.at(orc);
    assert!((x - 20).abs().max((y - 45).abs()) <= 3, "{x} {y}");
    assert_eq!(t.sim.gameplay.actors[orc].intent, None);
    // A flag nobody can get to: it goes as near as it can and stops.
    flood(&mut t, [50, 0, 63, 63]);
    t.click(&[gate], None, [60, 30]);
    let n = t.m.objects.len();
    t.order(&req("build_orc", gate, None, [30, 30])).unwrap();
    t.ticks(3600);
    let orc = (n..t.m.objects.len())
        .find(|&i| t.m.objects[i].owner == 1)
        .unwrap();
    assert_eq!(t.sim.gameplay.actors[orc].intent, None);
    assert!(t.at(orc)[0] < 50);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_teacher_goes_on_to_the_next_pupil() {
    let mut t = Table::new(3);
    t.research(1, &["te_learning", "te_mastery"]);
    let teacher = t.put(PRIEST, 1, 3, [30, 30]);
    t.sim.objects[teacher].level = 3;
    let pupils = [[31, 30], [33, 31], [31, 34]].map(|p| t.put(class::PEON, 1, 3, p));
    let stranger = t.put(class::PEON, 1, 1, [29, 30]);
    t.order(&req("spell_raiseexp", teacher, Some(pupils[0]), [31, 30]))
        .unwrap();
    let mut order = Vec::new();
    for _ in 0..60_000 {
        t.sim.objects[teacher].mana = 200;
        t.ticks(1);
        if let Some(Intent::Cast {
            target: Some(j), ..
        }) = t.sim.gameplay.actors[teacher].intent
            && order.last() != Some(&j)
        {
            order.push(j);
        }
        if t.sim.gameplay.actors[teacher].intent.is_none() {
            break;
        }
    }
    // Each once, until it had nothing more to learn, and then it stopped.
    assert_eq!(order.len(), 3, "{order:?}");
    assert_eq!(order[0], pupils[0]);
    for &p in &pupils {
        assert_eq!(t.sim.objects[p].level, 3);
    }
    assert_eq!(t.sim.objects[stranger].level, 0);
    assert_eq!(t.sim.gameplay.actors[teacher].intent, None);
    // Another order ends it at once.
    let last = t.put(class::PEON, 1, 3, [31, 28]);
    t.order(&req("spell_raiseexp", teacher, Some(last), [31, 28]))
        .unwrap();
    t.ticks(30);
    t.click(&[teacher], None, [40, 40]);
    t.ticks(600);
    assert_eq!(t.at(teacher), [40, 40]);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn priests_heal_from_afar_only_with_medicine() {
    for civ in 1..=3 {
        let mut t = Table::new(civ);
        t.research(1, &["te_healing"]);
        let priest = t.put(PRIEST, 1, civ, [30, 30]);
        let hurt = t.put(class::FOOTMAN, 1, civ, [35, 30]);
        t.sim.gameplay.actors[hurt].stance = 2;
        t.m.objects[hurt].health = 5;
        let heal = req("spell_heal", priest, Some(hurt), [35, 30]);
        t.sim.objects[priest].mana = 200;
        t.order(&heal).unwrap();
        let mut from = 0;
        for _ in 0..400 {
            t.ticks(1);
            if t.m.objects[hurt].health > 5 {
                from = t.apart(priest, hurt);
                break;
            }
        }
        assert_eq!(from, 1, "civ {civ}");
        // The research counts from the moment it is there.
        t.research(1, &["te_medicine"]);
        position(&mut t.m.objects[hurt], [40, 30]);
        t.m.objects[hurt].health = 5;
        t.sim.gameplay.actors[priest].intent = None;
        t.sim.objects[priest].mana = 200;
        let heal = req("spell_heal", priest, Some(hurt), [40, 30]);
        t.order(&heal).unwrap();
        for _ in 0..400 {
            t.ticks(1);
            if t.m.objects[hurt].health > 5 {
                from = t.apart(priest, hurt);
                break;
            }
        }
        assert_eq!(from, 5, "civ {civ}");
    }
}

/// A lake over the right side of the map, two harbours apart on its shore.
fn port(t: &mut Table) -> [usize; 2] {
    flood(t, [30, 0, 63, 63]);
    [[27, 6], [27, 50]].map(|p| {
        let h = t.put(class::HARBOR, 1, 1, p);
        t.m.objects[h].flags &= !FLAG_CONSTRUCTION;
        h
    })
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_ship_stands_still_while_it_improves() {
    // The xebec has nothing to improve.
    for class in [23, 24] {
        let mut t = Table::new(1);
        t.m.cheats = Default::default();
        flood(&mut t, [20, 10, 63, 63]);
        let ship = t.put(class, 1, 1, [40, 40]);
        let foe = t.put(class, 2, 1, [44, 40]);
        t.sim.gameplay.actors[foe].stance = 2;
        t.click(&[ship], None, [40, 20]);
        t.ticks(10);
        t.research(1, &["te_gunpowder", "te_cannon", "te_navigation"]);
        t.order(&req("to_ship_level2", ship, None, [40, 40]))
            .unwrap();
        t.sim.gameplay.actors[ship].jobs[0].remaining = 60_000;
        t.ticks(3);
        assert!(refitting(&t.sim, &t.m, ship));
        t.ticks(40);
        let (at, health) = (t.at(ship), t.m.objects[foe].health);
        for order in ["move", "attack", "context", "stop", "explore", "trade_ship"] {
            let r = t.order(&req(order, ship, Some(foe), [44, 40]));
            assert!(
                r.is_err() || t.sim.gameplay.actors[ship].intent.is_none(),
                "{order}"
            );
        }
        t.ticks(60);
        assert!(
            refitting(&t.sim, &t.m, ship),
            "{class} {:?}",
            t.sim.gameplay.actors[ship].jobs
        );
        assert_eq!(
            (t.at(ship), t.m.objects[foe].health),
            (at, health),
            "{class}"
        );
        assert_eq!(t.sim.gameplay.actors[ship].intent, None);
        t.sim.gameplay.actors[ship].jobs.clear();
        t.click(&[ship], None, [40, 30]);
        t.ticks(600);
        assert_eq!(t.at(ship), [40, 30], "{class}");
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn each_level_of_a_ship_shoots_faster_and_as_hard() {
    for class in [23, 24] {
        let mut shots = Vec::new();
        for level in 1..=6u8 {
            let mut t = Table::new(1);
            t.m.cheats = Default::default();
            flood(&mut t, [20, 10, 63, 63]);
            let ship = t.put(class, 1, 1, [40, 40]);
            t.sim.gameplay.actors[ship].ship_level = level;
            let foe = t.put(23, 2, 1, [44, 40]);
            t.sim.gameplay.actors[foe].stance = 2;
            t.m.objects[foe].max_health = u16::MAX as _;
            t.m.objects[foe].health = u16::MAX as _;
            t.m.objects[ship].max_health = u16::MAX as _;
            t.m.objects[ship].health = u16::MAX as _;
            t.order(&req("attack", ship, Some(foe), [44, 40])).unwrap();
            t.ticks(100);
            let mut last = t.sim.gameplay.actors[ship].last_hit_ms;
            let mut n = 0;
            for _ in 0..1200 {
                t.ticks(1);
                let now = t.sim.gameplay.actors[ship].last_hit_ms;
                n += u32::from(now != last);
                last = now;
            }
            shots.push(n);
        }
        eprintln!("class {class}: shots in a minute by level {shots:?}");
        assert!(shots.windows(2).all(|w| w[1] > w[0]), "{class}: {shots:?}");
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn ships_trade_between_harbours() {
    for class in [23, 24, 25] {
        let mut t = Table::new(1);
        t.research(1, &["te_traderoutes"]);
        let [a, b] = port(&mut t);
        let ship = t.put(class, 1, 1, [40, 20]);
        let trade = Request {
            origin: Some(a),
            amount: 200,
            ..req("trade_ship", ship, Some(b), [0, 0])
        };
        t.order(&trade).unwrap();
        let start = t.m.kingdoms[0].resources[0];
        let (mut loaded, mut trips) = (false, 0);
        for _ in 0..12_000 {
            t.ticks(1);
            let r = t.sim.gameplay.actors[ship].route.as_ref().unwrap();
            let full = r.cargo == 200;
            trips += u32::from(full && !loaded);
            loaded = full;
        }
        let r = t.sim.gameplay.actors[ship].route.as_ref().unwrap();
        let gold = t.m.kingdoms[0].resources[0] + r.cargo;
        assert!(trips >= 4, "{class}: {trips} trips");
        assert!(gold > start, "{class}: {start} -> {gold}");
        // Sunk or not wanted any more: the route ends without a trace.
        t.m.objects[b].health = 0;
        t.ticks(1200);
        assert!(!matches!(t.sim.gameplay.actors[ship].intent, Some(Intent::Trade(j)) if j == b));
    }
    // The fishing boat does not.
    let mut t = Table::new(1);
    t.research(1, &["te_traderoutes"]);
    let [a, b] = port(&mut t);
    let boat = t.put(class::FISHING_BOAT, 1, 1, [40, 20]);
    let trade = Request {
        origin: Some(a),
        amount: 200,
        ..req("trade_ship", boat, Some(b), [0, 0])
    };
    assert!(t.order(&trade).is_err());
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn the_asian_trader_on_foot_carries_its_yoke() {
    let mut t = Table::new(3);
    t.sim.gameplay.actors[1].route = Some(Route {
        cargo: 50,
        ..Default::default()
    });
    let image = |t: &Table| t.lib.load_image(&t.m.objects[1], &t.sim.gameplay.actors[1]);
    assert_eq!(image(&t).as_deref(), Some("a_peon_trade"));
    // What it gathers shows as ever, and nothing without a load.
    for (r, amount) in [(0, 10), (1, 10), (3, 10)] {
        t.sim.gameplay.actors[1].cargo = [0; 4];
        t.sim.gameplay.actors[1].cargo[r] = amount;
        assert!(image(&t).is_some_and(|s| s != "a_peon_trade"), "{r}");
    }
    t.sim.gameplay.actors[1].cargo = [0; 4];
    t.sim.gameplay.actors[1].route = None;
    assert_eq!(image(&t), None);
}

/// How far a group of `n` one-cell units stands from its middle at the
/// most when it fills a disc, with room for the corners.
fn disc(n: usize) -> f64 {
    (n as f64 / std::f64::consts::PI).sqrt()
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_group_ends_as_one_ball() {
    for (n, wide, trees) in [
        (5, 5, false),
        (16, 16, false),
        (40, 6, false),
        (100, 10, false),
        (60, 6, true),
    ] {
        let mut f = Field::new();
        if trees {
            for k in 0..64 * 64usize {
                if k % 64 > 20 && (k % 64 * 7 + k / 64 * 13) % 17 == 0 {
                    f.g.cells[k] = TREE;
                }
            }
        }
        let units = f.camp(n, [3, 24], wide);
        f.send(&units, [46, 32]);
        for _ in 0..80 {
            ticks(&mut f, 20);
            if units
                .iter()
                .all(|&k| f.sim.gameplay.actors[k].intent.is_none())
            {
                break;
            }
        }
        let at: Vec<[f64; 2]> = units.iter().map(|&k| f.at(k).map(f64::from)).collect();
        let cells: BTreeSet<[u16; 2]> = units.iter().map(|&k| f.at(k)).collect();
        assert_eq!(cells.len(), n, "each on a cell of its own");
        assert!(
            units
                .iter()
                .all(|&k| f.sim.gameplay.actors[k].intent.is_none()),
            "{n}: all stop"
        );
        let middle = [0, 1].map(|c| at.iter().map(|p| p[c]).sum::<f64>() / n as f64);
        let far = (at.iter())
            .map(|p| (p[0] - middle[0]).hypot(p[1] - middle[1]))
            .fold(0., f64::max);
        let room = if trees { 3.2 } else { 2.2 };
        assert!(far <= disc(n) + room, "{n}: {far:.1} of {:.1}", disc(n));
        assert!(
            (middle[0] - 46.).hypot(middle[1] - 32.) <= 2.5,
            "{n}: {middle:?}"
        );
        // One gathering: nobody apart from the rest.
        let mut seen = BTreeSet::from([*cells.first().unwrap()]);
        let mut todo = vec![*cells.first().unwrap()];
        while let Some(p) = todo.pop() {
            for &q in &cells {
                if p[0].abs_diff(q[0]).max(p[1].abs_diff(q[1])) <= 2 && seen.insert(q) {
                    todo.push(q);
                }
            }
        }
        assert_eq!(seen.len(), n, "{n}: somebody stands apart");
        // Nobody moves any more.
        ticks(&mut f, 200);
        assert_eq!(cells, units.iter().map(|&k| f.at(k)).collect());
    }
}
fn ticks(f: &mut Field, n: u64) {
    super::tests::ticks(&mut f.sim, &mut f.m, &mut f.g, &f.lib, &f.c, n);
}
