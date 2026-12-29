//! The movement of version 16 in the places where units used to stay behind:
//! woods, narrow passes, crowds, ways that close and points already taken.

use super::save_stress_tests::{round_trip, state};
use super::tests::{request, setup, ticks};
use super::*;

/// The word of a standing tree on grass, and of water.
pub(super) const TREE: u16 = 0x90 | 31 << 11;
pub(super) const WATER: u16 = 0;

pub(super) struct Field {
    pub(super) c: Catalog,
    pub(super) lib: ObjectLibrary,
    pub(super) m: MissionWorld,
    pub(super) g: MapGrid,
    pub(super) sim: Simulation,
    /// How often each unit was put on the cell it had just left.
    pub(super) back: usize,
    pub(super) steps: usize,
}
impl Field {
    pub(super) fn new() -> Self {
        let (c, lib, mut m, g, mut sim) = setup(1);
        m.game_rules.no_fog = true;
        m.kingdoms[1].computer = false;
        m.kingdoms[1].ai_mode = 0;
        sim.gameplay.ai.players.remove(&2);
        // The same places under older rules, to compare.
        if let Some(n) = std::env::var("RETZAR_RULES").ok().and_then(|n| n.parse().ok()) {
            sim.gameplay.rules = n;
        }
        Self {
            c,
            lib,
            m,
            g,
            sim,
            back: 0,
            steps: 0,
        }
    }
    pub(super) fn fill(&mut self, x: std::ops::Range<usize>, y: std::ops::Range<usize>, word: u16) {
        for cy in y {
            for cx in x.clone() {
                self.g.cells[cy * self.g.side + cx] = word;
            }
        }
    }
    pub(super) fn unit(&mut self, class: usize, owner: u8, p: [u16; 2]) -> usize {
        new_unit(&mut self.sim, &mut self.m, &self.lib, class, owner, 1, p).unwrap()
    }
    pub(super) fn camp(&mut self, n: usize, from: [u16; 2], wide: u16) -> Vec<usize> {
        (0..n as u16)
            .map(|k| {
                let p = [from[0] + k % wide, from[1] + k / wide];
                self.unit(class::FOOTMAN, 1, p)
            })
            .collect()
    }
    pub(super) fn send(&mut self, units: &[usize], to: [u16; 2]) {
        let order = request("move", units.to_vec(), to, None);
        issue(
            &mut self.sim,
            &mut self.m,
            &self.g,
            &self.lib,
            &self.c,
            &order,
        )
        .unwrap();
    }
    pub(super) fn at(&self, k: usize) -> [u16; 2] {
        [self.m.objects[k].x, self.m.objects[k].y]
    }
    pub(super) fn away(&self, k: usize, p: [u16; 2]) -> u16 {
        let q = self.at(k);
        q[0].abs_diff(p[0]).max(q[1].abs_diff(p[1]))
    }
    /// Plays until every unit is idle, `seconds` at the most; no two on one
    /// cell, nobody on a tree or in the water, each step to the next cell.
    pub(super) fn play(&mut self, units: &[usize], seconds: u64) -> u64 {
        let mut last: Vec<[[u16; 2]; 2]> = units.iter().map(|&k| [self.at(k); 2]).collect();
        for n in 0..seconds * 20 {
            ticks(
                &mut self.sim,
                &mut self.m,
                &mut self.g,
                &self.lib,
                &self.c,
                1,
            );
            let mut cells = BTreeSet::new();
            for (&k, was) in units.iter().zip(&mut last) {
                let p = self.at(k);
                assert!(cells.insert(p), "two units on {p:?}");
                let word = self.g.cells[p[1] as usize * self.g.side + p[0] as usize];
                let cells = &self.sim.gameplay.pathing.cells;
                let open = word == 0x90 || cells.passable([p[0] as i32, p[1] as i32]);
                assert!(open, "a unit on closed ground at {p:?}");
                if p != was[1] {
                    let d = p[0].abs_diff(was[1][0]).max(p[1].abs_diff(was[1][1]));
                    assert_eq!(d, 1, "a leap");
                    self.back += usize::from(p == was[0]);
                    self.steps += 1;
                    *was = [was[1], p];
                }
            }
            if units
                .iter()
                .all(|&k| self.sim.gameplay.actors[k].intent.is_none())
            {
                return n;
            }
        }
        let left: Vec<_> = units
            .iter()
            .filter(|&&k| self.sim.gameplay.actors[k].intent.is_some())
            .map(|&k| (k, self.at(k), &self.sim.gameplay.actors[k].movement))
            .take(3)
            .collect();
        panic!("still on the way after {seconds} s: {left:?}");
    }
}

/// A wood from column 24 to 40 across the whole map, with the cells of
/// `open` left clear.
pub(super) fn wood(f: &mut Field, open: impl Fn(usize, usize) -> bool) {
    for y in 0..64 {
        for x in 24..40 {
            if !open(x, y) {
                f.fill(x..x + 1, y..y + 1, TREE);
            }
        }
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_unit_finds_its_way_through_a_winding_wood() {
    let mut f = Field::new();
    // A path one cell wide that winds up and down four times.
    wood(&mut f, |x, y| {
        let (lane, end) = (x % 4 == 0, if (x / 4) % 2 == 0 { 50 } else { 10 });
        lane && (10..=50).contains(&y) || y == end
    });
    let u = f.unit(class::FOOTMAN, 1, [10, 30]);
    f.send(&[u], [54, 30]);
    f.play(&[u], 400);
    assert_eq!(f.at(u), [54, 30]);
    assert_eq!(f.back, 0, "it never turned back");
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_small_group_crosses_scattered_trees() {
    let mut f = Field::new();
    wood(&mut f, |x, y| (x * 7 + y * 13) % 5 > 1);
    let units = f.camp(12, [8, 28], 4);
    f.send(&units, [54, 30]);
    f.play(&units, 120);
    assert!(units.iter().all(|&k| f.away(k, [54, 30]) <= 5));
    assert!(f.back * 50 <= f.steps, "{} of {}", f.back, f.steps);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn an_army_goes_through_a_narrow_pass_and_nobody_stays_behind() {
    for (wide, limit) in [(1, 300), (2, 200), (4, 100)] {
        let mut f = Field::new();
        wood(&mut f, |_, y| (30..30 + wide).contains(&y));
        let units = f.camp(100, [6, 24], 10);
        f.send(&units, [52, 30]);
        let n = f.play(&units, limit);
        let worst = units.iter().map(|&k| f.away(k, [52, 30])).max().unwrap();
        eprintln!("PASO {wide}: {} s, back {}/{}", n / 20, f.back, f.steps);
        assert!(worst <= 11, "one stopped {worst} cells away");
        assert!(f.back * 50 <= f.steps, "{} of {}", f.back, f.steps);
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn two_columns_cross_in_a_corridor_one_cell_wide() {
    let mut f = Field::new();
    wood(&mut f, |_, y| y == 30);
    let east = f.camp(6, [18, 28], 3);
    let west = f.camp(6, [43, 28], 3);
    f.send(&east, [50, 40]);
    f.send(&west, [14, 40]);
    let all: Vec<usize> = east.iter().chain(&west).copied().collect();
    f.play(&all, 120);
    assert!(east.iter().all(|&k| f.away(k, [50, 40]) <= 4));
    assert!(west.iter().all(|&k| f.away(k, [14, 40]) <= 4));
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn idle_friends_step_aside_only_when_there_is_no_way_round() {
    let mut f = Field::new();
    wood(&mut f, |_, y| y == 30);
    let plug: Vec<usize> = [28, 29, 30]
        .map(|x| f.unit(class::FOOTMAN, 1, [x, 30]))
        .to_vec();
    let u = f.unit(class::FOOTMAN, 1, [16, 30]);
    f.send(&[u], [50, 30]);
    let all: Vec<usize> = plug.iter().copied().chain([u]).collect();
    f.play(&all, 120);
    assert_eq!(f.at(u), [50, 30]);
    // In the open they are gone round and stay where they are.
    let mut f = Field::new();
    let wall = f.camp(8, [30, 26], 1);
    let before: Vec<_> = wall.iter().map(|&k| f.at(k)).collect();
    let u = f.unit(class::FOOTMAN, 1, [16, 30]);
    f.send(&[u], [44, 30]);
    f.play(&[u], 60);
    assert_eq!(f.at(u), [44, 30]);
    let after: Vec<_> = wall.iter().map(|&k| f.at(k)).collect();
    assert_eq!(before, after);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_taken_point_gets_its_units_all_round_it() {
    let mut f = Field::new();
    let first = f.unit(class::FOOTMAN, 1, [40, 30]);
    // One after another, each on its own.
    let units = f.camp(30, [8, 27], 5);
    for &k in &units {
        f.send(&[k], [40, 30]);
    }
    f.play(&units, 90);
    assert_eq!(f.at(first), [40, 30]);
    let worst = units.iter().map(|&k| f.away(k, [40, 30])).max().unwrap();
    assert!(worst <= 5, "{worst}");
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_new_destination_is_taken_on_the_way() {
    let mut f = Field::new();
    wood(&mut f, |_, y| (30..32).contains(&y));
    let units = f.camp(20, [8, 28], 5);
    f.send(&units, [52, 30]);
    for _ in 0..200 {
        ticks(&mut f.sim, &mut f.m, &mut f.g, &f.lib, &f.c, 1);
    }
    f.send(&units, [12, 50]);
    f.play(&units, 90);
    assert!(units.iter().all(|&k| f.away(k, [12, 50]) <= 5));
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_way_that_closes_is_found_again_elsewhere() {
    let mut f = Field::new();
    wood(&mut f, |_, y| y == 30 || y == 8);
    let u = f.unit(class::FOOTMAN, 1, [18, 30]);
    f.send(&[u], [50, 30]);
    ticks(&mut f.sim, &mut f.m, &mut f.g, &f.lib, &f.c, 200);
    assert!(f.at(u)[0] > 24, "in the pass");
    // The pass closes ahead of it.
    f.fill(36..37, 30..31, TREE);
    f.play(&[u], 120);
    assert_eq!(f.at(u), [50, 30]);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_place_out_of_reach_is_approached_once_and_the_order_ends() {
    let mut f = Field::new();
    f.fill(30..64, 0..64, WATER);
    f.fill(44..50, 28..34, 0x90);
    let units = f.camp(9, [8, 28], 3);
    f.send(&units, [47, 30]);
    f.play(&units, 60);
    assert!(units.iter().all(|&k| f.at(k)[0] >= 25), "at the shore");
    let here: Vec<_> = units.iter().map(|&k| f.at(k)).collect();
    ticks(&mut f.sim, &mut f.m, &mut f.g, &f.lib, &f.c, 200);
    assert_eq!(here, units.iter().map(|&k| f.at(k)).collect::<Vec<_>>());
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn an_army_surrounds_what_it_attacks() {
    let mut f = Field::new();
    wood(&mut f, |_, y| (29..32).contains(&y));
    let foe = f.unit(class::FOOTMAN, 2, [50, 30]);
    f.m.objects[foe].flags |= FLAG_GOD;
    f.sim.gameplay.actors[foe].stance = 2;
    let units = f.camp(12, [8, 28], 4);
    let order = request("attack", units.clone(), [50, 30], Some(foe));
    issue(&mut f.sim, &mut f.m, &f.g, &f.lib, &f.c, &order).unwrap();
    ticks(&mut f.sim, &mut f.m, &mut f.g, &f.lib, &f.c, 1200);
    let beside = units.iter().filter(|&&k| f.away(k, [50, 30]) == 1).count();
    assert_eq!(beside, 8, "every side of it");
    assert!(units.iter().all(|&k| f.away(k, [50, 30]) <= 6));
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_march_saved_half_way_goes_on_as_it_was() {
    let play = |save: bool| {
        let mut f = Field::new();
        wood(&mut f, |x, y| (x * 7 + y * 13) % 5 > 1);
        let units = f.camp(40, [6, 26], 8);
        f.send(&units, [54, 30]);
        ticks(&mut f.sim, &mut f.m, &mut f.g, &f.lib, &f.c, 173);
        if save {
            let selection = crate::menu::Selection::Random { side: 64, seed: 1 };
            let (g, m, sim) = round_trip(&f.g, &f.m, &f.sim, selection).unwrap();
            (f.g, f.m, f.sim) = (g, m, sim);
        }
        ticks(&mut f.sim, &mut f.m, &mut f.g, &f.lib, &f.c, 500);
        (fingerprint(&f.sim, &f.m), state(&f.g, &f.m, &f.sim))
    };
    let (a, b) = (play(false), play(true));
    assert_eq!(a.0, b.0);
    assert!(a.1 == b.1, "{:?}", {
        super::save_stress_tests::differences(&a.1, &b.1, 5)
    });
    assert!(a == play(false), "the same game twice");
}
