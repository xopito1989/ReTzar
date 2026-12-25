//! The version of the rules a network game is played with: 1.11, the
//! original's, or 1.13b, whose data is a pack of its own.

use super::tests::setup;
use super::*;
use crate::assets::Edition;

fn catalogs() -> (GameAssets, Catalog, Catalog) {
    let assets = GameAssets::open(crate::vfs::test_root()).unwrap();
    let revised = assets.of_edition(Edition::Revised).unwrap();
    let old = Catalog::load(&assets).unwrap();
    let new = Catalog::load(&revised).unwrap();
    (revised, old, new)
}
fn unit(civ: u8, name: &str) -> MapObject {
    MapObject {
        class: CLASSES.iter().position(|c| *c == name).unwrap(),
        civilization: civ,
        ..Default::default()
    }
}

#[test]
#[ignore = "Requires the installed original game archives and ReTzar-extra.dat"]
fn each_version_has_its_own_prices_and_times() {
    let (_, old, new) = catalogs();
    // Kingdom, class and, in 1.11 and in 1.13b, [gold, stone, food, wood]
    // and seconds.
    for (civ, name, before, after) in [
        (1, "maceman", ([0, 0, 120, 0], 14), ([0, 0, 80, 0], 14)),
        (1, "longbowman", ([50, 0, 90, 0], 18), ([40, 0, 70, 0], 18)),
        (1, "knight", ([70, 0, 120, 0], 22), ([30, 0, 120, 0], 16)),
        (3, "footman", ([0, 0, 40, 0], 8), ([0, 0, 50, 0], 8)),
        (3, "ninja", ([120, 0, 0, 0], 20), ([70, 0, 0, 0], 12)),
        (3, "chariot", ([0, 0, 200, 150], 25), ([0, 0, 125, 115], 25)),
        (3, "monk", ([0, 0, 200, 0], 20), ([0, 0, 100, 0], 14)),
    ] {
        for (catalog, (cost, seconds)) in [(&old, before), (&new, after)] {
            let stats = catalog.stats(&unit(civ, name), name, &[]);
            assert_eq!(
                (stats.cost, stats.time_ms),
                (cost, seconds * 1000),
                "{name}"
            );
        }
    }
}

#[test]
#[ignore = "Requires the installed original game archives and ReTzar-extra.dat"]
fn each_version_has_its_own_health_and_attack() {
    let (revised, ..) = catalogs();
    let (_, old, ..) = setup(1);
    let new = ObjectLibrary::load(&revised, "grass").unwrap();
    for (civ, class, before, after) in [
        (1, "longbowman", (50, 6), (60, 9)),
        (1, "crusader", (180, 14), (180, 13)),
        (3, "footman", (45, 7), (60, 7)),
        (3, "ninja", (90, 12), (50, 12)),
        (3, "maceman", (90, 10), (110, 10)),
    ] {
        for (lib, (health, attack)) in [(&old, before), (&new, after)] {
            let class = CLASSES.iter().position(|c| *c == class).unwrap();
            let mut ids = BTreeSet::new();
            let o = world::starting::new_object(&mut ids, 1, class, 1, civ, [5, 5], lib).unwrap();
            let m = MissionWorld {
                objects: vec![o],
                ..Default::default()
            };
            let sim = Simulation::new(&m, lib, 64, "grass");
            assert_eq!(
                (m.objects[0].health, sim.objects[0].attack),
                (health, attack),
                "{}",
                CLASSES[class]
            );
        }
    }
}

#[test]
#[ignore = "Requires the installed original game archives and ReTzar-extra.dat"]
fn a_blessing_leaves_the_attack_as_it_was_in_both_versions() {
    for (edition, more) in [(Edition::Original, 5), (Edition::Revised, 3)] {
        let (c, lib, mut m, mut g, mut sim) = setup(1);
        m.game_rules.edition = edition;
        assert_eq!(bless_bonus(&m), more);
        sync(&mut sim, &mut m, &lib);
        let i = new_unit(&mut sim, &mut m, &lib, class::PRIEST, 1, 1, [30, 30]).unwrap();
        let before = sim.objects[i].attack;
        sim.objects[i].attack += more;
        let until = sim.ticks + 20;
        sim.gameplay.actors[i].effects.push(Effect {
            kind: effect::BLESS,
            until,
            ..Default::default()
        });
        for _ in 0..40 {
            let tick = Duration::from_millis(TICK_MS);
            advance(&mut sim, &mut m, &mut g, &lib, &c, tick, 10, false);
        }
        assert_eq!(sim.objects[i].attack, before);
    }
}

#[test]
#[ignore = "Requires the installed original game archives and ReTzar-extra.dat"]
fn everything_a_kingdom_makes_in_1_13b_can_be_drawn() {
    let (revised, ..) = catalogs();
    let lib = ObjectLibrary::load(&revised, "grass").unwrap();
    for civ in 1..=3 {
        let mut ids = BTreeSet::new();
        let mut m = MissionWorld::default();
        for class in 1..=73 {
            let at = [(class % 9 * 6 + 4) as u16, (class / 9 * 6 + 4) as u16];
            if let Ok(o) = world::starting::new_object(&mut ids, 1, class, 1, civ, at, &lib) {
                m.objects.push(o);
            }
        }
        let new = lib.build(&revised, &m, 64).unwrap().missing;
        let assets = revised.of_edition(Edition::Original).unwrap();
        let old = ObjectLibrary::load(&assets, "grass").unwrap();
        assert_eq!(new, old.build(&assets, &m, 64).unwrap().missing, "{civ}");
    }
}
