//! Large armies sent where there is no room for them, and over bridges: who
//! finds no place at the point stops near it, for good, and nobody walks to
//! and fro without end (rules of version 18). `RETZAR_RULES=17` plays them
//! by the older rules, to compare.

use super::tests::ticks;
use super::travel_tests::{Field, TREE, WATER, wood};
use super::*;

/// How a march went.
#[derive(Debug, Default)]
pub(super) struct March {
    /// Seconds until the last one stopped, and until nine tenths had.
    pub(super) all: u64,
    pub(super) most: u64,
    /// The farthest from the point at the end.
    pub(super) worst: u16,
    /// Steps back to the cell just left, of all the steps.
    pub(super) back: usize,
    pub(super) steps: usize,
    /// Ticks a unit under way stood still, of all those under way.
    pub(super) stood: usize,
    pub(super) under_way: usize,
}
fn walking(f: &Field, k: usize) -> bool {
    f.sim.gameplay.actors[k].intent.is_some()
}
/// Plays until all stand, `seconds` at the most (`all` is then that), with
/// the checks of [`Field::play`].
pub(super) fn march(f: &mut Field, units: &[usize], to: [u16; 2], seconds: u64) -> March {
    let mut out = March::default();
    let mut last: Vec<[[u16; 2]; 2]> = units.iter().map(|&k| [f.at(k); 2]).collect();
    out.all = seconds;
    for n in 0..seconds * 20 {
        ticks(&mut f.sim, &mut f.m, &mut f.g, &f.lib, &f.c, 1);
        let mut cells = BTreeSet::new();
        for (&k, was) in units.iter().zip(&mut last) {
            let p = f.at(k);
            for p in movement::unit_block(&f.lib, &f.m.objects[k]) {
                if !cells.insert(p) {
                    let who: Vec<_> = (units.iter())
                        .filter(|&&k| movement::unit_block(&f.lib, &f.m.objects[k]).any(|q| q == p))
                        .map(|&k| (k, f.m.objects[k].class, f.at(k), &f.sim.gameplay.actors[k].walk))
                        .collect();
                    panic!("two units on {p:?} at tick {n}: {who:?}");
                }
            }
            let ground = f.sim.gameplay.pathing.cells.passable([p[0] as i32, p[1] as i32]);
            assert!(ground, "on closed ground at {p:?}");
            if p != was[1] {
                let d = p[0].abs_diff(was[1][0]).max(p[1].abs_diff(was[1][1]));
                assert_eq!(d, 1, "a leap");
                out.back += usize::from(p == was[0]);
                out.steps += 1;
                *was = [was[1], p];
            }
            if walking(f, k) {
                out.under_way += 1;
                out.stood += usize::from(!movement::stepping(&f.sim, k));
            }
        }
        let left = units.iter().filter(|&&k| walking(f, k)).count();
        if out.most == 0 && left * 10 <= units.len() {
            out.most = n / 20 + 1;
        }
        if left == 0 {
            out.all = n / 20 + 1;
            break;
        }
    }
    out.worst = units.iter().map(|&k| f.away(k, to)).max().unwrap_or(0);
    out
}
/// Once stopped nobody moves again.
fn still(f: &mut Field, units: &[usize], seconds: u64) {
    let here: Vec<_> = units.iter().map(|&k| f.at(k)).collect();
    ticks(&mut f.sim, &mut f.m, &mut f.g, &f.lib, &f.c, seconds * 20);
    assert_eq!(here, units.iter().map(|&k| f.at(k)).collect::<Vec<_>>());
    assert!(units.iter().all(|&k| f.sim.objects[k].order == OrderState::Idle));
}

/// A clearing with room for a third of the army, one way in.
fn clearing(f: &mut Field, door: usize) {
    wood(f, |x, y| {
        (30..40).contains(&x) && (25..35).contains(&y)
            || x < 30 && (30..30 + door).contains(&y)
    });
    f.fill(40..64, 0..64, TREE);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn an_army_too_large_for_the_place_stops_round_it() {
    for (n, door) in [(60, 2), (200, 2), (250, 1), (250, 3)] {
        let mut f = Field::new();
        clearing(&mut f, door);
        let units = f.camp(n, [2, 18], 14);
        f.send(&units, [35, 30]);
        let out = march(&mut f, &units, [35, 30], 240);
        eprintln!("CLARO {n}/{door}: {out:?}");
        assert!(out.all < 240, "somebody walks without end: {out:?}");
        still(&mut f, &units, 20);
        assert!(out.back * 25 <= out.steps, "{out:?}");
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn an_army_does_not_disturb_the_one_already_there() {
    let mut f = Field::new();
    let first = f.camp(100, [40, 25], 10);
    let there: Vec<_> = first.iter().map(|&k| f.at(k)).collect();
    let second = f.camp(150, [4, 22], 10);
    f.send(&second, [45, 30]);
    let out = march(&mut f, &second, [45, 30], 300);
    eprintln!("OCUPADO: {out:?}");
    assert_eq!(there, first.iter().map(|&k| f.at(k)).collect::<Vec<_>>());
    let all: Vec<usize> = first.iter().chain(&second).copied().collect();
    still(&mut f, &all, 20);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn armies_from_every_side_meet_at_one_point() {
    let mut f = Field::new();
    wood(&mut f, |x, y| (x * 7 + y * 13) % 11 > 1);
    let camps = [[2, 16], [48, 16], [2, 50], [48, 50]];
    for [x, y] in camps.map(|c: [u16; 2]| c.map(|n| n as usize)) {
        f.fill(x..x + 12, y..y + 12, 0x90);
    }
    let mut all = Vec::new();
    for from in camps {
        let units = f.camp(80, from, 10);
        f.send(&units, [32, 30]);
        all.extend(units);
    }
    let out = march(&mut f, &all, [32, 30], 300);
    eprintln!("CUATRO: {out:?}");
    still(&mut f, &all, 20);
}

/// A river along the map with a bridge down it, from row 27 on.
fn stream(f: &mut Field) {
    let b = f.unit(class::BRIDGE, 1, [28, 27]);
    let o = &mut f.m.objects[b];
    o.flags &= !FLAG_CONSTRUCTION;
    o.data.resize(o.data.len().max(60), 0);
    o.data[56] = 1;
    let [w, h] = f.lib.cell_footprint(&f.m.objects[b]);
    eprintln!("VERTICAL {w}x{h}");
    f.fill(0..64, 28..27 + h - 1, WATER);
}
/// Water from column 28 to 36 and a finished bridge over it.
fn river(f: &mut Field, rows: &[u16]) -> Vec<[u16; 4]> {
    let mut decks = Vec::new();
    for &y in rows {
        let b = f.unit(class::BRIDGE, 1, [27, y]);
        f.m.objects[b].flags &= !FLAG_CONSTRUCTION;
        let [w, h] = f.lib.cell_footprint(&f.m.objects[b]).map(|n| n as u16);
        decks.push([27, y, 27 + w - 1, y + h - 1]);
    }
    let last = decks[0][2] as usize;
    f.fill(28..last, 0..64, WATER);
    decks
}
#[test]
#[ignore = "Requires the installed original game archives"]
fn a_bridge_is_crossed_without_stops() {
    let mut f = Field::new();
    let decks = river(&mut f, &[28]);
    eprintln!("PUENTE {decks:?}");
    for (from, to) in [([10, 30], [54, 30]), ([54, 50], [8, 12])] {
        let u = f.unit(class::FOOTMAN, 1, from);
        f.send(&[u], to);
        let out = march(&mut f, &[u], to, 90);
        eprintln!("PUENTE 1: {out:?}");
        assert_eq!(out.worst, 0);
        assert!(out.stood <= 2, "{out:?}");
    }
}
#[test]
#[ignore = "Requires the installed original game archives"]
fn an_army_crosses_a_bridge() {
    for n in [12, 40, 100, 200] {
        let mut f = Field::new();
        river(&mut f, &[28]);
        let units = f.camp(n, [4, 22], 10);
        f.send(&units, [52, 30]);
        let out = march(&mut f, &units, [52, 30], 400);
        eprintln!("PUENTE {n}: {out:?}");
        assert!(units.iter().all(|&k| f.at(k)[0] > 33), "somebody stayed behind");
        still(&mut f, &units, 10);
    }
}
#[test]
#[ignore = "Requires the installed original game archives"]
fn two_armies_cross_a_bridge_both_ways() {
    for n in [6, 20, 60, 120] {
        let mut f = Field::new();
        let decks = river(&mut f, &[28]);
        let east = f.camp(n, [4, 22], 10);
        let west = f.camp(n, [44, 22], 10);
        f.send(&east, [50, 30]);
        f.send(&west, [10, 30]);
        let all: Vec<usize> = east.iter().chain(&west).copied().collect();
        let out = march(&mut f, &all, [32, 30], 400);
        let end = decks[0][2];
        let stay = east.iter().filter(|&&k| f.at(k)[0] <= end).count()
            + west.iter().filter(|&&k| f.at(k)[0] >= 27).count();
        eprintln!("DOS SENTIDOS {n}: {stay} sin cruzar, {out:?}");
        still(&mut f, &all, 10);
        assert_eq!(stay, 0);
        // A few pass each other without stopping.
        assert!(n > 6 || out.stood * 100 <= out.under_way, "{out:?}");
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn mixed_armies_cross_a_standing_bridge() {
    // Horse, foot, peasants and machines, both ways, several times over.
    let kinds = [class::FOOTMAN, class::PEON, 8, 4, 20];
    let mut f = Field::new();
    stream(&mut f);
    let mut sides = [Vec::new(), Vec::new()];
    for k in 0..30u16 {
        for (side, y) in [(0, 4), (1, 46)] {
            let p = [16 + (k % 8) * 3, y + (k / 8) * 3];
            sides[side].push(f.unit(kinds[k as usize % kinds.len()], 1, p));
        }
    }
    for turn in 0..3 {
        let [a, b] = if turn % 2 == 0 { [[30, 54], [30, 8]] } else { [[30, 8], [30, 54]] };
        f.send(&sides[0].clone(), a);
        f.send(&sides[1].clone(), b);
        let all: Vec<usize> = sides.iter().flatten().copied().collect();
        let out = march(&mut f, &all, [30, 31], 300);
        let stay = sides[0].iter().filter(|&&k| (f.at(k)[1] < 31) == (a[1] > 31)).count()
            + sides[1].iter().filter(|&&k| (f.at(k)[1] < 31) == (b[1] > 31)).count();
        eprintln!("MEZCLA {turn}: {stay} sin cruzar, {out:?}");
        assert_eq!(stay, 0);
        assert!(out.all < 120, "{out:?}");
        still(&mut f, &all, 5);
    }
}

/// Two computers with the same orders, one of them the other player's and
/// loaded from a save now and then, are never apart: neither the lanes of
/// the bridges nor where the units stood for the screen are part of a game.
#[test]
#[ignore = "Requires the installed original game archives"]
fn two_computers_agree_on_every_step_of_a_crossing() {
    let field = || {
        let mut f = Field::new();
        river(&mut f, &[28]);
        let east = f.camp(60, [4, 22], 10);
        let west = f.camp(60, [44, 22], 10);
        f.send(&east, [50, 30]);
        f.send(&west, [10, 30]);
        f
    };
    let (mut a, mut b) = (field(), field());
    (a.m.network, b.m.network) = (true, true);
    (a.m.viewer, b.m.viewer) = (Some(1), Some(2));
    for step in 0..1600 {
        if step % 97 == 50 {
            b.sim = serde_json::from_slice(&serde_json::to_vec(&b.sim).unwrap()).unwrap();
            b.m = serde_json::from_slice(&serde_json::to_vec(&b.m).unwrap()).unwrap();
        }
        for f in [&mut a, &mut b] {
            ticks(&mut f.sim, &mut f.m, &mut f.g, &f.lib, &f.c, 1);
        }
        assert_eq!(fingerprint(&a.sim, &a.m), fingerprint(&b.sim, &b.m), "at step {step}");
    }
}
