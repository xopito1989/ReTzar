//! The stone bridges as ground to walk on (rules of version 23): entered at
//! either end, walked all over, crossed both ways, stopped on, and never shut
//! by who stands on them.

use super::crowd_tests::{March, march};
use super::pathing::{BRIDGE, KIND, LAND, SHORE, WATER as WET};
use super::pathing_stress_tests::{Map, open_random};
use super::tests::{request, ticks};
use super::travel_tests::{Field, WATER};
use super::*;

/// A finished bridge over a river, crossed from left to right or, `down`,
/// from top to bottom.
struct Span {
    f: Field,
    bridge: usize,
    down: bool,
    /// Its first and last cell along it, and between the rails across it.
    along: [i32; 2],
    across: [i32; 2],
}
impl Span {
    fn new(down: bool) -> Self {
        let mut f = Field::new();
        let at = if down { [28, 27] } else { [27, 28] };
        let bridge = f.unit(class::BRIDGE, 1, at);
        let o = &mut f.m.objects[bridge];
        o.flags &= !FLAG_CONSTRUCTION;
        turn_gate(o, u8::from(down));
        let r = movement::footprint_rect(&f.lib, &f.m.objects[bridge]);
        let [x0, y0, x1, y1] = r.map(|n| n as usize);
        if down {
            f.fill(0..64, y0 + 1..y1, WATER);
        } else {
            f.fill(x0 + 1..x1, 0..64, WATER);
        }
        let a = usize::from(down);
        Self {
            f,
            bridge,
            down,
            along: [r[a], r[a + 2]],
            across: [r[1 - a] + 1, r[3 - a] - 1],
        }
    }
    /// The point `a` along it and `c` across it.
    fn cell(&self, a: i32, c: i32) -> [u16; 2] {
        if self.down {
            [c as u16, a as u16]
        } else {
            [a as u16, c as u16]
        }
    }
    fn middle(&self) -> i32 {
        (self.across[0] + self.across[1]) / 2
    }
    fn where_along(&self, k: usize) -> i32 {
        i32::from(self.f.at(k)[usize::from(self.down)])
    }
    /// `n` units of these kinds camped before one end, or past the other.
    fn camp(&mut self, n: usize, kinds: &[usize], past: bool) -> Vec<usize> {
        let large = kinds.iter().any(|&k| k == CATAPULT);
        let (gap, wide) = if large { (3, 5) } else { (1, 10) };
        (0..n as i32)
            .map(|k| {
                let back = (k / wide) * gap;
                let a = if past {
                    self.along[1] + 6 + back
                } else {
                    self.along[0] - 6 - back
                };
                let c = self.middle() + (k % wide - wide / 2) * gap;
                let p = self.cell(a, c);
                self.f.unit(kinds[k as usize % kinds.len()], 1, p)
            })
            .collect()
    }
    /// `n` units standing about the deck with nothing to do, side by side.
    fn crowd(&mut self, n: usize, kind: usize, owner: u8) -> Vec<usize> {
        let size = if kind == CATAPULT { 2 } else { 1 };
        let mut out = Vec::new();
        for a in (self.along[0]..=self.along[1] - size + 1).step_by(size as usize) {
            for c in (self.across[0]..=self.across[1] - size + 1).step_by(size as usize) {
                if out.len() < n {
                    let p = self.cell(a, c);
                    out.push(self.f.unit(kind, owner, p));
                }
            }
        }
        out
    }
    /// The right click on the bridge at a cell of it.
    fn click(&mut self, units: &[usize], to: [u16; 2]) {
        let order = request("context", units.to_vec(), to, Some(self.bridge));
        let f = &mut self.f;
        issue(&mut f.sim, &mut f.m, &f.g, &f.lib, &f.c, &order).unwrap();
    }
    fn march(&mut self, units: &[usize], to: [u16; 2], seconds: u64) -> March {
        march(&mut self.f, units, to, seconds)
    }
    fn ticks(&mut self, n: u64) {
        let f = &mut self.f;
        ticks(&mut f.sim, &mut f.m, &mut f.g, &f.lib, &f.c, n);
    }
    fn crossed(&self, units: &[usize], past: bool) -> usize {
        let over = |&&k: &&usize| {
            let a = self.where_along(k);
            if past {
                a > self.along[1]
            } else {
                a < self.along[0]
            }
        };
        units.iter().filter(over).count()
    }
}
const CATAPULT: usize = 20;
/// Foot, peasants, archers, horse and machines.
const MIX: [usize; 5] = [class::FOOTMAN, class::PEON, 8, 4, CATAPULT];

/// The click on a bridge's cell leads to that cell. It led to the building:
/// whoever clicked on it stopped a cell before it, for good.
#[test]
#[ignore = "Requires the installed original game archives"]
fn a_click_on_the_bridge_goes_to_that_cell() {
    for down in [false, true] {
        for n in [1, 5, 20] {
            for inside in [1, 5, 9] {
                let mut s = Span::new(down);
                let units = s.camp(n, &[class::FOOTMAN], false);
                let to = s.cell(s.along[0] + inside, s.middle());
                s.click(&units, to);
                let out = s.march(&units, to, 60);
                assert!(out.all < 60, "{down} {n} {inside}: {out:?}");
                let near = units.iter().map(|&k| s.f.away(k, to)).min().unwrap();
                assert!(near <= u16::from(n > 1), "{down} {n} {inside}");
                assert!(out.worst <= 5, "{down} {n} {inside}: {out:?}");
            }
        }
    }
    // By the rules of the games already saved nothing changes.
    let mut s = Span::new(false);
    s.f.sim.gameplay.rules = 22;
    let units = s.camp(1, &[class::FOOTMAN], false);
    let to = s.cell(s.along[0] + 5, s.middle());
    s.click(&units, to);
    s.march(&units, to, 60);
    assert!(s.where_along(units[0]) < s.along[0]);
}

/// Every cell between the rails can be walked to and stopped on, from both
/// banks, and from there on to the other one.
#[test]
#[ignore = "Requires the installed original game archives"]
fn every_cell_of_the_deck_is_ground() {
    for down in [false, true] {
        let mut s = Span::new(down);
        let one = s.camp(1, &[class::FOOTMAN], false)[0];
        let [lo, hi] = s.along;
        for a in lo..=hi {
            for c in s.across[0]..=s.across[1] {
                let to = s.cell(a, c);
                s.click(&[one], to);
                let out = s.march(&[one], to, 30);
                assert_eq!(out.worst, 0, "{down} {to:?}");
                assert!(out.stood <= 2, "{down} {to:?}: {out:?}");
                // Off by one end and by the other in turns.
                let end = if (a + c) % 2 == 0 { lo - 3 } else { hi + 3 };
                let to = s.cell(end, s.middle());
                s.f.send(&[one], to);
                assert_eq!(s.march(&[one], to, 30).worst, 0, "{down} {to:?}");
            }
        }
        // The rails alone are closed.
        let r = movement::footprint_rect(&s.f.lib, &s.f.m.objects[s.bridge]);
        for y in r[1]..=r[3] {
            for x in r[0]..=r[2] {
                let c = if down { x } else { y };
                let deck = (s.across[0]..=s.across[1]).contains(&c);
                assert_eq!(
                    s.f.sim.gameplay.pathing.cells.passable([x, y]),
                    deck,
                    "{x} {y}"
                );
            }
        }
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn groups_cross_it_both_ways() {
    for down in [false, true] {
        for (n, kinds) in [
            (1, &MIX[..1]),
            (20, &MIX[..4]),
            (100, &MIX[..1]),
            (15, &MIX[..]),
        ] {
            // One way.
            let mut s = Span::new(down);
            let units = s.camp(n, kinds, false);
            let to = s.cell(s.along[1] + 12, s.middle());
            s.f.send(&units, to);
            let out = s.march(&units, to, 200);
            assert_eq!(s.crossed(&units, true), n, "{down} {n}: {out:?}");
            // Two groups against each other.
            let mut s = Span::new(down);
            let (one, two) = (s.camp(n, kinds, false), s.camp(n, kinds, true));
            let (past, before) = (
                s.cell(s.along[1] + 12, s.middle()),
                s.cell(s.along[0] - 12, s.middle()),
            );
            s.f.send(&one, past);
            s.f.send(&two, before);
            let all: Vec<usize> = one.iter().chain(&two).copied().collect();
            let out = s.march(&all, past, 300);
            assert!(out.all < 300, "{down} {n}: {out:?}");
            assert_eq!(s.crossed(&one, true), n, "{down} {n}: {out:?}");
            assert_eq!(s.crossed(&two, false), n, "{down} {n}: {out:?}");
        }
    }
}

/// Whoever stands on the deck steps aside for who crosses: one's own and an
/// ally's, foot and machines, up to a deck full from end to end.
#[test]
#[ignore = "Requires the installed original game archives"]
fn who_stands_on_it_does_not_shut_it() {
    for down in [false, true] {
        for (standing, owner, n) in [
            (class::FOOTMAN, 1, 5),
            (class::FOOTMAN, 1, 40),
            (class::FOOTMAN, 2, 20),
            (CATAPULT, 1, 3),
            (CATAPULT, 1, 10),
            (CATAPULT, 2, 5),
        ] {
            for kind in [class::FOOTMAN, CATAPULT] {
                let mut s = Span::new(down);
                (s.f.m.diplomacy[1], s.f.m.diplomacy[8]) = (0x41, 0x41);
                s.crowd(n, standing, owner);
                let units = s.camp(10, &[kind], false);
                let to = s.cell(s.along[1] + 10, s.middle());
                s.f.send(&units, to);
                let out = s.march(&units, to, 150);
                let what = format!("{down} {standing}/{owner} x{n}, {kind}: {out:?}");
                assert_eq!(s.crossed(&units, true), 10, "{what}");
            }
        }
    }
    // An enemy does not, nor who was told to hold its ground.
    for (owner, stance) in [(2, 0), (1, 1)] {
        let mut s = Span::new(false);
        let there = s.crowd(5, class::FOOTMAN, owner);
        for &k in &there {
            s.f.sim.gameplay.actors[k].stance = stance;
            s.f.m.objects[k].flags |= FLAG_GOD;
        }
        let at: Vec<_> = there.iter().map(|&k| s.f.at(k)).collect();
        let one = s.camp(1, &[class::PEON], false);
        s.f.m.objects[one[0]].flags |= FLAG_GOD;
        let to = s.cell(s.along[1] + 10, s.middle());
        s.f.send(&one, to);
        s.ticks(200);
        assert_eq!(s.crossed(&one, true), 0);
        if stance == 1 {
            assert_eq!(at, there.iter().map(|&k| s.f.at(k)).collect::<Vec<_>>());
        }
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn new_orders_are_followed_in_the_middle_of_it() {
    for down in [false, true] {
        for (n, kinds) in [(1, &MIX[..1]), (30, &MIX[..4]), (10, &MIX[..])] {
            let mut s = Span::new(down);
            let units = s.camp(n, kinds, false);
            let past = s.cell(s.along[1] + 10, s.middle());
            let before = s.cell(s.along[0] - 10, s.middle());
            s.f.send(&units, past);
            for _ in 0..600 {
                s.ticks(1);
                if s.where_along(units[0]) >= s.along[0] + 4 {
                    break;
                }
            }
            // Back again before they are over.
            s.f.send(&units, before);
            let out = s.march(&units, before, 200);
            assert_eq!(s.crossed(&units, false), n, "{down} {n}: {out:?}");
            // To the middle of it, where they stop; and on from there.
            let mid = s.cell(s.along[0] + 5, s.middle());
            s.click(&units, mid);
            let out = s.march(&units, mid, 100);
            assert!(out.all < 100, "{down} {n}: {out:?}");
            assert!(units.iter().any(|&k| s.f.away(k, mid) <= 1), "{down} {n}");
            s.f.send(&units, past);
            let out = s.march(&units, past, 200);
            assert_eq!(s.crossed(&units, true), n, "{down} {n}: {out:?}");
        }
    }
}

/// The bridges the site test lets lay over water at the shores of a random
/// map: the object and its rect.
fn sites(map: &Map, way: u8) -> Vec<(MapObject, [i32; 4])> {
    let unit = map
        .m
        .objects
        .iter()
        .find(|o| o.class == class::PEON)
        .unwrap();
    let mut o = unit.clone();
    (o.class, o.variant, o.flags, o.data) = (class::BRIDGE, 0, 0, vec![0; 77]);
    o.custom_image.clear();
    turn_gate(&mut o, way);
    let cells = &map.sim.gameplay.pathing.cells;
    let a = usize::from(way);
    let mut out = Vec::new();
    for y in 3..map.g.side as u16 - 16 {
        for x in 3..map.g.side as u16 - 16 {
            (o.x, o.y) = (x, y);
            let r = movement::footprint_rect(&map.lib, &o);
            let mid = (r[a] + r[a + 2]) / 2;
            let wet = (r[1 - a]..=r[3 - a]).all(|c| {
                let p = if way == 0 { [mid, c] } else { [c, mid] };
                cells.at(p) & KIND == WET
            });
            if wet && site_test(&map.sim, &map.m, &map.g, &map.lib, &o) {
                out.push((o.clone(), r));
            }
        }
    }
    out
}
/// A bridge that ends on the shore just before the land is joined to it: the
/// shore was drawn as ground and closed, and the bridge led nowhere.
#[test]
#[ignore = "Requires the installed original game archives"]
fn a_bridge_that_reaches_the_shore_is_joined_to_the_land() {
    let (mut joined, mut crossed) = (0, 0);
    for seed in [1, 2] {
        let mut map = open_random(128, seed);
        for way in 0..2u8 {
            let a = usize::from(way);
            for (n, (o, r)) in sites(&map, way).into_iter().enumerate() {
                let mut cells = map.sim.gameplay.pathing.cells.clone();
                let landing = cells.landing(r, way == 1);
                cells.landings = false;
                assert!(cells.landing(r, way == 1).is_empty());
                for p in &landing {
                    assert_eq!(cells.at(*p) & KIND, SHORE);
                    let out = (r[a] - p[a]).max(p[a] - r[a + 2]);
                    assert!((1..=2).contains(&out), "{p:?} {r:?}");
                    assert!(r[1 - a] < p[1 - a] && p[1 - a] < r[3 - a]);
                }
                let mouth = |edge: i32| landing.iter().any(|p| (p[a] - edge).abs() == 1);
                if !mouth(r[a]) || !mouth(r[a + 2]) || n % 7 != 0 {
                    continue;
                }
                joined += 1;
                // Laid there, a walker crosses it.
                let before = map.sim.gameplay.pathing.cells.clone();
                let (sim, m, lib) = (&mut map.sim, &mut map.m, &map.lib);
                let b = new_unit(sim, m, lib, class::BRIDGE, 1, 1, [o.x, o.y]).unwrap();
                m.objects[b].flags &= !FLAG_CONSTRUCTION;
                turn_gate(&mut m.objects[b], way);
                movement::refresh(sim, m, &map.g, lib);
                // Nothing but the bridge and its landing is different.
                let now = &map.sim.gameplay.pathing.cells;
                for k in 0..now.word.len() {
                    let p = [(k % now.side) as i32, (k / now.side) as i32];
                    let own = r[0] <= p[0] && p[0] <= r[2] && r[1] <= p[1] && p[1] <= r[3];
                    let want = if landing.contains(&p) { BRIDGE } else { 0 };
                    assert!(own || before.word[k] | want == now.word[k], "{p:?}");
                }
                let bank = |edge: i32, d: i32| {
                    (1..6)
                        .flat_map(|k| (r[1 - a]..=r[3 - a]).map(move |c| (k, c)))
                        .find_map(|(k, c)| {
                            let p = if way == 0 {
                                [edge + d * k, c]
                            } else {
                                [c, edge + d * k]
                            };
                            let open = now.at(p) & KIND == LAND && now.free(1, p);
                            open.then_some([p[0] as u16, p[1] as u16])
                        })
                };
                if let (Some(from), Some(to)) = (bank(r[a], -1), bank(r[a + 2], 1)) {
                    let u = new_unit(
                        &mut map.sim,
                        &mut map.m,
                        &map.lib,
                        class::FOOTMAN,
                        1,
                        1,
                        from,
                    )
                    .unwrap();
                    let order = request("move", vec![u], to, None);
                    issue(&mut map.sim, &mut map.m, &map.g, &map.lib, &map.c, &order).unwrap();
                    ticks(&mut map.sim, &mut map.m, &mut map.g, &map.lib, &map.c, 500);
                    let x = &map.m.objects[u];
                    let at = [x.x, x.y].map(i32::from);
                    assert!(
                        at[a] > r[a + 2],
                        "over {r:?} from {from:?} to {to:?}: {at:?}"
                    );
                    crossed += 1;
                    vanish(&mut map.sim, &mut map.m, u);
                }
                // Gone, the shore is closed again.
                vanish(&mut map.sim, &mut map.m, b);
                movement::refresh(&mut map.sim, &map.m, &map.g, &map.lib);
                for p in &landing {
                    assert!(!map.sim.gameplay.pathing.cells.passable(*p));
                }
            }
        }
    }
    eprintln!("ORILLAS {joined} {crossed}");
    assert!(joined >= 5 && crossed >= 5);
}

/// One of two computers loads its game from a save now and then while a full
/// deck makes way: they are never apart.
#[test]
#[ignore = "Requires the installed original game archives"]
fn two_computers_agree_while_the_deck_makes_way() {
    let field = || {
        let mut s = Span::new(true);
        s.crowd(20, class::FOOTMAN, 1);
        let (one, two) = (s.camp(15, &MIX, false), s.camp(15, &MIX, true));
        let to = s.cell(s.along[0] + 5, s.middle());
        s.click(&one, to);
        let to = s.cell(s.along[0] - 10, s.middle());
        s.f.send(&two, to);
        s.f
    };
    let (mut a, mut b) = (field(), field());
    (a.m.network, b.m.network) = (true, true);
    (a.m.viewer, b.m.viewer) = (Some(1), Some(2));
    for step in 0..1200 {
        if step % 97 == 50 {
            b.sim = serde_json::from_slice(&serde_json::to_vec(&b.sim).unwrap()).unwrap();
            b.m = serde_json::from_slice(&serde_json::to_vec(&b.m).unwrap()).unwrap();
        }
        for f in [&mut a, &mut b] {
            ticks(&mut f.sim, &mut f.m, &mut f.g, &f.lib, &f.c, 1);
        }
        assert_eq!(
            fingerprint(&a.sim, &a.m),
            fingerprint(&b.sim, &b.m),
            "at step {step}"
        );
    }
}

/// Two armies sent across a real map's bridge at once, each to a point beside
/// the other end: nobody is left standing on the bridge.
#[test]
#[ignore = "Requires the installed original game archives"]
fn nobody_stays_on_it_when_sent_right_beside_it() {
    // Cells from the end of the bridge to the point.
    for gap in [2, 3, 5, 7] {
        let mut map = open_random(96, 741);
        map.m.cheats.agreed = 255;
        let owner = map.m.player();
        for o in &mut map.m.objects {
            if o.owner != owner && (crate::selection::unit(o) || o.building()) {
                o.flags |= FLAG_INACTIVE;
            }
        }
        let [x, y] = [26u16, 23];
        let b = new_unit(
            &mut map.sim,
            &mut map.m,
            &map.lib,
            class::BRIDGE,
            owner,
            1,
            [x, y],
        )
        .unwrap();
        map.m.objects[b].flags &= !FLAG_CONSTRUCTION;
        turn_gate(&mut map.m.objects[b], 0);
        movement::refresh(&mut map.sim, &map.m, &map.g, &map.lib);
        let [w, h] = map.lib.cell_footprint(&map.m.objects[b]).map(|n| n as u16);
        let middle = y + h / 2;
        let mut armies = [vec![], vec![]];
        for (k, from) in [x - 5, x + w + 4].into_iter().enumerate() {
            for (_, d) in (0..6i32)
                .flat_map(|r| (-r..=r).flat_map(move |a| (-r..=r).map(move |b| (r, [a, b]))))
                .filter(|(r, d)| d[0].abs().max(d[1].abs()) == *r)
            {
                let n = armies[k].len();
                if n >= 24 {
                    break;
                }
                let request = Request {
                    order: "cheat".into(),
                    cell: Some([
                        (i32::from(from) + d[0]) as u16,
                        (i32::from(middle) + d[1]) as u16,
                    ]),
                    cheat: Some(cheats::Cheat::Spawn {
                        class: if n < 1 { CATAPULT } else { class::FOOTMAN },
                        civ: 1,
                        owner,
                    }),
                    ..Default::default()
                };
                let before = map.m.objects.len();
                let _ = issue(&mut map.sim, &mut map.m, &map.g, &map.lib, &map.c, &request);
                armies[k].extend(before..map.m.objects.len());
            }
            assert_eq!(armies[k].len(), 24);
        }
        for (k, to) in [x + w - 1 + gap, x - gap].into_iter().enumerate() {
            let order = request("move", armies[k].clone(), [to, middle], None);
            issue(&mut map.sim, &mut map.m, &map.g, &map.lib, &map.c, &order).unwrap();
        }
        ticks(&mut map.sim, &mut map.m, &mut map.g, &map.lib, &map.c, 1000);
        for (k, army) in armies.iter().enumerate() {
            for &i in army {
                let o = &map.m.objects[i];
                let over = if k == 0 { o.x >= x + w } else { o.x < x };
                assert!(over, "{gap} from the end: {i} of {k} at {:?}", [o.x, o.y]);
                assert!(map.sim.gameplay.actors[i].movement.is_none());
            }
        }
    }
}
