//! How units get to where they are sent, from the rules of version 16 on.
//!
//! The original's search (0x4a9060) gives up after 128 cells and leads to
//! the best one it saw, a group walks one path shifted by each unit's place
//! without looking at the ground, and a unit whose way is taken for a moment
//! drops its order: units stayed behind at the first wood or narrow pass.
//! Here a unit first finds a whole way over what stands still, then walks it
//! a stretch at a time, going round who stands there, waiting for who is
//! passing and, where there is no way round, changing places with who comes
//! the other way or asking an idle friend to step aside. A step takes the
//! time it always took ([`movement::step`]).
//!
//! Everything is worked out on integers and in a fixed order: every computer
//! of a network game, and every replay, finds the same ways.

use super::movement::{
    self, Begin, GroupPath, Op, arrived, block, enters, occupant, on_map, step,
    target_rect,
};
use super::pathing::{Cells, Cost, GATEWAY, OCCUPIED, Query, TRANSIT};
use super::*;
use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};
use std::sync::Arc;

/// A unit held up looks again every step of the simulation.
const POLL_MS: u64 = 50;
/// Cells of its way a unit plans ahead, and the cells looked at for it.
const AHEAD: usize = 12;
const LEG_NODES: usize = 320;
/// Polls behind a unit on the move before looking for a way round it, and
/// before anything more than waiting is tried.
const PATIENCE: u32 = 4;
const HELD: u32 = 10;
/// Polls before a gate's cells the unit waits, as the original does.
const GATE_POLLS: u32 = 50;
/// Without getting nearer for this long, the whole way is looked for again;
/// after so many of those the walk fails.
const STUCK_MS: u64 = 3000;
const TRIES: u8 = 5;
/// Near its target a unit that has to get beside it or within its range
/// gives up sooner: who sent it chooses another.
const CROWDED: u32 = 30;
/// From version 18 on: how many cells nearer than ever a walk has to get for
/// its tries to count anew, and how many free places round a taken one it
/// goes to before it stops where it is.
const NEARER: u32 = 4;
const SETTLES: u8 = 6;
/// How many cells of its own a unit looks for where its group gathers.
const NESTS: u8 = 12;
/// The same tries for who stands in a queue that is still on the move, those
/// ahead go on or give up first; and near its place, where there may be no
/// room left for more.
const QUEUE_TRIES: u8 = 20;
const QUEUE_TRIES_NEAR: u8 = 4;
/// How far from its middle a unit keeps its place in a group.
const SPREAD: i32 = 9;

/// From version 19 on a group gathers without fuss: how near its place one of
/// its units may stop when others are in the way, by how many they are; and
/// how soon one near its place that gets no nearer looks for another.
fn slack(count: usize) -> u8 {
    match count {
        0..=1 => 0,
        2..=11 => 1,
        12..=39 => 2,
        40..=119 => 3,
        _ => 4,
    }
}
const IDLE_MS: u64 = 1000;
const IDLE_POLLS: u32 = 3;
/// How wide a group of `count` units gathers round its middle: a cell of its
/// own each, and some room between to walk in.
fn breadth(count: i32, area: i32) -> i32 {
    // Whole numbers alone, the same on every machine of a network game.
    ((count * area * 3025).max(0).isqrt() + 150) / 100
}

/// How far from the point the block of `count` units called together reaches.
fn block_radius(count: i32, area: i32) -> i32 {
    ((count * area).max(0).isqrt() + 1) / 2
}

/// The way of a walk (kept in its [`movement::Movement`]).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Way {
    /// The cells to the end over what stands still, and how far along them
    /// the unit is.
    pub route: Vec<[u16; 2]>,
    pub along: u32,
    /// Where the unit stops, when it is not the place it was sent to: its
    /// place in the group, or the nearest free or reachable cell.
    pub place: Option<[u16; 2]>,
    /// What the unit adds to the cells of a group's way.
    pub offset: [i32; 2],
    /// `place` is only the nearest cell that can be reached.
    pub short: bool,
    /// The rect the way leads to; the way was looked for.
    pub aim: [i32; 4],
    pub ready: bool,
    /// Cells left at the best, and when it last got better.
    pub best: u32,
    pub best_ms: u64,
    pub tries: u8,
    /// Polls since the last step.
    pub polls: u32,
    /// Rules of version 18, kept through the whole walk: the fewest cells
    /// left it ever had (0 before the first count), the place it first made
    /// for and how many others it tried since.
    pub least: u32,
    pub wish: Option<[u16; 2]>,
    pub settles: u8,
    /// Times it waited its turn among others on the move.
    pub queued: u8,
    /// Rules of version 19: the cells from its place in the group that are
    /// near enough ([`slack`]); 0 for who goes alone.
    pub slack: u8,
    /// The nearest it has come to that place, once near it.
    pub closest: Option<u8>,
    /// Rules of version 20: the group was called together round a point among
    /// its units, and stops as it comes to those already there.
    pub gathers: bool,
    /// Rules of version 22: how many times it took a cell of its own where
    /// its group gathers ([`nest_in`]).
    pub nests: u8,
}

/// The cells open to a kind of unit, numbered by the land they belong to;
/// 0 for the closed ones.
#[derive(Clone, Debug, Default)]
pub(super) struct Land {
    layer: usize,
    size: [i32; 2],
    label: Arc<Vec<u32>>,
}

/// The unit goes by these rules: not the ninja, which climbs.
pub(super) fn travels(sim: &Simulation, m: &MissionWorld, i: usize) -> bool {
    sim.gameplay.modern() && m.objects[i].class != class::NINJA
}

/// The unit walks to a point only to be there, and beside it is as good: not
/// one that has something to do on that very cell.
fn strolls(sim: &Simulation, i: usize, mv: &movement::Movement) -> bool {
    mv.target.is_none()
        && mv.range == 0
        && point([mv.asked[0], mv.asked[1]]) == mv.asked
        && matches!(
            sim.gameplay.actors[i].intent,
            Some(Intent::Move(_) | Intent::Patrol(..) | Intent::Circuit(..) | Intent::Explore(_) | Intent::Flee(..))
        )
}

const AROUND: [[i32; 2]; 8] = [
    [0, -1],
    [1, 0],
    [0, 1],
    [-1, 0],
    [1, -1],
    [1, 1],
    [-1, 1],
    [-1, -1],
];
fn at(p: [u16; 2]) -> [i32; 2] {
    [p[0] as i32, p[1] as i32]
}
fn cell(p: [i32; 2]) -> [u16; 2] {
    [p[0] as u16, p[1] as u16]
}
fn chebyshev(a: [i32; 2], b: [i32; 2]) -> i32 {
    (a[0] - b[0]).abs().max((a[1] - b[1]).abs())
}
fn square(a: [i32; 2], b: [i32; 2]) -> i32 {
    let d = [a[0] - b[0], a[1] - b[1]];
    d[0] * d[0] + d[1] * d[1]
}
fn point(p: [i32; 2]) -> [i32; 4] {
    [p[0], p[1], p[0], p[1]]
}
/// The nearest cell of the rect.
fn nearest(p: [i32; 2], r: [i32; 4]) -> [i32; 2] {
    [
        p[0].clamp(r[0], r[2].max(r[0])),
        p[1].clamp(r[1], r[3].max(r[1])),
    ]
}
/// The cost of the straightest way over open cells, as the original counts
/// a step: 16, or 22 across.
fn octile(a: [i32; 2], b: [i32; 2]) -> u32 {
    let (dx, dy) = ((a[0] - b[0]).unsigned_abs(), (a[1] - b[1]).unsigned_abs());
    16 * dx.max(dy) + 6 * dx.min(dy)
}

/// The lands of a kind of unit on the fixed cells of this step.
fn land(sim: &mut Simulation, layer: usize, size: [i32; 2]) -> Arc<Vec<u32>> {
    let fixed = &mut sim.gameplay.pathing.fixed;
    if let Some(l) = (fixed.lands.iter()).find(|l| l.layer == layer && l.size == size) {
        return l.label.clone();
    }
    let label = Arc::new(lands(fixed.cells(), layer, size));
    fixed.lands.push(Land {
        layer,
        size,
        label: label.clone(),
    });
    label
}
fn lands(cells: &Cells, layer: usize, size: [i32; 2]) -> Vec<u32> {
    const NEW: u32 = u32::MAX;
    let side = cells.side as i32;
    let large = size != [1, 1];
    let mut label: Vec<u32> = (0..side * side)
        .map(|k| {
            let [x, y] = [k % side, k / side];
            let open = (x..x + size[0])
                .all(|cx| (y..y + size[1]).all(|cy| cells.open(layer, large, [cx, cy])));
            if open { NEW } else { 0 }
        })
        .collect();
    let mut next = 0;
    let mut heap = Vec::new();
    for k in 0..label.len() {
        if label[k] != NEW {
            continue;
        }
        next += 1;
        label[k] = next;
        heap.push(k as i32);
        while let Some(k) = heap.pop() {
            let [x, y] = [k % side, k / side];
            for [dx, dy] in AROUND {
                let [nx, ny] = [x + dx, y + dy];
                if nx < 0 || ny < 0 || nx >= side || ny >= side {
                    continue;
                }
                let n = (ny * side + nx) as usize;
                if label[n] == NEW {
                    label[n] = next;
                    heap.push(n as i32);
                }
            }
        }
    }
    label
}

/// Whether some cell of the unit's own land is within `range` of the rect.
pub(super) fn gets_to(
    sim: &mut Simulation,
    m: &MissionWorld,
    lib: &ObjectLibrary,
    i: usize,
    rect: [i32; 4],
    range: u32,
) -> bool {
    let trip = Trip::new(sim, m, lib, i);
    let r = range as i32 + 1;
    (rect[1] - r..=rect[3] + r).any(|y| {
        (rect[0] - r..=rect[2] + r)
            .any(|x| trip.label([x, y]) == trip.home && arrived([x as u16, y as u16], rect, range))
    })
}

/// A bridge, from version 18 on, while units cross it in both directions:
/// each direction keeps to its right, so that nobody meets anybody head on,
/// a machine least of all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Deck {
    /// The axis it is crossed along (0 x, 1 y), its cells along it and,
    /// between the rails, across it.
    axis: usize,
    along: [i32; 2],
    across: [i32; 2],
}
/// The lanes go on this far past each end, for who comes off the bridge not
/// to run into who waits to get on; and how far traffic is looked for.
const RAMP: i32 = 5;
const TRAFFIC: i32 = 14;
/// The cost of a step on the other side, and on the middle of an odd deck.
const WRONG_SIDE: u32 = 96;
const MIDDLE: u32 = 8;
impl Deck {
    fn covers(&self, p: [i32; 2], more: i32, wide: i32) -> bool {
        let (a, c) = (p[self.axis], p[1 - self.axis]);
        (self.along[0] - more..=self.along[1] + more).contains(&a)
            && (self.across[0] - wide..=self.across[1] + wide).contains(&c)
    }
    /// The first and the last cell across for who goes toward `sign`: right
    /// is down going east, and left on the map going down.
    fn half(&self, sign: i32) -> [i32; 2] {
        let [lo, hi] = self.across;
        let half = (hi - lo + 1) / 2;
        if (sign > 0) == (self.axis == 0) {
            [hi - half + 1, hi]
        } else {
            [lo, lo + half - 1]
        }
    }
    /// What a step by `d` into `q` costs more to a unit of `size`.
    fn toll(&self, q: [i32; 2], d: [i32; 2], size: [i32; 2]) -> u32 {
        let sign = d[self.axis];
        let wide = size[1 - self.axis];
        let [lo, hi] = self.half(sign);
        if sign == 0 || hi - lo + 1 < wide || !self.covers(q, RAMP, 0) {
            return 0;
        }
        let odd = (self.across[1] - self.across[0]) % 2 == 0;
        let middle = (self.across[0] + self.across[1]) / 2;
        let c = q[1 - self.axis];
        (c..c + wide)
            .map(|c| match c {
                _ if (lo..=hi).contains(&c) => 0,
                _ if odd && c == middle => MIDDLE,
                _ => WRONG_SIDE,
            })
            .sum()
    }
    /// The cell of its own half nearest to `q`.
    fn beside(&self, mut q: [i32; 2], sign: i32, size: [i32; 2]) -> [i32; 2] {
        let wide = size[1 - self.axis];
        let [lo, hi] = self.half(sign);
        if sign != 0 && hi - lo + 1 >= wide && self.covers(q, RAMP, 0) {
            let c = &mut q[1 - self.axis];
            *c = (*c).clamp(lo, hi - wide + 1);
        }
        q
    }
}
/// The finished bridges of the map.
fn spans<'a>(m: &'a MissionWorld, lib: &'a ObjectLibrary) -> impl Iterator<Item = Deck> + 'a {
    m.objects
        .iter()
        .filter(|o| {
            o.class == class::BRIDGE && alive(o) && o.flags & (FLAG_CONSTRUCTION | FLAG_INACTIVE) == 0
        })
        .map(|o| {
            let [w, h] = lib.cell_footprint(o).map(|n| n as i32);
            let [x, y] = [o.x as i32, o.y as i32];
            if o.data.get(56).copied().unwrap_or(0) != 0 {
                Deck { axis: 1, along: [y, y + h - 1], across: [x + 1, x + w - 2] }
            } else {
                Deck { axis: 0, along: [x, x + w - 1], across: [y + 1, y + h - 2] }
            }
        })
}
/// The finished bridges with the ground about them where who has to cross
/// waits its turn.
pub(super) fn mouths(m: &MissionWorld, lib: &ObjectLibrary) -> Vec<[i32; 4]> {
    spans(m, lib)
        .map(|b| {
            let mut r = [0; 4];
            (r[b.axis], r[b.axis + 2]) = (b.along[0] - TRAFFIC, b.along[1] + TRAFFIC);
            let c = 1 - b.axis;
            (r[c], r[c + 2]) = (b.across[0] - TRAFFIC, b.across[1] + TRAFFIC);
            r
        })
        .collect()
}
/// Whether who stands at `here` is on a bridge or at its ends, where it would
/// shut the way of those behind if it stopped.
fn on_the_way(m: &MissionWorld, lib: &ObjectLibrary, here: [i32; 2]) -> bool {
    spans(m, lib).any(|b| b.covers(here, RAMP, 2))
}
/// How far from its ends a bridge is kept clear of those sent to `point`:
/// less when the point is near it, and `None` when it is on it.
fn kept_clear(sim: &Simulation, b: &Deck, point: [i32; 2]) -> Option<i32> {
    let near: &[i32] = if sim.gameplay.restored() { &[RAMP, 1, 0] } else { &[RAMP] };
    near.iter().copied().find(|&r| !b.covers(point, r, 2))
}
/// The bridges, for the rules by which who steps aside keeps off them.
fn kept_off(sim: &Simulation, m: &MissionWorld, lib: &ObjectLibrary) -> Vec<Deck> {
    if sim.gameplay.restored() { spans(m, lib).collect() } else { Vec::new() }
}
/// Whether a step from `p` to `q` goes from the ground onto a bridge.
fn boards(decks: &[Deck], p: [i32; 2], q: [i32; 2]) -> bool {
    decks.iter().any(|b| b.covers(q, 0, 0) && !b.covers(p, 0, 0))
}
/// The bridge still to be crossed on the unit's way.
fn to_cross(sim: &Simulation, m: &MissionWorld, lib: &ObjectLibrary, i: usize) -> Option<Deck> {
    let way = &sim.gameplay.actors[i].movement.as_ref()?.way;
    let end = at(*way.route.last()?);
    if !sim.gameplay.restored() {
        return None;
    }
    let ahead = &way.route[(way.along as usize).min(way.route.len())..];
    spans(m, lib).find(|b| !b.covers(end, 0, 0) && ahead.iter().any(|&p| b.covers(at(p), 0, 0)))
}
/// What is near as the crow flies is on the other bank: there is nothing to
/// settle for yet, or it would stay on this one.
fn has_to_cross(sim: &Simulation, m: &MissionWorld, lib: &ObjectLibrary, i: usize) -> bool {
    to_cross(sim, m, lib, i).is_some()
}
/// How long after its last step who is on a bridge still counts as crossing:
/// a machine takes two seconds for one, and then waits for room.
const AT_WORK_MS: u64 = 4000;
/// Somebody is getting on over the bridge the unit has to cross: its turn
/// comes, however many are before it.
pub(super) fn bridge_at_work(
    sim: &Simulation,
    m: &MissionWorld,
    lib: &ObjectLibrary,
    i: usize,
) -> bool {
    let now = sim.ticks * TICK_MS;
    to_cross(sim, m, lib, i).is_some_and(|b| {
        (m.objects.iter().zip(&sim.gameplay.actors)).enumerate().any(|(k, (o, a))| {
            k != i
                && b.covers([o.x as i32, o.y as i32], 0, 0)
                && a.walk.as_ref().is_some_and(|w| w.due_ms + AT_WORK_MS > now)
                && mobile(o)
                && alive(o)
        })
    })
}
/// The bridges with traffic both ways, looked at once a step.
pub(super) fn decks(sim: &Simulation, m: &MissionWorld, lib: &ObjectLibrary) -> Vec<Deck> {
    let mut out: Vec<(Deck, [bool; 2])> = spans(m, lib).map(|deck| (deck, [false; 2])).collect();
    if out.is_empty() {
        return Vec::new();
    }
    for (a, o) in sim.gameplay.actors.iter().zip(&m.objects) {
        let Some(mv) = a.movement.as_ref().filter(|mv| mv.way.ready && !mv.failed) else {
            continue;
        };
        let here = [o.x as i32, o.y as i32];
        for (deck, busy) in &mut out {
            if !deck.covers(here, TRAFFIC, TRAFFIC) {
                continue;
            }
            // Its next cells on the deck, and which way they go.
            let on = |&&p: &&[u16; 2]| deck.covers(at(p), 0, 0);
            let mut ahead = mv.way.route.iter().skip(mv.way.along as usize).take(2 * AHEAD);
            let Some(first) = ahead.find(on) else {
                continue;
            };
            let last = ahead.filter(on).last().unwrap_or(first);
            let sign = last[deck.axis] as i32 - first[deck.axis] as i32;
            if sign != 0 {
                busy[usize::from(sign > 0)] = true;
            }
        }
    }
    (out.into_iter())
        .filter(|(_, busy)| *busy == [true; 2])
        .map(|(deck, _)| deck)
        .collect()
}

/// What a search needs to know of the unit and the map.
struct Trip {
    side: i32,
    label: Arc<Vec<u32>>,
    layer: usize,
    size: [i32; 2],
    here: [i32; 2],
    /// The land it stands on.
    home: u32,
}
impl Trip {
    fn new(sim: &mut Simulation, m: &MissionWorld, lib: &ObjectLibrary, i: usize) -> Self {
        let o = &m.objects[i];
        let layer = lib.layer(o);
        let size = footprint(lib, o).map(|n| n as i32);
        let label = land(sim, layer, size);
        let mut trip = Self {
            side: sim.gameplay.pathing.cells.side as i32,
            label,
            layer,
            size,
            here: [o.x as i32, o.y as i32],
            home: 0,
        };
        trip.home = trip.land_near(trip.here);
        trip
    }
    fn inside(&self, p: [i32; 2]) -> bool {
        p[0] >= 0 && p[1] >= 0 && p[0] < self.side && p[1] < self.side
    }
    fn index(&self, p: [i32; 2]) -> usize {
        (p[1] * self.side + p[0]) as usize
    }
    fn label(&self, p: [i32; 2]) -> u32 {
        if self.inside(p) {
            self.label[self.index(p)]
        } else {
            0
        }
    }
    /// The land at a cell, or beside it for who stands on a closed one: at
    /// the door of its building, under a tree.
    fn land_near(&self, p: [i32; 2]) -> u32 {
        (0..=3)
            .find_map(|r| {
                ring(p, r)
                    .into_iter()
                    .map(|q| self.label(q))
                    .find(|&l| l != 0)
            })
            .unwrap_or(0)
    }
    /// The nearest cell of the unit's land to the rect.
    fn nearest(&self, rect: [i32; 4]) -> Option<[i32; 2]> {
        let middle = [(rect[0] + rect[2]) / 2, (rect[1] + rect[3]) / 2];
        let half = (rect[2] - rect[0]).max(rect[3] - rect[1]) / 2 + 1;
        let mut best: Option<(i32, i32, [i32; 2])> = None;
        for r in 0..self.side {
            if best.is_some_and(|(d, ..)| (r - half).max(0).pow(2) > d) {
                break;
            }
            for q in ring(middle, r) {
                if self.label(q) == self.home {
                    let key = (square(q, nearest(q, rect)), square(q, self.here), q);
                    if best.is_none_or(|b| key < b) {
                        best = Some(key);
                    }
                }
            }
        }
        best.map(|(.., q)| q)
    }
    /// Whether the straight line of cells between two is open.
    fn straight(&self, a: [i32; 2], b: [i32; 2]) -> bool {
        let n = chebyshev(a, b).max(1);
        (0..=n).all(|k| {
            let v = |c: usize| a[c] + ((b[c] - a[c]) * k * 2 + n).div_euclid(2 * n);
            self.label([v(0), v(1)]) == self.home
        })
    }
}
/// The cells `r` away from `p`, in a fixed order.
fn ring(p: [i32; 2], r: i32) -> Vec<[i32; 2]> {
    if r == 0 {
        return vec![p];
    }
    let [x, y] = p;
    let mut out = Vec::with_capacity(8 * r as usize);
    out.extend((x - r..=x + r).map(|cx| [cx, y - r]));
    out.extend((y - r + 1..=y + r).map(|cy| [x + r, cy]));
    out.extend((x - r..x + r).rev().map(|cx| [cx, y + r]));
    out.extend((y - r + 1..y + r).rev().map(|cy| [x - r, cy]));
    out
}

/// What the searches write on, kept between them: a cell counts only when
/// its stamp is the search's own.
#[derive(Default)]
struct Board {
    stamp: Vec<u32>,
    cost: Vec<u32>,
    from: Vec<u32>,
    now: u32,
    /// Cells looked at since the step of the game began.
    looked: usize,
}
/// Cells the units held up may look at in one step for another whole way:
/// past them, the rest look in the next steps. A couple of milliseconds, where an
/// army stuck in a pass looked at millions at once and the game stopped.
const LOOKS: usize = 15_000;
/// A step of the game begins: [`LOOKS`] are to spend again.
pub(super) fn new_step() {
    BOARD.with_borrow_mut(|b| b.looked = 0);
}
impl Board {
    fn open(&mut self, n: usize) {
        if self.stamp.len() != n || self.now == u32::MAX {
            *self = Self {
                stamp: vec![0; n],
                cost: vec![0; n],
                from: vec![0; n],
                now: 0,
                looked: self.looked,
            };
        }
        self.now += 1;
    }
    fn cost(&self, k: usize) -> u32 {
        if self.stamp[k] == self.now {
            self.cost[k]
        } else {
            u32::MAX
        }
    }
    fn write(&mut self, k: usize, cost: u32, from: usize) {
        self.stamp[k] = self.now;
        self.cost[k] = cost;
        self.from[k] = from as u32;
    }
}
thread_local! {
    static BOARD: RefCell<Board> = RefCell::default();
}

/// Searches over the unit's land from where it stands: `extra` is what a
/// cell costs above the step, or nothing for one it may not enter; `left`
/// the least cost from a cell to the goal, 0 only there. Without the goal
/// among the `limit` cells looked at, the way to the one with least left, if
/// that is nearer than the start; whether the goal was reached.
fn search(
    trip: &Trip,
    decks: &[Deck],
    limit: usize,
    extra: impl Fn([i32; 2]) -> Option<u32>,
    left: impl Fn([i32; 2]) -> u32,
    goal: impl Fn([i32; 2]) -> bool,
) -> Option<(Vec<[u16; 2]>, bool)> {
    BOARD.with_borrow_mut(|b| {
        let side = trip.side;
        b.open((side * side) as usize);
        let start = trip.index(trip.here);
        // The least total first, then the least left, then who came first.
        // The four in one number, with the cell: a crowd looks at millions of
        // them, and one comparison takes a fraction of five.
        let key = |all: u32, left: u32, order: u32, k: usize| {
            Reverse((all as u128) << 96 | (left as u128) << 64 | (order as u128) << 32 | k as u128)
        };
        let mut heap = BinaryHeap::new();
        let first = left(trip.here);
        b.write(start, 0, start);
        heap.push(key(first, first, 0, start));
        let mut order = 0u32;
        let mut seen = 0;
        let mut best = (first, 0u32, start);
        let mut found = None;
        while let Some(Reverse(n)) = heap.pop() {
            let (all, h, k) = ((n >> 96) as u32, (n >> 64) as u32, n as u32 as usize);
            let g = all - h;
            if g != b.cost(k) {
                continue;
            }
            let p = [k as i32 % side, k as i32 / side];
            if goal(p) {
                found = Some(k);
                break;
            }
            if h < best.0 {
                best = (h, g, k);
            }
            seen += 1;
            if seen > limit {
                break;
            }
            let from = b.from[k] as i32;
            let came = [p[0] - from % side, p[1] - from / side];
            for d in AROUND {
                let q = [p[0] + d[0], p[1] + d[1]];
                if trip.label(q) == 0 {
                    continue;
                }
                // A turn costs a little: of two ways as long the straighter.
                let turn = u32::from(k != start && came != d);
                let least = g + if d[0] != 0 && d[1] != 0 { 22 } else { 16 } + turn;
                let n = trip.index(q);
                // Most cells have a better way already: no need to look who
                // stands there.
                if least >= b.cost(n) {
                    continue;
                }
                let Some(more) = extra(q) else {
                    continue;
                };
                let more = more + decks.iter().map(|b| b.toll(q, d, trip.size)).max().unwrap_or(0);
                let cost = least + more;
                if cost < b.cost(n) {
                    b.write(n, cost, k);
                    let h = left(q);
                    order += 1;
                    heap.push(key(cost + h, h, order, n));
                }
            }
        }
        b.looked += seen;
        let end = found.unwrap_or(best.2);
        if end == start {
            return found.map(|_| (Vec::new(), true));
        }
        let mut path = Vec::new();
        let mut k = end;
        while k != start {
            path.push([(k as i32 % side) as u16, (k as i32 / side) as u16]);
            k = b.from[k] as usize;
        }
        path.reverse();
        Some((path, found.is_some()))
    })
}

/// Who holds the cells a unit of `trip` would stand on at `p`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Held {
    Free,
    Moving,
    Standing,
}
fn held(cells: &Cells, trip: &Trip, p: [i32; 2]) -> Held {
    let [w, h] = trip.size;
    let mut out = Held::Free;
    for x in p[0]..p[0] + w {
        for y in p[1]..p[1] + h {
            let own = (trip.here[0]..trip.here[0] + w).contains(&x)
                && (trip.here[1]..trip.here[1] + h).contains(&y);
            if own || !cells.inside([x, y]) {
                continue;
            }
            let c = cells.at([x, y]);
            if c & OCCUPIED[trip.layer] == 0 {
                continue;
            }
            if c & TRANSIT[trip.layer] == 0 {
                return Held::Standing;
            }
            out = Held::Moving;
        }
    }
    out
}

/// Where a walk ends: the unit's own place, or the cells from which it
/// reaches what it was sent to.
#[derive(Clone, Copy)]
struct Goal {
    rect: [i32; 4],
    range: u32,
    place: Option<[i32; 2]>,
}
impl Goal {
    fn of(mv: &movement::Movement) -> Self {
        Self {
            rect: mv.rect,
            range: mv.range,
            place: mv.way.place.map(at),
        }
    }
    fn met(&self, p: [i32; 2]) -> bool {
        match self.place {
            Some(q) => p == q,
            None => arrived(cell(p), self.rect, self.range),
        }
    }
    fn left(&self, p: [i32; 2]) -> u32 {
        match self.place {
            Some(q) => octile(p, q),
            None => {
                let d = octile(p, nearest(p, self.rect));
                // A cell of the range costs 22 at the most.
                d.saturating_sub(22 * self.range)
            }
        }
    }
}

/// Whether those who stand round the goal shut it from all sides: a few
/// cells looked at from there, where the search from the other end would look
/// at the whole map to find nothing. `false` too when it cannot tell so soon.
fn shut(cells: &Cells, trip: &Trip, goal: &Goal) -> bool {
    const FEW: usize = 500;
    let mut found: Vec<[i32; 2]> = Vec::new();
    match goal.place {
        Some(p) => found.push(p),
        None => {
            let ([l, t, r, b], more) = (goal.rect, goal.range as i32 + 1);
            let (w, h) = (r - l + 1 + 2 * more, b - t + 1 + 2 * more);
            if w as i64 * h as i64 > FEW as i64 {
                return false;
            }
            found.extend(
                (t - more..=b + more).flat_map(|y| (l - more..=r + more).map(move |x| [x, y])),
            );
        }
    }
    let near = |p: [i32; 2]| chebyshev(p, trip.here) <= 1;
    found.retain(|&p| trip.inside(p) && goal.met(p));
    let mut seen: HashSet<[i32; 2]> = found.iter().copied().collect();
    let mut next = 0;
    while let Some(&p) = found.get(next) {
        next += 1;
        if near(p) || found.len() > FEW {
            return false;
        }
        for d in AROUND {
            let q = [p[0] + d[0], p[1] + d[1]];
            if trip.label(q) != 0
                && !seen.contains(&q)
                && held(cells, trip, q) != Held::Standing
            {
                seen.insert(q);
                found.push(q);
            }
        }
    }
    true
}
/// The whole way over what stands still, or round who stands there too.
fn route(sim: &Simulation, trip: &Trip, goal: &Goal, standing: bool) -> Option<Vec<[u16; 2]>> {
    let cells = &sim.gameplay.pathing.cells;
    if standing && shut(cells, trip, goal) {
        return None;
    }
    // More than the cells there are: a turn's cost may open one again.
    let all = 4 * (trip.side * trip.side) as usize;
    search(
        trip,
        &[],
        all,
        |p| {
            (!standing || goal.met(p) || held(cells, trip, p) != Held::Standing).then_some(0)
        },
        |p| goal.left(p),
        |p| goal.met(p),
    )
    .filter(|(_, whole)| *whole)
    .map(|(path, _)| path)
}

/// The walk of a group: its members of the same kind get a place each round
/// the point, as they stand round their middle now, and the ways there from
/// one search back from the goal. Also whether it gathers ([`Way::gathers`]).
fn muster(
    sim: &mut Simulation,
    m: &MissionWorld,
    lib: &ObjectLibrary,
    i: usize,
    trip: &Trip,
    mv: &movement::Movement,
) -> Option<(Vec<[u16; 2]>, Option<[u16; 2]>, bool)> {
    let id = sim.gameplay.actors[i].group?;
    let kind = [trip.layer as u8, trip.size[0] as u8, trip.size[1] as u8];
    let to_point = strolls(sim, i, mv);
    let group = sim.gameplay.groups.get(&id)?;
    let same = |p: &GroupPath| {
        p.kind == kind
            && p.range == mv.range
            && if mv.target.is_some() {
                p.target == mv.target
            } else {
                p.target.is_none() && p.rect == mv.asked
            }
    };
    let slot = group.paths.iter().position(same);
    // One made just now has the unit's way; an old one is made again (a
    // patrol turning back).
    if let Some(k) = slot
        && let Some(n) = group.paths[k].routes.iter().position(|r| r.0 == i)
    {
        let entry = &mut sim.gameplay.groups.get_mut(&id)?.paths[k];
        let (_, route) = entry.routes.swap_remove(n);
        let place = entry.places.iter().find(|p| p.0 == i).map(|p| p.1);
        return Some((route, place, entry.gathers));
    }
    if slot.is_some_and(|k| sim.ticks < group.paths[k].tick + 40) {
        return None;
    }
    let members: Vec<usize> = group
        .members
        .iter()
        .copied()
        .filter(|&k| {
            let Some(o) = m.objects.get(k) else {
                return false;
            };
            on_map(sim, k, o)
                && sim.gameplay.actors[k].group == Some(id)
                && o.class != class::NINJA
                && lib.layer(o) == trip.layer
                && footprint(lib, o).map(|n| n as i32) == trip.size
                && trip.land_near([o.x as i32, o.y as i32]) == trip.home
        })
        .collect();
    if members.len() < 2 {
        return None;
    }
    let spot = |k: usize| [m.objects[k].x as i32, m.objects[k].y as i32];
    let n = members.len() as i32;
    let sum = members.iter().fold([0, 0], |s, &k| {
        let p = spot(k);
        [s[0] + p[0], s[1] + p[1]]
    });
    let middle = [(sum[0] + n / 2) / n, (sum[1] + n / 2) / n];
    let mut places = Vec::new();
    let mut gathers = false;
    // The group draws in as a whole, everybody keeping its side of it, so that
    // the ways do not cross and no ring is left round an empty middle.
    let brisk = sim.gameplay.brisk();
    let wide = breadth(n, (trip.size[0] * trip.size[1]).max(1));
    let spread = (members.iter()).map(|&k| chebyshev(spot(k), middle)).max().unwrap_or(0);
    let seeds: Vec<[i32; 2]> = if to_point {
        let goal = trip.nearest(mv.asked)?;
        let mine: BTreeSet<usize> = members.iter().copied().collect();
        // Cells others stand on are nobody's place.
        let taken: BTreeSet<[i32; 2]> = m
            .objects
            .iter()
            .enumerate()
            .filter(|&(k, o)| {
                mobile(o)
                    && !mine.contains(&k)
                    && on_map(sim, k, o)
                    && lib.layer(o) == trip.layer
                    && sim.gameplay.actors[k].movement.is_none()
            })
            .flat_map(|(_, o)| movement::unit_block(lib, o))
            .collect();
        let area = (trip.size[0] * trip.size[1]).max(1);
        let around = flood(trip, goal, (n * area * 4).clamp(400, 2400) as usize, |_| true);
        let mut used = taken;
        // This version: one ball round the point, the places first and who
        // takes each of them after.
        let ball = sim.gameplay.tuned();
        if ball {
            // Those of another size in the same group have theirs already.
            for p in &sim.gameplay.groups.get(&id)?.paths {
                if p.kind[0] == kind[0] && p.kind != kind && p.target.is_none() && p.rect == mv.asked {
                    let size = [p.kind[1] as usize, p.kind[2] as usize];
                    used.extend(p.places.iter().flat_map(|&(_, q)| block(q, size)));
                }
            }
        }
        let mut nest: Vec<[i32; 2]> = if ball {
            nest(sim, m, lib, trip, goal, &around, &used, members.len())
        } else {
            Vec::new()
        };
        let mut order: Vec<(i32, usize)> = members
            .iter()
            .map(|&k| (square(spot(k), middle), k))
            .collect();
        order.sort_unstable();
        // Called together round a point among them: those already there stay,
        // the nearest first, and the others come to the side they are on.
        let away = |k: usize| square(spot(k), goal);
        gathers = sim.gameplay.prompt()
            && matches!(sim.gameplay.actors[i].intent, Some(Intent::Move(_)))
            && spread > wide + 1
            && chebyshev(middle, goal) <= spread;
        if gathers {
            for (key, k) in &mut order {
                *key = away(*k);
            }
            order.sort_unstable();
            order.retain(|&(_, k)| {
                let p = spot(k);
                let cells = || block(cell(p), trip.size.map(|n| n as usize));
                let stays = if ball {
                    let own = nest.iter().position(|&q| q == p);
                    own.map(|n| nest.remove(n)).is_some()
                } else {
                    chebyshev(p, goal) <= block_radius(n, area) + 1
                        && cells().all(|c| !used.contains(&c))
                };
                if stays {
                    used.extend(cells());
                    places.push((k, cell(p)));
                }
                !stays
            });
        }
        for (_, k) in order {
            let p = spot(k);
            let placed = places.len() as i32;
            let far = chebyshev(p, middle).max(1);
            let shift = |c: usize| {
                let d = p[c] - middle[c];
                if ball {
                    // The same side of it, pressed together.
                    d * block_radius(n, area) / spread.max(block_radius(n, area)).max(1)
                } else if brisk {
                    if spread > wide { d * wide / spread } else { d }
                } else if far > SPREAD { d * SPREAD / far } else { d }
            };
            let want = if gathers {
                let edge = chebyshev(p, goal).max(1);
                let at = block_radius(placed, area).min(edge);
                [0, 1].map(|c| goal[c] + (p[c] - goal[c]) * at / edge)
            } else {
                [goal[0] + shift(0), goal[1] + shift(1)]
            };
            let size = trip.size.map(|n| n as usize);
            if ball {
                let near = (0..nest.len()).min_by_key(|&n| (square(nest[n], want), n));
                if let Some(n) = near {
                    places.push((k, cell(nest.remove(n))));
                }
                continue;
            }
            let place = around
                .iter()
                .enumerate()
                .filter(|(_, q)| block(cell(**q), size).all(|c| !used.contains(&c)))
                .min_by_key(|&(order, &q)| (square(q, want), order))
                .map(|(_, &q)| q);
            if let Some(q) = place {
                used.extend(block(cell(q), size));
                places.push((k, cell(q)));
            }
        }
        vec![goal]
    } else {
        let goal = Goal::of(mv);
        let reach = mv.range as i32 + 1;
        let r = mv.rect;
        let seeds: Vec<[i32; 2]> = (r[1] - reach..=r[3] + reach)
            .flat_map(|y| (r[0] - reach..=r[2] + reach).map(move |x| [x, y]))
            .filter(|&p| trip.label(p) == trip.home && goal.met(p))
            .collect();
        if seeds.is_empty() {
            return None;
        }
        seeds
    };
    let starts: Vec<[i32; 2]> = members.iter().map(|&k| spot(k)).collect();
    let ways = back_from(trip, &seeds, &starts);
    let mut routes: Vec<(usize, Vec<[u16; 2]>)> = members.iter().copied().zip(ways).collect();
    let mine = routes.iter().position(|r| r.0 == i)?;
    let (_, route) = routes.swap_remove(mine);
    let place = places.iter().find(|p| p.0 == i).map(|p| p.1);
    let entry = GroupPath {
        start: middle,
        rect: mv.asked,
        target: mv.target,
        range: mv.range,
        kind,
        tick: sim.ticks,
        places,
        routes,
        gathers,
        ..GroupPath::default()
    };
    let paths = &mut sim.gameplay.groups.get_mut(&id)?.paths;
    if let Some(k) = slot {
        paths.remove(k);
    }
    paths.insert(0, entry);
    paths.truncate(8);
    Some((route, place, gathers))
}
/// The places of a group of `count` alike that stops round `goal`: as many
/// blocks of cells side by side, the nearest to the point that nobody else
/// has. A bridge and its ends stay clear, unless it is there they were sent.
fn nest(
    sim: &Simulation,
    m: &MissionWorld,
    lib: &ObjectLibrary,
    trip: &Trip,
    goal: [i32; 2],
    around: &[[i32; 2]],
    used: &BTreeSet<[i32; 2]>,
    count: usize,
) -> Vec<[i32; 2]> {
    let decks: Vec<(Deck, i32)> =
        spans(m, lib).filter_map(|b| kept_clear(sim, &b, goal).map(|r| (b, r))).collect();
    let size = trip.size.map(|n| n as usize);
    let area = (trip.size[0] * trip.size[1]).max(1) as usize;
    // `around` goes by the length of the way, so that what is near only
    // across a wall comes last.
    let (near, far) = around.split_at(around.len().min((used.len() / 2 + count * area) * 2));
    let mut out = Vec::with_capacity(count);
    let mut used = used.clone();
    for part in [near, far] {
        let mut part: Vec<(i32, usize, [i32; 2])> = (part.iter().enumerate())
            .map(|(n, &q)| (square(q, goal), n, q))
            .collect();
        part.sort_unstable();
        for (_, _, q) in part {
            if out.len() >= count {
                return out;
            }
            if block(cell(q), size).all(|c| !used.contains(&c))
                && !decks.iter().any(|(b, r)| b.covers(q, *r, 2))
            {
                used.extend(block(cell(q), size));
                out.push(q);
            }
        }
    }
    out
}
/// Who comes to the ball its group makes round the point takes there, for
/// good, the cell nearest the point it can get to that nobody stands on nor
/// has taken for itself: the ball grows from the middle, and nobody has to
/// push through those who came before. `None` when there is nothing better
/// than where it stands, or it has looked often enough.
fn nest_in(
    sim: &mut Simulation,
    m: &MissionWorld,
    lib: &ObjectLibrary,
    i: usize,
    trip: &Trip,
) -> Option<[i32; 2]> {
    let a = &sim.gameplay.actors[i];
    let mv = a.movement.as_ref()?;
    if mv.way.nests >= NESTS {
        return None;
    }
    let mut point = [mv.asked[0], mv.asked[1]];
    if trip.label(point) != trip.home {
        point = trip.nearest(mv.asked)?;
    }
    // What the others of the group have taken.
    let mut taken = BTreeSet::new();
    let group = a.group.and_then(|id| sim.gameplay.groups.get(&id));
    for &k in group.iter().flat_map(|g| &g.members) {
        let Some(o) = m.objects.get(k).filter(|_| k != i) else {
            continue;
        };
        let way = sim.gameplay.actors[k].movement.as_ref().map(|mv| &mv.way);
        if let Some(p) = way.filter(|w| w.nests > 0).and_then(|w| w.place)
            && lib.layer(o) == trip.layer
        {
            taken.extend(block(p, footprint(lib, o).map(|n| n as usize)));
        }
    }
    let size = trip.size.map(|n| n as usize);
    let decks: Vec<(Deck, i32)> =
        spans(m, lib).filter_map(|b| kept_clear(sim, &b, point).map(|r| (b, r))).collect();
    let cells = &sim.gameplay.pathing.cells;
    // On a bridge, what stands at its end for a moment is no reason to turn
    // round and stop on the bank it comes from.
    let crossing =
        sim.gameplay.restored() && decks.iter().any(|(b, r)| b.covers(trip.here, *r, 2));
    let onward = |q| !crossing || square(q, point) < square(trip.here, point);
    let root = |d: i32| (d * 100).isqrt();
    let weight = if mv.way.nests == 0 { 4 } else { 2 };
    let best = flood(trip, trip.here, 1200, |q| held(cells, trip, q) != Held::Standing)
        .into_iter()
        .filter(|&q| {
            held(cells, trip, q) == Held::Free
                && onward(q)
                && block(cell(q), size).all(|c| !taken.contains(&c))
                && !decks.iter().any(|(b, r)| b.covers(q, *r, 2))
        })
        // The near side of it for as much as a cell; and who has to look
        // again does not go all the way round.
        .map(|q| (root(square(q, point)) * weight + root(square(q, trip.here)), q))
        .min()
        .map(|(_, q)| q)
        .filter(|&q| q != trip.here)?;
    let (now, a) = (sim.ticks * TICK_MS, &sim.gameplay.actors[i]);
    let same = a.movement.as_ref()?.way.place == Some(cell(best));
    if !same {
        take_place(sim, i, best);
    }
    let mv = sim.gameplay.actors[i].movement.as_mut()?;
    mv.way.nests += 1;
    mv.way.closest = None;
    if !same {
        mv.way.best_ms = now;
    }
    Some(best)
}
/// Whether it has come to where its group gathers and has no cell of its own
/// there yet ([`nest_in`]).
fn comes_in(sim: &Simulation, i: usize, trip: &Trip) -> bool {
    let a = &sim.gameplay.actors[i];
    let Some(group) = a.group.and_then(|id| sim.gameplay.groups.get(&id)) else {
        return false;
    };
    let wide = block_radius(group.members.len() as i32, (trip.size[0] * trip.size[1]).max(1));
    (a.movement.as_ref()).is_some_and(|mv| {
        let end = mv.way.place.map_or([mv.asked[0], mv.asked[1]], at);
        let point = [mv.asked[0], mv.asked[1]];
        mv.way.nests == 0
            && mv.way.slack > 0
            && (chebyshev(point, trip.here) <= wide + 3 || chebyshev(end, trip.here) <= 2)
    })
}
/// The cells of the unit's land joined to `from`, the nearest first.
fn flood(
    trip: &Trip,
    from: [i32; 2],
    count: usize,
    open: impl Fn([i32; 2]) -> bool,
) -> Vec<[i32; 2]> {
    let mut seen = BTreeSet::from([from]);
    let mut out = vec![from];
    let mut k = 0;
    while k < out.len() && out.len() < count {
        let p = out[k];
        k += 1;
        for d in AROUND {
            let q = [p[0] + d[0], p[1] + d[1]];
            if trip.label(q) == trip.home && open(q) && seen.insert(q) {
                out.push(q);
            }
        }
    }
    out
}
/// The ways from each start to the nearest of the goals, by one search from
/// the goals back.
fn back_from(trip: &Trip, goals: &[[i32; 2]], starts: &[[i32; 2]]) -> Vec<Vec<[u16; 2]>> {
    let side = trip.side;
    BOARD.with_borrow_mut(|b| {
        b.open((side * side) as usize);
        let mut heap = BinaryHeap::new();
        for &p in goals {
            let k = trip.index(p);
            b.write(k, 0, k);
            heap.push(Reverse((0u32, k as u32)));
        }
        let mut waiting: BTreeSet<usize> = starts.iter().map(|&p| trip.index(p)).collect();
        while let Some(Reverse((g, k))) = heap.pop() {
            let k = k as usize;
            if g != b.cost(k) {
                continue;
            }
            waiting.remove(&k);
            if waiting.is_empty() {
                break;
            }
            // Out of a closed cell (a door) the way starts, never crosses.
            if trip.label[k] == 0 && g != 0 {
                continue;
            }
            let p = [k as i32 % side, k as i32 / side];
            for d in AROUND {
                let q = [p[0] + d[0], p[1] + d[1]];
                if !trip.inside(q) {
                    continue;
                }
                let n = trip.index(q);
                if trip.label[n] == 0 && !waiting.contains(&n) {
                    continue;
                }
                let cost = g + if d[0] != 0 && d[1] != 0 { 22 } else { 16 };
                if cost < b.cost(n) {
                    b.write(n, cost, k);
                    heap.push(Reverse((cost, n as u32)));
                }
            }
        }
        starts
            .iter()
            .map(|&p| {
                let mut out = Vec::new();
                let mut k = trip.index(p);
                while b.cost(k) != u32::MAX && b.from[k] as usize != k {
                    k = b.from[k] as usize;
                    out.push([(k as i32 % side) as u16, (k as i32 / side) as u16]);
                }
                out
            })
            .collect()
    })
}

/// A cell `p` near the unit, where a walk to a point ends, is taken: the
/// nearest free cell to it the unit can get to without crossing who stands
/// there, if nearer than it already is.
fn settle_near(
    sim: &Simulation,
    m: &MissionWorld,
    lib: &ObjectLibrary,
    trip: &Trip,
    p: [i32; 2],
) -> Option<[i32; 2]> {
    let cells = &sim.gameplay.pathing.cells;
    // Never on a bridge, unless it is there it goes.
    let mut decks = kept_off(sim, m, lib);
    decks.retain(|b| !b.covers(p, 0, 0));
    flood(trip, trip.here, 900, |q| held(cells, trip, q) != Held::Standing)
        .into_iter()
        .filter(|&q| q != trip.here && held(cells, trip, q) == Held::Free)
        .filter(|&q| !decks.iter().any(|b| b.covers(q, 0, 0)))
        .map(|q| (square(q, p), square(q, trip.here), q))
        .min()
        .filter(|&(d, ..)| d < square(trip.here, p))
        .map(|(.., q)| q)
}
/// The walk to the taken point ends beside it: at a cell given by
/// [`settle_near`], or here (`false`).
fn settle(
    sim: &mut Simulation,
    m: &MissionWorld,
    lib: &ObjectLibrary,
    i: usize,
    trip: &Trip,
    p: [i32; 2],
) -> bool {
    let settled = sim.gameplay.settled();
    // Always round the place it first made for: each one tried is nearer to
    // it than where the unit stands, and after a few it stays.
    let mut p = p;
    if settled && let Some(mv) = sim.gameplay.actors[i].movement.as_mut() {
        p = at(*mv.way.wish.get_or_insert(cell(p)));
        if mv.way.settles >= SETTLES {
            return false;
        }
        mv.way.settles += 1;
    }
    let Some(q) = settle_near(sim, m, lib, trip, p) else {
        return false;
    };
    // Of a group only for a place worth the walk: a cell more or less is not.
    let way = sim.gameplay.actors[i].movement.as_ref().map(|mv| &mv.way);
    let grouped = way.is_some_and(|w| w.slack > 0);
    // Nor round the block it already stands beside.
    if grouped && way.is_some_and(|w| w.gathers) && among(sim, i, trip) {
        return false;
    }
    if grouped && chebyshev(q, p) + 1 >= chebyshev(trip.here, p) {
        return false;
    }
    take_place(sim, i, q);
    true
}
/// The walk ends at `q`, a cell nearby.
fn take_place(sim: &mut Simulation, i: usize, q: [i32; 2]) {
    let a = &mut sim.gameplay.actors[i];
    a.path.clear();
    a.goal = Some(cell(q));
    if let Some(mv) = a.movement.as_mut() {
        mv.way.place = Some(cell(q));
        mv.way.offset = [0, 0];
        mv.rect = point(q);
        mv.way.aim = mv.rect;
        mv.way.route.clear();
        mv.way.along = 0;
        mv.way.best = u32::MAX;
    }
}

/// Finds the way of a walk that has none. `false` when there is nowhere to
/// go.
fn set_out(
    sim: &mut Simulation,
    m: &MissionWorld,
    lib: &ObjectLibrary,
    i: usize,
    trip: &Trip,
    standing: bool,
) -> bool {
    let Some(mut mv) = sim.gameplay.actors[i].movement.clone() else {
        return false;
    };
    let t = sim.ticks * TICK_MS;
    let first = !mv.way.ready;
    let kept = std::mem::take(&mut mv.way);
    mv.way = Way {
        tries: kept.tries,
        polls: kept.polls,
        place: kept.place,
        offset: kept.offset,
        short: kept.short,
        least: kept.least,
        wish: kept.wish,
        settles: kept.settles,
        queued: kept.queued,
        slack: kept.slack,
        closest: kept.closest,
        gathers: kept.gathers,
        nests: kept.nests,
        aim: mv.rect,
        ready: true,
        best: u32::MAX,
        best_ms: t,
        ..Way::default()
    };
    if trip.home == 0 {
        return false;
    }
    let to_point = strolls(sim, i, &mv);
    let mut found = None;
    if first && let Some((route, place, gathers)) = muster(sim, m, lib, i, trip, &mv) {
        if let Some(p) = place {
            let end = route.last().map_or(trip.here, |&p| at(p));
            mv.way.place = Some(p);
            mv.way.offset = [p[0] as i32 - end[0], p[1] as i32 - end[1]];
            if sim.gameplay.brisk() {
                let group = sim.gameplay.actors[i].group;
                let group = group.and_then(|id| sim.gameplay.groups.get(&id));
                mv.way.slack = slack(group.map_or(0, |g| g.members.len()));
                mv.way.gathers = gathers;
            }
            mv.rect = point(at(p));
            mv.way.aim = mv.rect;
        }
        found = Some(route);
    }
    if found.is_none() {
        let mut goal = Goal::of(&mv);
        // Somewhere it can get to at all?
        let reach = mv.range as i32;
        let r = mv.rect;
        let open = match goal.place {
            Some(p) => trip.label(p) == trip.home,
            None => (r[1] - reach..=r[3] + reach).any(|y| {
                (r[0] - reach..=r[2] + reach)
                    .any(|x| trip.label([x, y]) == trip.home && goal.met([x, y]))
            }),
        };
        if !open {
            let Some(p) = trip.nearest(mv.asked) else {
                return false;
            };
            mv.way.place = Some(cell(p));
            mv.way.short = true;
            mv.way.offset = [0, 0];
            goal = Goal::of(&mv);
        } else if to_point && goal.place.is_none() {
            // Somebody stands there already: beside them.
            let p = [mv.rect[0], mv.rect[1]];
            if chebyshev(p, trip.here) <= AHEAD as i32
                && held(&sim.gameplay.pathing.cells, trip, p) == Held::Standing
            {
                if let Some(q) = settle_near(sim, m, lib, trip, p) {
                    mv.way.place = Some(cell(q));
                    mv.rect = point(q);
                    mv.way.aim = mv.rect;
                    goal = Goal::of(&mv);
                }
            }
        }
        found = route(sim, trip, &goal, standing);
        if found.is_none() && standing {
            found = route(sim, trip, &goal, false);
        }
        // A computer's units may break through the walls (0x4df5f0).
        let o = &m.objects[i];
        if trip.layer == 1 && o.flags & FLAG_DYING == 0 && super::ai_managed(sim, m, i) {
            let q = Query {
                start: trip.here,
                rect: mv.rect,
                // Its test (0x4aa000) is a little stricter than where a walk
                // stops ([`arrived`]).
                range: mv.range as i32 + i32::from(mv.range > 0),
                repath: false,
                cost: Cost::Land,
                size: trip.size,
            };
            let there = goal.place.is_some_and(|p| p == trip.here) && mv.way.short;
            found = super::ai::breach::path(sim, m, lib, i, &q, found.filter(|_| !there));
        }
    }
    let Some(route) = found else {
        return false;
    };
    mv.way.route = route;
    let a = &mut sim.gameplay.actors[i];
    a.path.clear();
    if let Some(p) = mv.way.place.filter(|_| to_point) {
        a.goal = Some(p);
    }
    a.movement = Some(mv);
    true
}

/// Plans the next stretch from where the unit stands. `moving` also keeps
/// away from who is on the move next to it.
fn leg(sim: &mut Simulation, i: usize, trip: &Trip, moving: bool) -> Option<VecDeque<[u16; 2]>> {
    let mv = sim.gameplay.actors[i].movement.as_ref()?;
    let goal = Goal::of(mv);
    let cells = &sim.gameplay.pathing.cells;
    let decks = &sim.gameplay.pathing.decks[..];
    let here = trip.here;
    let way = &mv.way;
    let along = way.along as usize;
    let extra = |p: [i32; 2]| {
        let near = chebyshev(p, here);
        match held(cells, trip, p) {
            Held::Free => Some(0),
            Held::Moving if moving && near <= 1 => None,
            Held::Moving if near <= 3 => Some(20),
            Held::Moving => Some(4),
            Held::Standing if near <= AHEAD as i32 => None,
            Held::Standing => Some(48),
        }
    };
    let last = way.route.len().saturating_sub(1);
    let mut nearer = None;
    // Straight for the end when it is close.
    if way.route.len() <= along + AHEAD || goal.left(here) <= 16 * 8 {
        let end = |p: [i32; 2]| goal.met(p) && held(cells, trip, p) == Held::Free;
        match search(trip, decks, LEG_NODES, extra, |p| goal.left(p), end) {
            Some((path, true)) => return Some(path.into()),
            Some((path, false)) => nearer = Some(path),
            None => {}
        }
    }
    if way.route.is_empty() {
        return nearer.map(VecDeque::from);
    }
    // On its way and nobody in it: the way itself.
    let own = |clear: bool| {
        let mut out = VecDeque::new();
        let from = at(way.route[along.min(last)]);
        if chebyshev(from, here) > 1 {
            return None;
        }
        for &p in &way.route[along.min(last)..(along + AHEAD).min(last + 1)] {
            match held(cells, trip, at(p)) {
                _ if at(p) == here => {}
                Held::Free => out.push_back(p),
                Held::Moving if !clear && !(moving && out.is_empty()) => out.push_back(p),
                _ if clear => return None,
                _ => break,
            }
        }
        (!out.is_empty()).then_some(out)
    };
    // Over a bridge with traffic the way of its own half.
    let clear = |path: &VecDeque<[u16; 2]>| {
        let mut from = here;
        path.iter().all(|&p| {
            let p = at(p);
            let d = [p[0] - from[0], p[1] - from[1]];
            from = p;
            decks.iter().all(|b| b.toll(p, d, trip.size) < WRONG_SIDE)
        })
    };
    if way.offset == [0, 0]
        && let Some(path) = own(true)
        && clear(&path)
    {
        return Some(path);
    }
    // Toward a cell of the way ahead, each unit of a group beside it as it
    // stood in the group, where the ground lets it.
    for ahead in [AHEAD, AHEAD / 2] {
        let w = at(way.route[(along + ahead).min(last)]);
        let [dx, dy] = way.offset;
        let mut tried = None;
        for d in [[dx, dy], [dx / 2, dy / 2], [0, 0]] {
            let mut to = [w[0] + d[0], w[1] + d[1]];
            for b in decks {
                to = b.beside(to, (w[b.axis] - here[b.axis]).signum(), trip.size);
            }
            if tried == Some(to) || (d != [0, 0] && !trip.straight(w, to)) {
                continue;
            }
            if to != here && held(cells, trip, to) == Held::Standing {
                continue;
            }
            tried = Some(to);
            let end = |p: [i32; 2]| p == to;
            match search(trip, decks, LEG_NODES, extra, |p| octile(p, to), end) {
                Some((path, true)) if !path.is_empty() => return Some(path.into()),
                Some((path, false))
                    if nearer.as_ref().is_none_or(Vec::is_empty) && path.len() >= 2 =>
                {
                    nearer = Some(path);
                }
                _ => {}
            }
        }
    }
    // A way too winding to be found again in a few cells is kept to.
    own(false).or_else(|| nearer.filter(|p| !p.is_empty()).map(VecDeque::from))
}

/// Moves the unit's mark on its way to the cell nearest to it, a stretch
/// ahead at the most, and tells how far the end is.
fn follow(way: &mut Way, here: [i32; 2], goal: &Goal) -> u32 {
    if way.route.is_empty() {
        return goal.left(here) / 16;
    }
    let from = way.along as usize;
    let to = (from + AHEAD + AHEAD / 2).min(way.route.len() - 1);
    let seen = |p: [u16; 2]| {
        let p = at(p);
        square(p, here).min(square([p[0] + way.offset[0], p[1] + way.offset[1]], here))
    };
    let best = (from.min(to)..=to)
        .min_by_key(|&k| (seen(way.route[k]), Reverse(k)))
        .unwrap_or(to);
    way.along = best as u32;
    let end = way.route.len() - 1 - best;
    end as u32 + chebyshev(at(way.route[best]), here) as u32
}

/// One run of the Move op at time `t`. A plain walk to somewhere else does not
/// end on a bridge nor at its ends while there is room past them: those pushed
/// back there by who comes the other way would stay, and shut it.
pub(super) fn op(
    sim: &mut Simulation,
    m: &mut MissionWorld,
    lib: &ObjectLibrary,
    i: usize,
    t: u64,
) -> Op {
    let end = run(sim, m, lib, i, t);
    if matches!(end, Op::End(_)) && sim.gameplay.restored() {
        let here = [m.objects[i].x, m.objects[i].y].map(i32::from);
        let mv = sim.gameplay.actors[i].movement.as_ref();
        let asked = mv.filter(|mv| strolls(sim, i, mv)).map(|mv| [mv.asked[0], mv.asked[1]]);
        let shuts = |to| {
            spans(m, lib).any(|b| kept_clear(sim, &b, to).is_some_and(|r| b.covers(here, r, 2)))
        };
        if asked.is_some_and(shuts) {
            let trip = Trip::new(sim, m, lib, i);
            if nest_in(sim, m, lib, i, &trip).is_some() {
                return Op::Again(POLL_MS);
            }
        }
    }
    end
}
fn run(
    sim: &mut Simulation,
    m: &mut MissionWorld,
    lib: &ObjectLibrary,
    i: usize,
    t: u64,
) -> Op {
    let here = [m.objects[i].x, m.objects[i].y];
    let Some(mv) = sim.gameplay.actors[i].movement.clone() else {
        return Op::End(false);
    };
    let mut rect = mv.rect;
    if let Some(j) = mv.target {
        if !m.objects.get(j).is_some_and(alive) {
            return Op::End(false);
        }
        rect = target_rect(sim, m, lib, j);
    }
    // One of a group already on the point still goes to its own place.
    let mustering = !mv.way.ready && strolls(sim, i, &mv);
    let alone = sim.gameplay.actors[i].group.is_none();
    if arrived(here, rect, mv.range) && (alone || !mustering) {
        return Op::End(!mv.way.short || mv.way.place.is_none());
    }
    if mv.way.place == Some(here) {
        return Op::End(!mv.way.short);
    }
    let trip = Trip::new(sim, m, lib, i);
    if rect != mv.rect || !mv.way.ready {
        // What it follows moved: the way stays while it still leads there,
        // and is found again when the end has gone astray.
        let gone = chebyshev([rect[0], rect[1]], [mv.way.aim[0], mv.way.aim[1]]);
        let left = mv.way.route.len() as i32 - mv.way.along as i32;
        if let Some(mv) = sim.gameplay.actors[i].movement.as_mut() {
            mv.rect = rect;
        }
        let again = !mv.way.ready || mv.way.short || gone > (left / 4).max(2);
        if again {
            if let Some(mv) = sim.gameplay.actors[i].movement.as_mut()
                && mv.way.ready
            {
                mv.way.place = None;
                mv.way.short = false;
            }
            if !set_out(sim, m, lib, i, &trip, false) {
                return Op::End(false);
            }
        } else if left <= AHEAD as i32 {
            sim.gameplay.actors[i].path.clear();
        }
        // Its own place may be where it stands.
        let mv = sim.gameplay.actors[i].movement.clone().unwrap_or_default();
        if mv.way.place == Some(here) || arrived(here, mv.rect, mv.range) {
            return Op::End(!mv.way.short);
        }
    }
    let strolls = strolls(sim, i, &mv);
    if sim.gameplay.tuned()
        && strolls
        && comes_in(sim, i, &trip)
        && !has_to_cross(sim, m, lib, i)
        && nest_in(sim, m, lib, i, &trip).is_none()
        && !on_the_way(m, lib, trip.here)
    {
        return Op::End(true);
    }
    let settled = sim.gameplay.settled();
    let tuned = sim.gameplay.tuned();
    let prompt = mv.way.gathers && strolls;
    let idle = if mv.way.gathers { IDLE_MS * 7 / 10 } else { IDLE_MS };
    let a = &mut sim.gameplay.actors[i];
    while a.path.front() == Some(&here) {
        a.path.pop_front();
    }
    let Some(mv) = a.movement.as_mut() else {
        return Op::End(false);
    };
    let goal = Goal::of(mv);
    let left = follow(&mut mv.way, trip.here, &goal);
    // The way leads to the middle of the group: by the end each goes off it
    // to its own place, and it is that one it has to be getting nearer to.
    if mv.way.slack > 0 && let Some(p) = goal.place {
        let far = chebyshev(p, trip.here);
        // Beside its place, or already going away from it: there it stays.
        let slack = i32::from(mv.way.slack);
        let leaving = mv.way.closest.is_some_and(|c| i32::from(c) <= slack && far > i32::from(c));
        if prompt
            && !tuned
            && (leaving && far <= slack || far <= 1 && slack > 1)
            && !on_the_way(m, lib, trip.here)
        {
            return Op::End(true);
        }
        if far <= AHEAD as i32 && mv.way.closest.is_none_or(|c| far < i32::from(c)) {
            mv.way.closest = Some(far as u8);
            mv.way.best_ms = t;
        }
    }
    if left < mv.way.best {
        mv.way.best = left;
        mv.way.best_ms = t;
        // A new way starts its count again: only one that gets nearer than
        // any before clears the tries, or they never come to an end.
        if !settled {
            mv.way.tries = 0;
        } else if mv.way.least == 0 {
            mv.way.least = left.max(1);
        } else if left + NEARER <= mv.way.least {
            mv.way.least = left.max(1);
            mv.way.tries = 0;
            mv.way.queued = 0;
        }
    } else if t >= mv.way.best_ms + patience(&mv.way, &goal, trip.here, idle) && mv.way.polls == 0 {
        // Walking to and fro without getting nearer: round a crowd the
        // place of a Move is as good as reached.
        let p = goal.place.unwrap_or([goal.rect[0], goal.rect[1]]);
        let tries = mv.way.tries;
        let slack = i32::from(mv.way.slack);
        let close = chebyshev(p, trip.here) <= AHEAD as i32 && !has_to_cross(sim, m, lib, i);
        if strolls
            && slack > 0
            && chebyshev(p, trip.here) <= slack + 2
            && !on_the_way(m, lib, trip.here)
        {
            if tuned && nest_in(sim, m, lib, i, &trip).is_some() {
                return Op::Again(POLL_MS);
            }
            return Op::End(true);
        }
        if strolls && close && queueing(sim, m, lib, &trip, i, t, QUEUE_TRIES_NEAR) {
            // Its turn has not come.
        } else if strolls && close {
            if tries >= 2 || !settle(sim, m, lib, i, &trip, p) {
                return Op::End(true);
            }
            if let Some(mv) = sim.gameplay.actors[i].movement.as_mut() {
                mv.way.tries = tries + 1;
                mv.way.best_ms = t;
            }
        } else if !again(sim, m, lib, i, &trip, t) {
            return Op::End(false);
        }
    }
    let a = &mut sim.gameplay.actors[i];
    let beside = |p: [u16; 2]| chebyshev(at(p), trip.here) == 1;
    // The next stretch before this one ends, so that nobody stops to think.
    let ending = a.path.len() <= AHEAD / 3 && a.path.back().is_none_or(|&p| !goal.met(at(p)));
    let astray = a.path.front().is_some_and(|&p| !beside(p));
    if ending || astray {
        if let Some(path) = leg(sim, i, &trip, false) {
            sim.gameplay.actors[i].path = path;
        } else if astray {
            sim.gameplay.actors[i].path.clear();
        }
    }
    if let Some(next) = ahead(sim, m, lib, i) {
        return go(sim, m, lib, i, next, t);
    }
    blocked(sim, m, lib, i, &trip, t)
}
/// How long a walk may go on without getting nearer.
fn patience(way: &Way, goal: &Goal, here: [i32; 2], idle: u64) -> u64 {
    let near = |p| chebyshev(p, here) <= i32::from(way.slack) + 2;
    if way.slack > 0 && goal.place.is_some_and(near) { idle } else { STUCK_MS }
}
/// Whether it stands where its group gathers, round the point it was sent to.
fn among(sim: &Simulation, i: usize, trip: &Trip) -> bool {
    let a = &sim.gameplay.actors[i];
    let Some(group) = a.group.and_then(|id| sim.gameplay.groups.get(&id)) else {
        return false;
    };
    let wide = block_radius(group.members.len() as i32, (trip.size[0] * trip.size[1]).max(1));
    (a.movement.as_ref()).is_some_and(|mv| {
        let point = [mv.asked[0], mv.asked[1]];
        chebyshev(point, trip.here) <= wide + 1 + i32::from(mv.way.slack)
    })
}
/// The next cell, when the unit can take it now.
fn ahead(sim: &Simulation, m: &MissionWorld, lib: &ObjectLibrary, i: usize) -> Option<[u16; 2]> {
    let next = *sim.gameplay.actors[i].path.front()?;
    let o = &m.objects[i];
    (chebyshev(at(next), [o.x as i32, o.y as i32]) == 1
        && enters(&sim.gameplay.pathing.cells, lib, o, next))
    .then_some(next)
}
fn go(
    sim: &mut Simulation,
    m: &mut MissionWorld,
    lib: &ObjectLibrary,
    i: usize,
    next: [u16; 2],
    t: u64,
) -> Op {
    let a = &mut sim.gameplay.actors[i];
    a.waiting_for = None;
    if let Some(mv) = a.movement.as_mut() {
        mv.waits = 0;
        mv.way.polls = 0;
    }
    match step(sim, m, lib, i, next, t, false) {
        Begin::Step(ms) => Op::Again(ms),
        _ => Op::Again(POLL_MS),
    }
}

/// The unit cannot take its next cell: it goes round who stands there at
/// once, waits a little for who is passing, then goes round them too, then
/// changes places or has the way cleared. Without getting nearer it looks
/// for another whole way, and in the end gives up.
fn blocked(
    sim: &mut Simulation,
    m: &mut MissionWorld,
    lib: &ObjectLibrary,
    i: usize,
    trip: &Trip,
    t: u64,
) -> Op {
    let tuned = sim.gameplay.tuned();
    let to_point = (sim.gameplay.actors[i].movement.as_ref()).is_some_and(|mv| strolls(sim, i, mv));
    let cross = has_to_cross(sim, m, lib, i);
    let a = &mut sim.gameplay.actors[i];
    let next = a.path.front().copied();
    a.waiting_for = next;
    let Some(mv) = a.movement.as_mut() else {
        return Op::End(false);
    };
    mv.state = 2;
    mv.waits = mv.waits.saturating_add(1);
    mv.way.polls += 1;
    let polls = mv.way.polls;
    let goal = Goal::of(mv);
    let best_ms = mv.way.best_ms;
    let near = mv.way.route.len() <= mv.way.along as usize + AHEAD;
    let slack = i32::from(mv.way.slack);
    let cells = &sim.gameplay.pathing.cells;
    let who = next.map(|p| held(cells, trip, at(p)));
    let gate = next.is_some_and(|p| {
        block(p, trip.size.map(|n| n as usize))
            .any(|c| cells.inside(c) && cells.at(c) & GATEWAY != 0)
    });
    if gate && who != Some(Held::Standing) && polls < GATE_POLLS {
        return Op::Again(POLL_MS);
    }
    // Its cell where the group gathers was taken, or those who stand there
    // have shut the way to it: another one, or here if there is none better.
    if tuned && to_point && slack > 0 {
        let end = goal.place.unwrap_or([goal.rect[0], goal.rect[1]]);
        let lost = held(cells, trip, end) == Held::Standing;
        if near
            && !cross
            && (who == Some(Held::Standing) || lost)
            && (polls == 1 || polls % HELD == 0)
            && chebyshev(end, trip.here) <= 2 * AHEAD as i32
        {
            match nest_in(sim, m, lib, i, trip) {
                Some(q) if q != end => return Op::Again(POLL_MS),
                Some(_) => {}
                None if on_the_way(m, lib, trip.here) => {}
                None => return Op::End(true),
            }
        }
    }
    let gathers = (sim.gameplay.actors[i].movement.as_ref()).is_some_and(|mv| mv.way.gathers);
    let cells = &sim.gameplay.pathing.cells;
    // It has come to those of its group who already stand round the point.
    if to_point
        && slack > 0
        && !tuned
        && gathers
        && (who == Some(Held::Standing) || polls >= IDLE_POLLS)
        && among(sim, i, trip)
        && !on_the_way(m, lib, trip.here)
    {
        return Op::End(true);
    }
    // Others are in the way and its place is at hand: near enough.
    if to_point && slack > 0 && !tuned && polls >= IDLE_POLLS
        && goal.place.is_some_and(|p| chebyshev(p, trip.here) <= slack)
        && !on_the_way(m, lib, trip.here)
    {
        return Op::End(true);
    }
    // The place it goes to was taken meanwhile: the nearest one free.
    if to_point && near && !cross && !(tuned && slack > 0) && (polls == 1 || polls % HELD == 0) {
        let p = goal.place.unwrap_or([goal.rect[0], goal.rect[1]]);
        let queues = sim.gameplay.settled() && who == Some(Held::Moving)
            && (slack == 0 || on_the_way(m, lib, trip.here));
        let crowded = polls >= if queues { 10 * HELD } else { 2 * HELD };
        if chebyshev(p, trip.here) <= AHEAD as i32
            && (crowded || held(cells, trip, p) == Held::Standing)
        {
            // None nearer than where it stands: it has arrived.
            if !settle(sim, m, lib, i, trip, p) {
                return Op::End(true);
            }
        }
    }
    // Held up on the wrong side of a bridge with traffic: over to its own.
    if polls % 2 == 0
        && let Some(side) = own_side(sim, i, trip)
    {
        sim.gameplay.actors[i].path.push_front(side);
        if let Some(next) = ahead(sim, m, lib, i) {
            sim.gameplay.actors[i].path.clear();
            return go(sim, m, lib, i, next, t);
        }
        sim.gameplay.actors[i].path.pop_front();
    }
    let round = match who {
        Some(Held::Moving) => polls >= PATIENCE && polls % PATIENCE == 0,
        _ => polls % 2 == 1,
    };
    if round {
        let before = sim.gameplay.actors[i].path.len();
        if let Some(path) = leg(sim, i, trip, true) {
            // Not far out of the way for who will be gone in a moment.
            let short = path.len() <= before + 6 || polls >= HELD || who != Some(Held::Moving);
            // Nor back where it comes from, to and fro in a crowd.
            let a = &sim.gameplay.actors[i];
            let back = a.walk.as_ref().is_some_and(|w| path.front() == Some(&w.from));
            // Unless who is in the way stays and the end is there.
            let ends = path.back().is_some_and(|&p| goal.met(at(p)));
            let sure = ends && who != Some(Held::Moving);
            if short && (!back || sure || polls >= 3 * HELD) {
                sim.gameplay.actors[i].path = path;
                if let Some(next) = ahead(sim, m, lib, i) {
                    return go(sim, m, lib, i, next, t);
                }
            }
        }
    }
    if polls >= HELD {
        if let Some(op) = change_places(sim, m, lib, i, trip, t) {
            return op;
        }
        if polls % 5 == 0 && !clear_deck(sim, m, lib, i, trip, t) {
            make_room(sim, m, lib, i, trip, t);
        }
    }
    if !to_point && near && polls >= CROWDED {
        return Op::End(false);
    }
    if t >= best_ms + STUCK_MS && !again(sim, m, lib, i, trip, t) {
        return Op::End(false);
    }
    Op::Again(POLL_MS)
}

/// The next cell toward its own half of the bridge it is on, straight across.
fn own_side(sim: &Simulation, i: usize, trip: &Trip) -> Option<[u16; 2]> {
    let way = &sim.gameplay.actors[i].movement.as_ref()?.way;
    let to = at(*way.route.get((way.along as usize + AHEAD).min(way.route.len().max(1) - 1))?);
    let here = trip.here;
    sim.gameplay.pathing.decks.iter().find_map(|b| {
        let side = b.beside(here, (to[b.axis] - here[b.axis]).signum(), trip.size);
        let step = [0, 1].map(|c| here[c] + (side[c] - here[c]).signum());
        (step != here && trip.label(step) == trip.home).then(|| cell(step))
    })
}
/// Whether the unit held up stands among others on the move too: it waits
/// its turn, `most` times at the most before it counts as stuck.
fn queueing(
    sim: &mut Simulation,
    m: &MissionWorld,
    lib: &ObjectLibrary,
    trip: &Trip,
    i: usize,
    t: u64,
    most: u8,
) -> bool {
    if !sim.gameplay.settled() {
        return false;
    }
    if bridge_at_work(sim, m, lib, i) {
        if let Some(mv) = sim.gameplay.actors[i].movement.as_mut() {
            mv.way.best_ms = t;
        }
        return true;
    }
    let cells = &sim.gameplay.pathing.cells;
    let [x, y] = trip.here;
    let among = (AROUND.iter()).any(|d| held(cells, trip, [x + d[0], y + d[1]]) == Held::Moving);
    let Some(mv) = sim.gameplay.actors[i].movement.as_mut() else {
        return false;
    };
    if !among || mv.way.queued >= most {
        return false;
    }
    mv.way.queued += 1;
    mv.way.best_ms = t;
    true
}
/// The unit got no nearer for a while: another whole way, round who stands
/// there too, or `false` after trying a few times.
fn again(
    sim: &mut Simulation,
    m: &MissionWorld,
    lib: &ObjectLibrary,
    i: usize,
    trip: &Trip,
    t: u64,
) -> bool {
    // Too many look for theirs in this step: it waits where it is, as it did.
    if sim.gameplay.united() && BOARD.with_borrow(|b| b.looked) > LOOKS {
        return true;
    }
    let tries = (sim.gameplay.actors[i].movement.as_ref()).map_or(TRIES, |mv| mv.way.tries);
    // In a queue another way is still looked for, without giving up.
    if queueing(sim, m, lib, trip, i, t, QUEUE_TRIES) {
        set_out(sim, m, lib, i, trip, true);
        return true;
    }
    if tries + 1 >= TRIES || !set_out(sim, m, lib, i, trip, true) {
        return false;
    }
    if let Some(mv) = sim.gameplay.actors[i].movement.as_mut() {
        mv.way.tries = tries + 1;
        mv.way.best_ms = t;
    }
    true
}

/// Two units held up by each other, each where the other wants to go: they
/// change places, a step each.
fn change_places(
    sim: &mut Simulation,
    m: &mut MissionWorld,
    lib: &ObjectLibrary,
    i: usize,
    trip: &Trip,
    t: u64,
) -> Option<Op> {
    let next = *sim.gameplay.actors[i].path.front()?;
    if trip.size != [1, 1] || chebyshev(at(next), trip.here) != 1 || trip.label(at(next)) == 0 {
        return None;
    }
    let k = occupant(sim, m, lib, trip.layer, next, i)?;
    let (o, x) = (&m.objects[i], &m.objects[k]);
    let b = &sim.gameplay.actors[k];
    let theirs = *b.path.front()?;
    let waits = b.movement.as_ref().is_some_and(|mv| {
        mv.state == 2 && !mv.failed && mv.way.polls >= HELD / 2 && mv.due_ms <= t + POLL_MS
    });
    let q = at(next);
    let mine = [q[0] - trip.here[0], q[1] - trip.here[1]];
    let its = [theirs[0] as i32 - q[0], theirs[1] as i32 - q[1]];
    if !waits
        || movement::stepping(sim, k)
        || b.frozen_until > sim.ticks
        || footprint(lib, x) != [1, 1]
        || !allied(m, o.owner, x.owner)
        || !travels(sim, m, k)
        || mine[0] * its[0] + mine[1] * its[1] >= 0
        || !trip.inside(trip.here)
        || trip.label(trip.here) == 0
    {
        return None;
    }
    let back = cell(trip.here);
    let op = go(sim, m, lib, i, next, t);
    let Op::Again(ms) = op else {
        return Some(op);
    };
    if let Op::Again(theirs) = go(sim, m, lib, k, back, t)
        && let Some(mv) = sim.gameplay.actors[k].movement.as_mut()
    {
        mv.due_ms = t + theirs;
    }
    sim.gameplay.actors[k].path.clear();
    // The second to leave wiped the marks of the first to come.
    let bits = OCCUPIED[trip.layer] | TRANSIT[trip.layer];
    sim.gameplay.pathing.cells.set(at(next), bits, true);
    Some(Op::Again(ms))
}

/// There is no way round an idle unit of the same kingdom: it takes a step
/// aside, and so do those behind it as far as the first free cell. Who was
/// told to hold its ground stays.
fn make_room(
    sim: &mut Simulation,
    m: &mut MissionWorld,
    lib: &ObjectLibrary,
    i: usize,
    trip: &Trip,
    t: u64,
) {
    let Some(next) = sim.gameplay.actors[i].path.front().copied().or_else(|| {
        // Without even a stretch: the next cell of the way.
        let mv = sim.gameplay.actors[i].movement.as_ref()?;
        let from = mv.way.along as usize;
        (mv.way.route.iter().skip(from).copied()).find(|&p| chebyshev(at(p), trip.here) == 1)
    }) else {
        return;
    };
    if trip.size != [1, 1] || chebyshev(at(next), trip.here) != 1 {
        return;
    }
    let owner = m.objects[i].owner;
    let steady = sim.gameplay.steady();
    let most = if steady { 160 } else { 48 };
    let idle = |sim: &Simulation, k: usize| {
        let (o, a) = (&m.objects[k], &sim.gameplay.actors[k]);
        o.owner == owner
            && crate::selection::unit(o)
            && match a.intent {
                None => true,
                // Who stands round the one it follows lets it out.
                Some(Intent::Follow(_)) => steady,
                _ => false,
            }
            && a.movement.is_none()
            && a.stance == 0
            && a.appearing_until == 0
            && a.frozen_until <= sim.ticks
            && !has_effect(sim, k, effect::STONE)
            && !movement::stepping(sim, k)
            && footprint(lib, o) == [1, 1]
            && travels(sim, m, k)
    };
    // Whose cells the way goes on over: the last to step on.
    let route: Vec<[i32; 2]> = {
        let a = &sim.gameplay.actors[i];
        let way = a.movement.as_ref().map(|mv| &mv.way);
        a.path
            .iter()
            .chain(way.into_iter().flat_map(|w| {
                w.route.iter().skip(w.along as usize).take(AHEAD)
            }))
            .map(|&p| at(p))
            .collect()
    };
    let mut line: Vec<([i32; 2], usize, usize)> = Vec::new();
    let Some(first) = occupant(sim, m, lib, trip.layer, next, i).filter(|&k| idle(sim, k)) else {
        return;
    };
    line.push((at(next), first, 0));
    let decks = kept_off(sim, m, lib);
    let mut free: Option<([i32; 2], usize)> = None;
    let mut on_way: Option<([i32; 2], usize)> = None;
    let mut n = 0;
    while n < line.len() && n < most && free.is_none() {
        let (p, ..) = line[n];
        for d in AROUND {
            let q = [p[0] + d[0], p[1] + d[1]];
            if q == trip.here || trip.label(q) != trip.home || line.iter().any(|l| l.0 == q) {
                continue;
            }
            match held(&sim.gameplay.pathing.cells, trip, q) {
                Held::Free if route.contains(&q) || boards(&decks, p, q) => on_way = on_way.or(Some((q, n))),
                Held::Free => {
                    free = Some((q, n));
                    break;
                }
                Held::Standing => {
                    if let Some(k) = occupant(sim, m, lib, trip.layer, cell(q), i)
                        && idle(sim, k)
                    {
                        line.push((q, k, n));
                    }
                }
                Held::Moving => {}
            }
        }
        n += 1;
    }
    let Some((mut to, mut n)) = free.or(on_way) else {
        return;
    };
    loop {
        let (p, k, before) = line[n];
        step(sim, m, lib, k, cell(to), t, false);
        sim.objects[k].order = OrderState::Moving;
        if n == 0 {
            break;
        }
        (to, n) = (p, before);
    }
}

/// How many idle units one look of [`clear_deck`] may have step aside.
const DECK_LINE: usize = 160;
/// Times the way may open before a unit that gets no nearer.
const DECK_TURNS: u8 = 60;
/// On a bridge there is no other way round: whoever stands there with
/// nothing to do, of the kingdom or of an ally's and of any size, takes a step
/// for who has to pass, and so do those in its way as far as there is room,
/// onward before back. [`make_room`] only knows units of one cell and one
/// kingdom, and a machine or an ally's guard shut a bridge for good. Who was
/// told to hold its ground stays. `false` when nobody moved.
fn clear_deck(
    sim: &mut Simulation,
    m: &mut MissionWorld,
    lib: &ObjectLibrary,
    i: usize,
    trip: &Trip,
    t: u64,
) -> bool {
    if !sim.gameplay.restored() || trip.layer != 1 || !on_the_way(m, lib, trip.here) {
        return false;
    }
    let a = &sim.gameplay.actors[i];
    let way = a.movement.as_ref().map(|mv| &mv.way);
    // Toward the next cell of its way, or the one after it: in a group the way
    // is another's, and may be a cell aside.
    let along = way.into_iter().flat_map(|w| w.route.iter().skip(w.along as usize));
    let next = (a.path.front().into_iter().chain(along)).map(|&p| at(p)).find(|&p| p != trip.here);
    let Some(next) = next else {
        return false;
    };
    let ahead = [0, 1].map(|c| (next[c] - trip.here[c]).signum());
    let owner = m.objects[i].owner;
    // Who may be asked, by the cells they stand on.
    let mut idle = BTreeMap::new();
    for (k, o) in m.objects.iter().enumerate() {
        if k == i
            || !mobile(o)
            || !alive(o)
            || lib.layer(o) != trip.layer
            || chebyshev([o.x as i32, o.y as i32], trip.here) > 2 * TRAFFIC
            || sim.objects.get(k).is_none_or(|s| s.holder.is_some())
        {
            continue;
        }
        let a = &sim.gameplay.actors[k];
        let yields = allied(m, owner, o.owner)
            && crate::selection::unit(o)
            && matches!(a.intent, None | Some(Intent::Follow(_)))
            && a.movement.is_none()
            && (a.stance == 0 || a.temporary_hold)
            && a.appearing_until == 0
            && a.frozen_until <= sim.ticks
            && !has_effect(sim, k, effect::STONE)
            && !movement::stepping(sim, k)
            && travels(sim, m, k);
        let size = footprint(lib, o);
        for c in block([o.x, o.y], size) {
            idle.insert(c, yields.then_some((k, [o.x as i32, o.y as i32], size)));
        }
    }
    let size = trip.size.map(|n| n as usize);
    let own: BTreeSet<[i32; 2]> = block(cell(trip.here), size).collect();
    // Where it goes next; or, that held by another who waits as well, any
    // other step onward.
    let mut tries: Vec<(i32, usize, [i32; 2])> = (AROUND.iter().enumerate())
        .map(|(n, d)| (-(d[0] * ahead[0] + d[1] * ahead[1]), n, *d))
        .filter(|&(along, _, d)| {
            let q = [trip.here[0] + d[0], trip.here[1] + d[1]];
            along < 0 && trip.label(q) == trip.home
        })
        .collect();
    tries.sort_unstable();
    let decks = kept_off(sim, m, lib);
    let opens = |d: [i32; 2]| {
        let to = cell([trip.here[0] + d[0], trip.here[1] + d[1]]);
        let need: Vec<_> = block(to, size).filter(|c| !own.contains(c)).collect();
        let mut line = Line {
            cells: &sim.gameplay.pathing.cells,
            decks: &decks,
            idle: &idle,
            onward: d,
            kept: own.iter().chain(&need).copied().collect(),
            asked: BTreeSet::new(),
            steps: Vec::new(),
            taken: Vec::new(),
        };
        (line.clear(&need) && !line.steps.is_empty()).then_some(line.steps)
    };
    let Some(steps) = tries.into_iter().find_map(|(.., d)| opens(d)) else {
        return false;
    };
    for &(k, to) in &steps {
        step(sim, m, lib, k, cell(to), t, false);
        sim.objects[k].order = OrderState::Moving;
    }
    // The way is opening before it: that is getting on, though not without
    // end if it never comes nearer.
    let a = &mut sim.gameplay.actors[i];
    if let Some(mv) = a.movement.as_mut().filter(|mv| mv.way.queued < DECK_TURNS) {
        mv.way.queued += 1;
        mv.way.best_ms = t;
        if let Some(s) = a.stall.as_mut() {
            s.still = 0;
        }
    }
    true
}
/// Those who step aside on a bridge ([`clear_deck`]), whoever has room first.
struct Line<'a> {
    cells: &'a Cells,
    decks: &'a [Deck],
    idle: &'a BTreeMap<[i32; 2], Option<Idler>>,
    onward: [i32; 2],
    /// The cells nobody may step on: those of who passes, and those taken.
    kept: BTreeSet<[i32; 2]>,
    asked: BTreeSet<usize>,
    /// Who goes where, the first to go first, and the size of each.
    steps: Vec<(usize, [i32; 2])>,
    taken: Vec<([i32; 2], [usize; 2])>,
}
/// A unit with nothing to do: where it stands and its size.
type Idler = (usize, [i32; 2], [usize; 2]);
impl Line<'_> {
    fn goes(&self, k: usize) -> bool {
        self.steps.iter().any(|s| s.0 == k)
    }
    /// Has everybody on the cells of `need` leave them.
    fn clear(&mut self, need: &[[i32; 2]]) -> bool {
        need.iter().all(|&c| match self.idle.get(&c) {
            None => self.cells.at(c) & OCCUPIED[1] == 0,
            Some(&None) => false,
            Some(&Some(idler)) => self.goes(idler.0) || self.aside(idler),
        })
    }
    /// Has one unit take a step, after those in the way of it.
    fn aside(&mut self, (k, p, size): Idler) -> bool {
        if self.asked.len() >= DECK_LINE || !self.asked.insert(k) {
            return false;
        }
        let large = size != [1, 1];
        let ground = |c: [i32; 2]| {
            self.cells.inside(c) && self.cells.passable(c) && {
                let w = self.cells.at(c);
                w & GATEWAY == 0 && (large || w & super::pathing::STATIC == 0)
            }
        };
        let own: Vec<[i32; 2]> = block(cell(p), size).collect();
        let mut ways: Vec<(bool, bool, i32, usize, [i32; 2], Vec<[i32; 2]>)> = Vec::new();
        for (n, d) in AROUND.into_iter().enumerate() {
            let q = [p[0] + d[0], p[1] + d[1]];
            if q[0] < 0 || q[1] < 0 {
                continue;
            }
            let to: Vec<[i32; 2]> = block(cell(q), size).filter(|c| !own.contains(c)).collect();
            if to.iter().any(|&c| !ground(c) || self.kept.contains(&c)) {
                continue;
            }
            // Nor may it stay on a cell somebody needs.
            if block(cell(q), size).any(|c| self.kept.contains(&c)) {
                continue;
            }
            let taken = to.iter().any(|c| match self.idle.get(c) {
                Some(&Some((k, ..))) => !self.goes(k),
                Some(None) => true,
                None => self.cells.at(*c) & OCCUPIED[1] != 0,
            });
            let onward = d[0] * self.onward[0] + d[1] * self.onward[1];
            ways.push((boards(self.decks, p, q), taken, -onward, n, q, to));
        }
        ways.sort_unstable();
        for (.., q, to) in ways {
            let (kept, steps) = (self.kept.clone(), self.steps.len());
            self.kept.extend(own.iter().copied());
            self.kept.extend(to.iter().copied());
            if self.clear(&to) {
                // What they leave is free for the one they step aside for,
                // where they go is not.
                self.steps.push((k, q));
                self.taken.push((q, size));
                self.kept = kept;
                for &(q, size) in &self.taken[steps..] {
                    self.kept.extend(block(cell(q), size));
                }
                return true;
            }
            self.kept = kept;
            self.steps.truncate(steps);
            self.taken.truncate(steps);
        }
        false
    }
}

/// A cell beside `p`, or `p` itself, is on the unit's land.
pub(super) fn beside(
    sim: &mut Simulation,
    m: &MissionWorld,
    lib: &ObjectLibrary,
    i: usize,
    p: [u16; 2],
) -> bool {
    let trip = Trip::new(sim, m, lib, i);
    trip.home != 0 && (0..=1).any(|r| ring(at(p), r).iter().any(|&q| trip.label(q) == trip.home))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_has_each_cell_once() {
        for r in 0..6 {
            let cells: BTreeSet<_> = ring([10, 10], r).into_iter().collect();
            assert_eq!(cells.len(), if r == 0 { 1 } else { 8 * r as usize });
            assert!(cells.iter().all(|&p| chebyshev(p, [10, 10]) == r));
        }
    }
}
