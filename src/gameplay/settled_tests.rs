//! What the rules of protocol 18 bring: potions whose figures are those of
//! the market and are drunk whole, experience that raises as many levels as
//! it is worth, and towers that hold their fire while they are improved. The
//! crowds and the bridges are in `crowd_tests`.

use super::fix_tests::Table;
use super::*;
use crate::world::CLASSES;

fn class_of(name: &str) -> usize {
    CLASSES.iter().position(|&s| s == name).unwrap()
}
/// The words of a potion that say what it gives.
const GIFTS: [(usize, &str); 5] = [
    (0x12, "health"),
    (0x16, "attack"),
    (0x18, "defence"),
    (0x1c, "experience"),
    (0x24, "mana"),
];
/// Attack, defence, greatest health, greatest mana and experience.
fn figures(t: &Table, i: usize) -> [u32; 5] {
    let (o, s) = (&t.m.objects[i], &t.sim.objects[i]);
    [
        o.max_health as u32,
        s.attack,
        s.defence,
        s.xp as u32,
        s.max_mana as u32,
    ]
}
fn offer(t: &mut Table, field: usize, amount: u16) -> u32 {
    let id = 7000 + field as u32;
    t.sim.gameplay.jewels.entry(1).or_default().offers.push(Jewel {
        id,
        class: class::ITEM_HEALTH,
        image: "item_potion1".into(),
        size: 0x6a,
        fields: vec![(field, amount)],
        spell: 0,
    });
    id
}
/// Buys at the market the potion of `amount` at `field`: the item on the land.
fn bought(t: &mut Table, market: usize, field: usize, amount: u16) -> usize {
    let id = offer(t, field, amount);
    let item = t.m.objects.len();
    t.order(&Request::command(&format!("buy:{id}"), vec![market]))
        .unwrap();
    assert_eq!(t.m.objects[item].class, class::ITEM_HEALTH);
    item
}
fn asian() -> (Table, usize) {
    let mut t = Table::new(3);
    t.research(1, &["te_jewelry"]);
    let market = t.put(class::MARKET, 1, 3, [30, 30]);
    t.ticks(20);
    (t, market)
}
fn hand(t: &mut Table, i: usize, j: usize) {
    t.sim.objects[j].holder = Some(i);
    t.sim.objects[i].contents.push(j);
    t.m.objects[j].flags |= FLAG_HELD;
}
fn drinks(t: &mut Table, j: usize) -> std::result::Result<String, String> {
    t.order(&Request::command("item_use_instant", vec![j]))
}

/// Every potion an Asian market makes by itself keeps the figure it was
/// offered with: on the land for as long as it lies there, in the hands of
/// who picks it up, and in who drinks it.
#[test]
#[ignore = "Requires the installed original game archives"]
fn the_potions_of_the_market_give_what_they_say() {
    let (mut t, market) = asian();
    t.research(1, &["te_learning", "te_heroism"]);
    let mut seen = BTreeSet::new();
    for _ in 0..600 {
        t.sim.gameplay.actors[market].hire_due = Some(t.sim.ticks);
        t.ticks(1);
        let offers = t.sim.gameplay.jewels[&1].offers.clone();
        for jewel in offers.iter().filter(|j| j.class == class::ITEM_HEALTH) {
            let gives = |f: &&(usize, u16)| GIFTS.iter().any(|g| g.0 == f.0);
            let &(field, amount) = jewel.fields.iter().find(gives).unwrap();
            if !seen.insert(field) {
                continue;
            }
            t.m.kingdoms[0].resources = [60000; 4];
            let k = GIFTS.iter().position(|g| g.0 == field).unwrap();
            let item = t.m.objects.len();
            t.order(&Request::command(&format!("buy:{}", jewel.id), vec![market]))
                .unwrap();
            // It lies on the land for a while, seen by everybody.
            t.ticks(60);
            assert_eq!(t.m.objects[item].word(field), amount, "{}", GIFTS[k].1);
            let cell = [t.m.objects[item].x, t.m.objects[item].y];
            let who = t.put(class::MAGE, 1, 3, [24, 20 + 2 * seen.len() as u16]);
            t.click(&[who], Some(item), cell);
            t.ticks(300);
            assert_eq!(t.sim.objects[item].holder, Some(who), "{}", GIFTS[k].1);
            assert_eq!(t.m.objects[item].word(field), amount, "{}", GIFTS[k].1);
            let before = figures(&t, who);
            let level = t.sim.objects[who].level;
            drinks(&mut t, item).unwrap();
            let after = figures(&t, who);
            println!("{} +{amount}: {before:?} -> {after:?}", GIFTS[k].1);
            if field == 0x1c {
                assert!(t.sim.objects[who].level > level || after[3] > before[3]);
            } else {
                assert_eq!(after[k], before[k] + amount as u32, "{}", GIFTS[k].1);
                for other in (0..5).filter(|&o| o != k) {
                    assert_eq!(after[other], before[other], "{}", GIFTS[k].1);
                }
            }
            assert!(!t.sim.objects[who].contents.contains(&item));
            assert!(t.m.objects[item].flags & FLAG_INACTIVE != 0);
        }
    }
    println!("{seen:x?}");
    assert!(seen.contains(&0x12) && seen.contains(&0x1c), "{seen:x?}");
}

/// The cause of the potions without figures: the health of what lay on the
/// land was written each step over the potion's own word. The older rules
/// still do it, for their recordings.
#[test]
#[ignore = "Requires the installed original game archives"]
fn a_potion_on_the_land_keeps_its_figures_and_the_saved_game_too() {
    for (rules, kept) in [(17, 0), (RULES, 50)] {
        let (mut t, market) = asian();
        t.sim.gameplay.rules = rules;
        let item = bought(&mut t, market, 0x12, 50);
        t.ticks(200);
        assert_eq!(t.m.objects[item].word(0x12), kept, "rules {rules}");
        let m: MissionWorld =
            serde_json::from_slice(&serde_json::to_vec(&t.m).unwrap()).unwrap();
        assert_eq!(m.objects[item].word(0x12), kept);
    }
}

/// A potion of experience is worth what as many victories are, level after
/// level.
#[test]
#[ignore = "Requires the installed original game archives"]
fn experience_raises_every_level_it_is_worth_like_battle_does() {
    for amount in [1, 3, 7, 30, 100] {
        let (mut t, market) = asian();
        t.research(1, &["te_heroism", "te_bodybuilding"]);
        let (a, b) = (
            t.put(class::NINJA, 1, 3, [22, 22]),
            t.put(class::NINJA, 1, 3, [24, 22]),
        );
        let item = bought(&mut t, market, 0x1c, amount);
        hand(&mut t, a, item);
        let before = (t.sim.objects[a].level, figures(&t, a));
        drinks(&mut t, item).unwrap();
        for _ in 0..amount {
            add_experience(&mut t.sim, &mut t.m, &t.lib, &t.c, b, 1, true);
        }
        let of = |t: &Table, i: usize| {
            let s = &t.sim.objects[i];
            (s.level, s.xp, s.attack, s.defence, t.m.objects[i].max_health)
        };
        println!("{amount}: {before:?} -> {:?}", of(&t, a));
        assert_eq!(of(&t, a), of(&t, b), "{amount}");
        assert!(amount < 7 || of(&t, a).0 >= before.0 + 2);
    }
}

/// The limits: Learning's levels are not passed, and who can learn nothing
/// more keeps the potion instead of wasting it.
#[test]
#[ignore = "Requires the installed original game archives"]
fn a_potion_of_experience_keeps_to_the_limits() {
    let (mut t, market) = asian();
    let who = t.put(class::NINJA, 1, 3, [22, 22]);
    let machine = t.put(class_of("hcatapult"), 1, 3, [24, 24]);
    let item = bought(&mut t, market, 0x1c, 200);
    hand(&mut t, who, item);
    // Without Learning nor an academy nobody rises.
    let before = (t.sim.objects[who].level, figures(&t, who));
    assert_eq!(drinks(&mut t, item), Err(WASTED.into()));
    assert_eq!(before, (t.sim.objects[who].level, figures(&t, who)));
    assert!(t.sim.objects[who].contents.contains(&item));
    t.research(1, &["te_learning"]);
    assert!(!gains_experience(&t.sim, &t.m, machine));
    let use_on = |t: &mut Table, j: usize| {
        let cell = [t.m.objects[j].x, t.m.objects[j].y];
        t.order(&Request {
            order: "item_use".into(),
            selected: vec![item],
            target: Some(j),
            cell: Some(cell),
            ..Default::default()
        })
    };
    assert_eq!(use_on(&mut t, machine), Err(WASTED.into()));
    drinks(&mut t, item).unwrap();
    let cap = experience_rules(&t.m, 1).cap;
    assert_eq!(t.sim.objects[who].level, cap);
    assert_eq!(next_level(&t.sim, &t.m, who), None);
    // One for the health is drunk all the same.
    let health = bought(&mut t, market, 0x12, 40);
    hand(&mut t, who, health);
    let max = t.m.objects[who].max_health;
    drinks(&mut t, health).unwrap();
    assert_eq!(t.m.objects[who].max_health, max + 40);
}

/// Every improvement of a tower: nothing is shot at, by itself, by order or
/// in answer, while it lasts; the new tower shoots by itself, and so does the
/// old one when the work is called off.
#[test]
#[ignore = "Requires the installed original game archives"]
fn a_tower_holds_its_fire_while_it_is_improved() {
    let mut tried = 0;
    for (from, name) in [
        (class::TOWER_WOOD, "to_wtower2"),
        (class::TOWER_WOOD, "to_stower"),
        (class::TOWER_STONE, "to_stower2_1"),
        (class::TOWER_STONE, "to_stower2_2"),
    ] {
        for called_off in [false, true] {
            let mut t = Table::new(1);
            t.sim.fog.visible.fill(true);
            let tower = t.put(from, 1, 1, [30, 30]);
            let foe = t.put(class::FOOTMAN, 2, 1, [35, 31]);
            t.m.objects[foe].max_health = 60000;
            t.m.objects[foe].health = 60000;
            // It stays where it is, beyond the least range of a catapult.
            t.sim.gameplay.actors[foe].frozen_until = u64::MAX;
            t.ticks(200);
            let hit = |t: &Table| 60000 - t.m.objects[foe].health;
            let start = hit(&t);
            assert!(start > 0, "{name}: the tower shoots before");
            t.sim.gameplay.actors[tower].jobs.push_back(Job {
                kind: JobKind::Upgrade(name.into(), None),
                remaining: 30000,
                total: 30000,
                paid: [0; 4],
                due_ms: None,
                waiting: false,
            });
            assert!(improving(&t.sim, &t.m, tower));
            // What was already in the air may still fall.
            t.ticks(20);
            let still = hit(&t);
            let mut rounds = 0;
            while improving(&t.sim, &t.m, tower) && !(called_off && rounds == 4) {
                let e = t
                    .order(&Request {
                        order: "attack".into(),
                        selected: vec![tower],
                        target: Some(foe),
                        cell: Some([35, 31]),
                        ..Default::default()
                    })
                    .unwrap_err();
                assert_eq!(e, "La torre sta venendo migliorata");
                assert!(!retaliate(&mut t.sim, &t.m, &t.lib, &t.c, tower, foe));
                assert!(!matches!(t.intent(tower), Some(Intent::Attack(_))));
                assert_eq!(hit(&t), still, "{name}: it shot while improved");
                t.ticks(20);
                rounds += 1;
            }
            assert!(rounds >= 4, "{name}: {rounds} s of work");
            if called_off {
                t.sim.gameplay.actors[tower].jobs.clear();
            } else {
                assert_ne!(t.m.objects[tower].class, from, "{name}");
            }
            assert!(!improving(&t.sim, &t.m, tower));
            t.ticks(300);
            println!(
                "{name} {called_off} {rounds} s: {start} before, {} while, {} after, class {}",
                still - start,
                hit(&t) - still,
                t.m.objects[tower].class
            );
            assert!(hit(&t) > still, "{name}: it shoots again by itself");
            tried += 1;
        }
    }
    assert_eq!(tried, 8);
}

/// What the pointer of a spell says, target by target, and that it changes
/// nothing.
#[test]
#[ignore = "Requires the installed original game archives"]
fn the_pointer_of_a_spell_tells_where_it_takes() {
    let mut t = Table::new(3);
    t.m.game_rules.no_fog = false;
    let mage = t.put(class::MAGE, 1, 3, [20, 20]);
    let friend = t.put(class::FOOTMAN, 1, 1, [22, 20]);
    let machine = t.put(class_of("hcatapult"), 1, 1, [24, 20]);
    let hidden = t.put(class::FOOTMAN, 2, 1, [50, 50]);
    t.sim.fog = crate::simulation::Fog::new(t.g.side);
    t.sim.refresh_visibility(&t.m, None);
    let takes = |t: &Table, key: &str, j: Option<usize>, cell| {
        spell_takes(&t.sim, &t.m, &t.g, key, &[mage], j, cell)
    };
    for key in ["spell_flamebolt", "spell_spawnstonegolem", "spell_berserk"] {
        assert!(takes(&t, key, None, [21, 21]), "{key} in sight");
        assert!(!takes(&t, key, None, [50, 40]), "{key} on the unexplored");
        // The enemy hidden there is not told either.
        assert!(!takes(&t, key, Some(hidden), [50, 50]), "{key}");
    }
    // Explored and covered again.
    t.sim.fog.explore_all();
    t.sim.refresh_visibility(&t.m, None);
    assert!(!takes(&t, "spell_flamebolt", None, [50, 40]));
    assert!(!takes(&t, "spell_flamebolt", Some(hidden), [50, 50]));
    assert!(takes(&t, "spell_heal", Some(friend), [22, 20]));
    assert!(!takes(&t, "spell_heal", Some(machine), [24, 20]));
    assert!(!takes(&t, "spell_heal", None, [21, 21]));
    assert!(!takes(&t, "spell_turntostone", None, [21, 21]));
    // A unit in sight on covered ground: the pointer keeps its colour.
    let own = t.put(class::FOOTMAN, 1, 1, [40, 40]);
    t.sim.fog.visible_vertices.fill(false);
    t.sim.fog.visible.fill(false);
    assert!(!t.sim.fog.at(40, 40).1);
    assert!(takes(&t, "spell_heal", Some(own), [40, 40]));
    assert!(takes(&t, "spell_flamebolt", Some(own), [40, 40]));
}

/// Two crowds that cross each other's sight for minutes, each unit looked at
/// at every step: nobody shows up, nor goes, between two looks of the fog.
/// Judged by where it is now, as before, they did: a unit that nobody sees
/// was there for a step or two and gone again.
#[test]
#[ignore = "Requires the installed original game archives"]
fn nobody_flickers_at_the_edge_of_the_fog() {
    let mut t = Table::new(1);
    t.m.game_rules.no_fog = false;
    let kinds = [("footman", 1), ("knight", 1), ("archer", 1), ("peon", 1)];
    let mut units = Vec::new();
    for k in 0..60u16 {
        let owner = 1 + (k % 2) as u8;
        let (name, civ) = kinds[k as usize / 2 % kinds.len()];
        let i = t.put(class_of(name), owner, civ, [8 + (k % 12) * 4, 24 + (k / 12) * 6]);
        t.m.objects[i].max_health = 60000;
        t.m.objects[i].health = 60000;
        t.sim.gameplay.actors[i].stance = 2;
        units.push(i);
    }
    let mut rng = crate::simulation::NativeRng(18);
    // Shown or not, and since which step: as drawn, and as it was.
    let mut now: Vec<[(bool, u64); 2]> = vec![[(false, 0); 2]; units.len()];
    let (mut short, mut changes) = ([0, 0], [0, 0]);
    for step in 0..2400u64 {
        if step % 40 == 0 {
            for &i in units.iter().skip((step / 40 % 4) as usize).step_by(4) {
                let to = [4 + rng.range(0, 55) as u16, 22 + rng.range(0, 36) as u16];
                t.sim.gameplay.actors[i].intent = Some(Intent::Move(to));
                t.sim.gameplay.actors[i].path.clear();
            }
        }
        t.ticks(1);
        let stood = t.sim.stood.clone();
        for (k, &i) in units.iter().enumerate().filter(|(_, i)| t.m.objects[**i].owner == 2) {
            for (way, now) in now[k].iter_mut().enumerate() {
                if way == 1 {
                    t.sim.stood.clear();
                }
                let seen = t.sim.shown(&t.m, i);
                if way == 1 {
                    t.sim.stood = stood.clone();
                }
                if seen != now.0 {
                    changes[way] += 1;
                    short[way] += usize::from(step - now.1 < SIGHT_EVERY && step > 10);
                    *now = (seen, step);
                }
            }
        }
    }
    println!("changes {changes:?}, of them shorter than a look of the fog {short:?}");
    assert!(changes[0] > 100, "{changes:?}");
    assert_eq!(short[0], 0);
    assert!(short[1] > 0, "the older way does flicker");
}
