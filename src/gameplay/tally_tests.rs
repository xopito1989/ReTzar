//! The counts behind the statistics of the end of a game.

use super::tests::{request, setup, ticks};
use super::*;

fn of(sim: &Simulation, k: u8) -> tally::Tally {
    sim.gameplay.tally.get(&k).copied().unwrap_or_default()
}
fn finished(
    sim: &mut Simulation,
    m: &mut MissionWorld,
    lib: &ObjectLibrary,
    class: usize,
    owner: u8,
    at: [u16; 2],
) -> usize {
    let k = new_unit(sim, m, lib, class, owner, 1, at).unwrap();
    m.objects[k].flags &= !FLAG_CONSTRUCTION;
    k
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn blows_and_deaths_count_for_both_sides() {
    let (c, lib, mut m, g, mut sim) = setup(1);
    sync(&mut sim, &mut m, &lib);
    let own = finished(&mut sim, &mut m, &lib, class::FOOTMAN, 1, [30, 30]);
    let foe = finished(&mut sim, &mut m, &lib, class::FOOTMAN, 2, [31, 30]);
    let house = finished(&mut sim, &mut m, &lib, class::HOUSE, 2, [40, 40]);
    let site = finished(&mut sim, &mut m, &lib, class::HOUSE, 2, [46, 46]);
    m.objects[site].flags |= FLAG_CONSTRUCTION;
    let health = u64::from(m.objects[foe].health);
    let hit = |sim: &mut Simulation, m: &mut MissionWorld, j, amount| {
        apply_damage(sim, m, &g, &lib, &c, j, amount, 3, Some(own));
    };
    hit(&mut sim, &mut m, foe, 20);
    let first = of(&sim, 1).damage_dealt;
    assert!(first > 0 && first == health - u64::from(m.objects[foe].health));
    // The last blow counts what health was left, not its whole strength.
    hit(&mut sim, &mut m, foe, 30_000);
    assert_eq!(of(&sim, 1).damage_dealt, health);
    assert_eq!(of(&sim, 2).damage_taken, health);
    assert_eq!((of(&sim, 1).units_killed, of(&sim, 2).units_lost), (1, 1));
    // A finished building counts; its foundations do not.
    hit(&mut sim, &mut m, house, 30_000);
    hit(&mut sim, &mut m, site, 30_000);
    let (a, b) = (of(&sim, 1), of(&sim, 2));
    assert_eq!((a.buildings_destroyed, b.buildings_lost), (1, 1));
    assert_eq!((a.units_lost, a.damage_taken, b.damage_dealt), (0, 0, 0));
    // A blow to one's own is a loss and nobody's kill.
    let mate = finished(&mut sim, &mut m, &lib, class::FOOTMAN, 1, [32, 30]);
    hit(&mut sim, &mut m, mate, 30_000);
    let c = of(&sim, 1);
    assert_eq!((c.units_killed, c.units_lost, c.damage_taken), (1, 1, 0));
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn work_exchange_and_peaks_are_counted() {
    let (c, lib, mut m, mut g, mut sim) = setup(1);
    sync(&mut sim, &mut m, &lib);
    finished(&mut sim, &mut m, &lib, class::TOWER_WOOD, 1, [40, 10]);
    let stone = finished(&mut sim, &mut m, &lib, class::TOWER_STONE, 1, [44, 10]);
    let tavern = finished(&mut sim, &mut m, &lib, class::TAVERN, 1, [30, 30]);
    g.cells[20 * 64 + 20] = 0x90 | 4 << 11;
    sim.gameplay.trees.insert(20 * 64 + 20, 10);
    let wood = m.kingdoms[0].resources[3];
    let chop = request("context", vec![1], [20, 20], None);
    issue(&mut sim, &mut m, &g, &lib, &c, &chop).unwrap();
    let swap = Request {
        resource: 1,
        resource2: 0,
        amount: 1000,
        ..Request::command("trade1", vec![tavern])
    };
    issue(&mut sim, &mut m, &g, &lib, &c, &swap).unwrap();
    ticks(&mut sim, &mut m, &mut g, &lib, &c, 1000);
    let t = of(&sim, 1);
    assert!(t.gathered[3] > 0);
    assert_eq!(t.gathered[3], u64::from(m.kingdoms[0].resources[3] - wood));
    assert_eq!((t.gold_converted, t.gathered[0]), (100, 0));
    assert_eq!(
        (t.max_peasants, t.max_towers, t.max_stone_towers),
        (3, 2, 1)
    );
    // A peak stays once the tower is gone.
    kill(&mut sim, &mut m, &g, &lib, stone);
    ticks(&mut sim, &mut m, &mut g, &lib, &c, 40);
    let t = of(&sim, 1);
    assert_eq!((t.max_stone_towers, t.buildings_lost), (1, 1));

    // The counts go into the save and come back.
    let selection = crate::menu::Selection::Random { side: 64, seed: 1 };
    let (_, _, back) = save_stress_tests::round_trip(&g, &m, &sim, selection).unwrap();
    assert_eq!(back.gameplay.tally, sim.gameplay.tally);

    // The page: winners first, the loser after.
    sim.gameplay.script.over = Some((true, 0));
    sim.gameplay.script.kingdoms[2].defeated = true;
    let report = tally::report(&sim, &m);
    assert_eq!(report.time_ms, sim.played().as_millis() as u64);
    let ends: Vec<_> = report.rows.iter().map(|r| (r.player, r.won)).collect();
    assert_eq!(ends, [(1, Some(true)), (2, Some(false))]);
    assert_eq!(report.rows[0].tally, t);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn what_is_made_and_what_it_costs_are_counted() {
    let (c, lib, mut m, mut g, mut sim) = setup(1);
    sync(&mut sim, &mut m, &lib);
    assert!(sim.gameplay.counted);
    m.kingdoms[0].resources = [100_000; 4];
    let from = m.kingdoms[0].resources;
    // Two peasants ordered, one of them taken back: only the other counts.
    let mut cancel = Request::command("cancel_job", vec![0]);
    cancel.target = Some(0);
    let train = Request::command("e_peon", vec![0]);
    for order in [&train, &train, &cancel] {
        issue(&mut sim, &mut m, &g, &lib, &c, order).unwrap();
        ticks(&mut sim, &mut m, &mut g, &lib, &c, 1);
    }
    ticks(&mut sim, &mut m, &mut g, &lib, &c, 400);
    let (t, now) = (of(&sim, 1), m.kingdoms[0].resources);
    let paid: Vec<u64> = (0..4).map(|r| u64::from(from[r] - now[r])).collect();
    assert_eq!(t.units_created, 1);
    assert!(paid.iter().sum::<u64>() > 0);
    assert_eq!(t.spent.to_vec(), paid);
    // A house finished is one more building.
    let house = new_unit(&mut sim, &mut m, &lib, class::HOUSE, 1, 1, [40, 40]).unwrap();
    m.objects[house].flags |= FLAG_CONSTRUCTION;
    let before = of(&sim, 1).buildings_built;
    complete_site(&mut sim, &mut m, &lib, house);
    assert_eq!(of(&sim, 1).buildings_built, before + 1);
    let report = tally::report(&sim, &m);
    assert!(report.full && report.rows[0].civilization.is_some());
    assert_eq!(report.clock_ms, Some(sim.ticks * TICK_MS));
}
