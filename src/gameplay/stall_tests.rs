//! The rules of version 21: an order whose walk gets nowhere ends after five
//! seconds, and only that one.

use super::tests::{request, ticks};
use super::travel_tests::{Field, TREE, WATER, wood};
use super::*;

/// Five real seconds, and the time to walk up to where it gets stuck.
const STUCK: usize = stall::LIMIT as usize;

fn order(f: &mut Field, what: &str, units: &[usize], to: [u16; 2], target: Option<usize>) {
    // Following is the order to move onto a friend.
    let what = if what == "follow" { "move" } else { what };
    let r = request(what, units.to_vec(), to, target);
    issue(&mut f.sim, &mut f.m, &f.g, &f.lib, &f.c, &r).unwrap();
}
fn run(f: &mut Field, n: u64) {
    ticks(&mut f.sim, &mut f.m, &mut f.g, &f.lib, &f.c, n);
}
fn idle(f: &Field, k: usize) -> bool {
    let a = &f.sim.gameplay.actors[k];
    a.intent.is_none() && a.movement.is_none() && a.search_at.is_none()
}
/// Steps until the unit has no order, `most` at the most.
fn until_idle(f: &mut Field, k: usize, most: usize) -> usize {
    for n in 0..most {
        if idle(f, k) {
            return n;
        }
        run(f, 1);
    }
    panic!("still {:?}", f.sim.gameplay.actors[k]);
}
/// A ring of trees round a cell, open or shut.
fn ring(f: &mut Field, [x, y]: [usize; 2], word: u16) {
    f.fill(x - 2..x + 3, y - 2..y + 3, word);
    f.fill(x - 1..x + 2, y - 1..y + 2, 0x90);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn who_follows_somebody_out_of_reach_stops_in_five_seconds() {
    for shut_later in [false, true] {
        let mut f = Field::new();
        let friend = f.unit(class::FOOTMAN, 1, [40, 30]);
        let u = f.unit(class::FOOTMAN, 1, [30, 30]);
        if !shut_later {
            ring(&mut f, [40, 30], TREE);
            run(&mut f, 2);
        }
        order(&mut f, "follow", &[u], [40, 30], Some(friend));
        if shut_later {
            // It follows for as long as it can, beside a friend who stands.
            run(&mut f, 600);
            assert_eq!(f.away(u, [40, 30]), 1);
            assert!(!idle(&f, u));
            f.send(&[friend], [50, 40]);
            run(&mut f, 400);
            assert_eq!(f.at(friend), [50, 40]);
            assert_eq!(f.away(u, [50, 40]), 1, "it went along");
            // The friend goes where it cannot.
            f.m.objects[friend].x = 20;
            f.m.objects[friend].y = 20;
            ring(&mut f, [20, 20], TREE);
        }
        // The way up to the trees, then five seconds.
        let n = until_idle(&mut f, u, 900);
        eprintln!("SEGUIR {shut_later}: {n} pasos");
        assert!(n >= STUCK, "{n}");
        // It stays there and does not take the order up again.
        let here = f.at(u);
        run(&mut f, 400);
        assert!(idle(&f, u) && f.at(u) == here);
        // A new order is done at once, and so is the same one once it can be.
        f.send(&[u], [30, 50]);
        f.play(&[u], 60);
        assert_eq!(f.at(u), [30, 50]);
        let p = f.at(friend).map(usize::from);
        ring(&mut f, p, 0x90);
        order(&mut f, "follow", &[u], [0, 0], Some(friend));
        run(&mut f, 900);
        assert!(!idle(&f, u));
        assert_eq!(f.away(u, f.at(friend)), 1);
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_patrol_to_a_closed_place_ends_and_an_open_one_goes_on() {
    for shut in [true, false] {
        let mut f = Field::new();
        if shut {
            ring(&mut f, [40, 30], TREE);
            run(&mut f, 1);
        }
        let u = f.unit(class::FOOTMAN, 1, [20, 30]);
        order(&mut f, "patrol", &[u], [40, 30], None);
        run(&mut f, 3000);
        assert_eq!(idle(&f, u), shut);
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_unit_shut_in_gives_up_in_five_seconds() {
    let mut f = Field::new();
    let u = f.unit(class::FOOTMAN, 1, [20, 30]);
    ring(&mut f, [20, 30], TREE);
    run(&mut f, 2);
    f.send(&[u], [50, 30]);
    let n = until_idle(&mut f, u, 200);
    eprintln!("ENCERRADO: {n} pasos");
    let here = f.at(u);
    run(&mut f, 300);
    assert_eq!(f.at(u), here);
    ring(&mut f, [20, 30], 0x90);
    run(&mut f, 200);
    assert_eq!(f.at(u), here, "the old order does not come back");
    f.send(&[u], [50, 30]);
    f.play(&[u], 60);
    assert_eq!(f.at(u), [50, 30]);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_pass_held_by_the_enemy_ends_the_march_and_a_short_wait_does_not() {
    for wait in [40u64, 2000] {
        let mut f = Field::new();
        wood(&mut f, |_, y| y == 30);
        let plug = f.unit(class::PEON, 2, [30, 30]);
        f.m.objects[plug].flags |= FLAG_GOD;
        let units = f.camp(8, [12, 28], 4);
        for &k in &units {
            f.sim.gameplay.actors[k].stance = 2;
        }
        f.send(&units, [52, 30]);
        run(&mut f, 160 + wait);
        if wait == 40 {
            (f.m.objects[plug].x, f.m.objects[plug].y) = (30, 5);
            f.fill(30..31, 5..6, 0x90);
            f.play(&units, 120);
            assert!(units.iter().all(|&k| f.away(k, [52, 30]) <= 4));
        } else {
            // Free again, those beside it fight who stands there.
            let of = |k: usize| f.sim.gameplay.actors[k].intent.clone();
            assert!(
                units
                    .iter()
                    .all(|&k| matches!(of(k), None | Some(Intent::Attack(_))))
            );
        }
    }
}

/// A big group after one unit: all of them come up to it, stand still round
/// it and go on when it does; nobody gives up while it can be reached.
#[test]
#[ignore = "Requires the installed original game archives"]
fn a_big_group_follows_and_stands_round_its_leader() {
    let mut f = Field::new();
    let leader = f.unit(class::FOOTMAN, 1, [30, 30]);
    let units = f.camp(80, [6, 20], 8);
    order(&mut f, "follow", &units, [0, 0], Some(leader));
    let mut to = [30, 30];
    for next in [None, Some([50, 14]), Some([14, 50])] {
        if let Some(p) = next {
            to = p;
            f.send(&[leader], p);
        }
        run(&mut f, 2300);
        assert_eq!(f.at(leader), to);
        let worst = units.iter().map(|&k| f.away(k, to)).max().unwrap();
        let lost = units.iter().filter(|&&k| idle(&f, k)).count();
        let here: Vec<_> = units.iter().map(|&k| f.at(k)).collect();
        run(&mut f, 100);
        let moved = (units.iter().zip(&here))
            .filter(|&(&k, &p)| f.at(k) != p)
            .count();
        eprintln!("SIGUEN 80 a {to:?}: peor {worst}, sin orden {lost}, se mueven {moved}");
        assert_eq!(lost, 0);
        assert!(worst <= 9, "{worst}");
        assert_eq!(moved, 0, "they stand still");
    }
    // The leader goes over the water: they all stop.
    f.fill(38..64, 0..64, WATER);
    f.fill(50..56, 28..34, 0x90);
    (f.m.objects[leader].x, f.m.objects[leader].y) = (53, 31);
    let mut n = 0;
    while n < 2400 && units.iter().any(|&k| !idle(&f, k)) {
        run(&mut f, 20);
        n += 20;
    }
    eprintln!("SIN CAMINO: parados en {n} pasos");
    let on = units.iter().filter(|&&k| !idle(&f, k)).count();
    assert_eq!(on, 0, "nobody pushes for ever");
}

/// The old rules are those of the games and replays made with them.
#[test]
#[ignore = "Requires the installed original game archives"]
fn older_rules_keep_following() {
    let mut f = Field::new();
    f.sim.gameplay.rules = 20;
    ring(&mut f, [40, 30], TREE);
    let friend = f.unit(class::FOOTMAN, 1, [40, 30]);
    let u = f.unit(class::FOOTMAN, 1, [30, 30]);
    order(&mut f, "follow", &[u], [40, 30], Some(friend));
    run(&mut f, 1500);
    assert!(f.sim.gameplay.actors[u].intent.is_some());
}
