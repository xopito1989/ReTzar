//! Orders that cannot be carried out, from the rules of version 21 on.
//!
//! A walk that fails is tried again by whoever asked for it: who follows a
//! unit it cannot get to, a patrol towards a closed place or a peasant shut
//! in with its load went on for ever. Here every unit that walks for an
//! order is looked at each step. What counts is that it gets on, not how
//! long it takes: nearer to the end of its way than ever, on another way
//! found meanwhile, or behind somebody who is walking away. Who waits its
//! turn among others that do get on waits with them. Only who has none of
//! that for [`LIMIT`] steps is stuck, and its order ends there.

use super::movement::{self, footprint_rect, target_rect};
use super::*;
use std::collections::BTreeMap;

/// Steps of the simulation without getting on after which a unit is stuck:
/// five real seconds at the normal speed (the clock runs at four fifths).
pub(super) const LIMIT: u32 = 80;
/// Who changed its cell within these steps is walking: a machine takes up to
/// two seconds for one.
const WALKS: u32 = 40;
/// Who got on within these steps leads a queue.
const LEADS: u32 = 40;
/// How often a unit in a queue looks again, and how long it stays in one
/// without getting on itself: a minute among those who go elsewhere, five
/// behind those who go where it goes.
const AGAIN: u32 = 20;
const QUEUE: u32 = 960;
const LONG: u32 = 4800;
/// Held up so long behind those who stay round their leader, it stays too.
const HELD: u32 = 60;
/// A crowd about the last cell on the way to a place out of reach.
const SHORE: u32 = 10;
/// Cells between two of the same queue, and between the ends of their ways.
const TOUCH: u16 = 3;
const SAME: u32 = 16;
/// Other ways and detours taken without ever getting nearer than before.
const WAYS: u8 = 8;
/// A way this much longer than what was left is another way.
const LONGER: u32 = 6;
/// How far who goes after a moving target, or round an obstacle, has to
/// come from where it was.
const ALONG: u32 = 3;
/// A walk is begun again within these steps, or it is over.
const BETWEEN: u32 = 4;
/// Who stays outside the circle looks for room again after five seconds, so
/// many times.
const LOOKS: u8 = 4;
/// Near what it works on or fights: those who find no room there wait.
const NEAR: u32 = 6;
/// How long a stuck unit does not engage by itself what it could not get to.
const LEFT_ALONE: u64 = 30_000 / TICK_MS;

/// How the walk of an order gets on (kept in its [`Actor`]).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Stall {
    /// What the walk leads to: an object, or else the cells asked for.
    target: Option<usize>,
    asked: [i32; 4],
    range: u32,
    /// Where the target stood, and the unit, when it last got on.
    seen: [i32; 2],
    from: [u16; 2],
    /// Where the unit is now.
    at: [u16; 2],
    /// The cells left at the last look, the fewest on this way, and the
    /// fewest on any.
    last: u32,
    least: u32,
    nearest: u32,
    /// The nearest to the end it came in a straight line: who is pushed off
    /// its way through a crowd gets on beside it.
    line: u32,
    ways: u8,
    /// Its place in a group, which may change on the way.
    place: Option<[u16; 2]>,
    /// Steps without getting on, and those spent in a queue.
    pub still: u32,
    queued: u32,
    /// Steps on the same cell.
    stood: u32,
    /// Steps without a walk, between two tries of it.
    off: u32,
}

/// A stay in the crowd round whom a unit follows.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Rest {
    /// So many cells away; as good as beside until the other goes off.
    pub away: u32,
    /// Outside the circle it comes nearer once there is room: when it looks
    /// again, and how often it still does.
    again: u64,
    looks: u8,
}
/// A unit that rests is asked whether it goes on doing so.
pub(super) fn stays(
    sim: &mut Simulation,
    m: &MissionWorld,
    lib: &ObjectLibrary,
    i: usize,
    j: usize,
) -> bool {
    let Some(rest) = sim.gameplay.actors[i].rests.clone() else {
        return false;
    };
    let away = behind(m, lib, i, j);
    if away > rest.away + 1 {
        sim.gameplay.actors[i].rests = None;
        return false;
    }
    if rest.looks > 0 && sim.ticks >= rest.again {
        // It tries once more, and rests again where it gets to.
        sim.gameplay.actors[i].rests = Some(Rest { away: 0, ..rest });
        return false;
    }
    rest.away > 0
}

/// The orders looked at: those that walk to do something. An exploration, a
/// flight and the programs of the computer players have ends of their own.
fn watched(intent: &Intent) -> bool {
    !matches!(
        intent,
        Intent::Explore(_)
            | Intent::Flee(..)
            | Intent::Rescue(_)
            | Intent::FarBuild(_)
            | Intent::Approach(_)
            | Intent::Transport(_)
            | Intent::UseTransport(_)
    )
}
fn apart(a: [i32; 2], b: [i32; 2]) -> u32 {
    a[0].abs_diff(b[0]).max(a[1].abs_diff(b[1]))
}
fn at(p: [u16; 2]) -> [i32; 2] {
    p.map(i32::from)
}
/// Cells from a point to a rect.
fn gap(p: [i32; 2], r: [i32; 4]) -> u32 {
    apart(
        p,
        [
            p[0].clamp(r[0], r[2].max(r[0])),
            p[1].clamp(r[1], r[3].max(r[1])),
        ],
    )
}
/// The cells left to the end of the unit's way, by the way itself.
fn left(mv: &movement::Movement, here: [i32; 2]) -> u32 {
    let way = &mv.way;
    let by_way = match way.route.get(way.along as usize) {
        Some(&p) => (way.route.len() - 1 - way.along as usize) as u32 + apart(at(p), here),
        None => gap(here, mv.rect),
    };
    // At the end of the way of a group each goes on to its own place.
    way.place.map_or(by_way, |p| by_way.max(apart(at(p), here)))
}

/// The cells to the end in a straight line.
fn line(mv: &movement::Movement, here: [i32; 2]) -> u32 {
    mv.way
        .place
        .map_or_else(|| gap(here, mv.rect), |p| apart(at(p), here))
}

/// A look at unit `i` after its step; ends its order if it is stuck.
pub(super) fn look(
    sim: &mut Simulation,
    m: &MissionWorld,
    g: &MapGrid,
    lib: &ObjectLibrary,
    i: usize,
) {
    let looked = sim.gameplay.steady()
        && sim.gameplay.actors[i].intent.as_ref().is_some_and(watched)
        && m.objects[i].flags & FLAG_STORY == 0
        && crate::selection::unit(&m.objects[i])
        && !ai_managed(sim, m, i);
    if !looked {
        sim.gameplay.actors[i].stall = None;
        return;
    }
    let here = [m.objects[i].x, m.objects[i].y];
    let a = &sim.gameplay.actors[i];
    let Some(mv) = &a.movement else {
        // At work or in its place; or resting between two tries.
        let here = [m.objects[i].x, m.objects[i].y];
        let tries = a.stall.as_ref().is_some_and(|s| {
            s.still > 0 && s.at == here && (a.search_at.is_some() || s.off < BETWEEN)
        });
        let a = &mut sim.gameplay.actors[i];
        match a.stall.as_mut().filter(|_| tries) {
            Some(s) => {
                s.still += 1;
                s.off += 1;
            }
            None => a.stall = None,
        }
        if tries {
            judge(sim, m, g, lib, i);
        }
        return;
    };
    let seen = match mv.target.and_then(|j| m.objects.get(j)) {
        Some(o) => [o.x as i32, o.y as i32],
        None => [mv.asked[0], mv.asked[1]],
    };
    // A failed walk, or one not begun, has no way to measure.
    let ready = !mv.failed && (mv.way.ready || !super::travel::travels(sim, m, i));
    let now = ready.then(|| left(mv, at(here)));
    let straight = line(mv, at(here));
    let place = mv.way.place;
    let (target, range) = (mv.target, mv.range);
    let asked = if target.is_some() { [0; 4] } else { mv.asked };
    let kept = a.stall.clone();
    let fresh = |still| Stall {
        target,
        asked,
        range,
        seen,
        from: here,
        last: now.unwrap_or(u32::MAX),
        least: now.unwrap_or(u32::MAX),
        nearest: now.unwrap_or(u32::MAX),
        line: straight,
        place,
        still,
        ..Stall::default()
    };
    let mut s = match kept {
        Some(s) if (s.target, s.asked) == (target, asked) => s,
        // Sent to something else before it got anywhere: as stuck as it was.
        Some(s) if s.still > 0 && s.from == here => fresh(s.still),
        _ => fresh(0),
    };
    let mut on = false;
    if let Some(now) = now {
        if now < s.nearest {
            (s.nearest, s.ways) = (now, 0);
        }
        // Another way, or going round what stands in this one: it moves,
        // even if it is no nearer yet.
        let round = apart(at(here), at(s.from)) >= ALONG;
        let other = round || now >= s.last.saturating_add(LONGER) || place != s.place;
        if now < s.least {
            s.least = now;
            on = true;
        } else if other && s.ways < WAYS {
            s.ways += 1;
            s.least = now;
            on = true;
        }
        if other {
            s.line = straight;
        } else if straight < s.line {
            s.line = straight;
            on = true;
        }
        s.last = now;
        s.place = place;
    }
    // Who goes after somebody on the move may never get nearer to them.
    if target.is_some() && seen != s.seen && apart(at(here), at(s.from)) >= ALONG {
        on = true;
    }
    if on {
        (s.still, s.queued, s.seen, s.from) = (0, 0, seen, here);
    } else {
        s.still += 1;
    }
    s.stood = if s.at == here { s.stood + 1 } else { 0 };
    (s.at, s.off) = (here, 0);
    sim.gameplay.actors[i].stall = Some(s);
    judge(sim, m, g, lib, i);
}

/// What becomes of a unit that has not got on for a while.
fn judge(sim: &mut Simulation, m: &MissionWorld, g: &MapGrid, lib: &ObjectLibrary, i: usize) {
    let (Some(s), Some(intent)) = (
        sim.gameplay.actors[i].stall.clone(),
        sim.gameplay.actors[i].intent.clone(),
    ) else {
        return;
    };
    let follows = matches!(intent, Intent::Follow(_));
    // In the crowd round whom they follow they rest before they push.
    if follows
        && s.still >= AGAIN
        && let Some((away, room)) = rests(sim, m, g, lib, i, &s)
    {
        let now = sim.ticks;
        let a = &mut sim.gameplay.actors[i];
        halt(a);
        let looks = match (&a.rests, away > room) {
            (_, false) => 0,
            (Some(r), _) => r.looks.saturating_sub(1),
            (None, _) => LOOKS,
        };
        a.rests = Some(Rest {
            away: away.max(1),
            again: now + LIMIT as u64,
            looks,
        });
        a.stall = None;
        sim.objects[i].order = OrderState::Idle;
        return;
    }
    // Who still walks looks for another way, and has as long again for it.
    let limit = if s.stood < WALKS { 2 * LIMIT } else { LIMIT };
    if s.still < limit {
        return;
    }
    let wait = |sim: &mut Simulation, queued: u32| {
        if let Some(s) = sim.gameplay.actors[i].stall.as_mut() {
            s.still = s.still.min(LIMIT) - AGAIN;
            s.queued += queued;
        }
    };
    // Among those who fight or work round the same thing, its turn comes.
    let works = matches!(
        intent,
        Intent::Attack(_)
            | Intent::Harvest(_)
            | Intent::Chop(_)
            | Intent::Build(_)
            | Intent::Repair(_)
            | Intent::Deliver(_)
            | Intent::Board(_)
    );
    let here = [m.objects[i].x as i32, m.objects[i].y as i32];
    let rect = aim(sim, m, lib, &s);
    if works && gap(here, rect) <= NEAR + s.range && open(sim, m, g, lib, i, &s) {
        wait(sim, 0);
        return;
    }
    // Where there is no way it only comes as near as it can, and near that
    // place there is no turn to wait for.
    let ashore = (sim.gameplay.actors[i].movement.as_ref())
        .is_some_and(|mv| mv.way.short && line(mv, here) <= SHORE);
    let most = match queues(sim, m, lib, i) {
        _ if ashore => 0,
        _ if super::travel::bridge_at_work(sim, m, lib, i) => LONG,
        Turn::Near => LONG,
        Turn::Beside => QUEUE,
        Turn::None => 0,
    };
    if s.queued < most {
        wait(sim, AGAIN);
        return;
    }
    give_up(sim, i, &intent);
}
fn aim(sim: &Simulation, m: &MissionWorld, lib: &ObjectLibrary, s: &Stall) -> [i32; 4] {
    match s.target.filter(|&j| j < m.objects.len()) {
        Some(j) => target_rect(sim, m, lib, j),
        None => s.asked,
    }
}
/// Whether there is a way there at all, whoever stands in it.
fn open(
    sim: &mut Simulation,
    m: &MissionWorld,
    g: &MapGrid,
    lib: &ObjectLibrary,
    i: usize,
    s: &Stall,
) -> bool {
    let rect = aim(sim, m, lib, s);
    movement::opens(sim, m, g, lib, i, rect, s.range)
}

/// The room those who follow `j` take round it.
pub(super) fn circle(sim: &Simulation, m: &MissionWorld, i: usize, j: usize) -> u32 {
    let owner = m.objects[i].owner;
    let same = |k: usize, a: &Actor| {
        a.intent == Some(Intent::Follow(j)) && m.objects.get(k).is_some_and(|o| o.owner == owner)
    };
    let n = (sim.gameplay.actors.iter().enumerate())
        .filter(|&(k, a)| same(k, a))
        .count();
    // One alone has nobody to stand behind.
    if n < 2 {
        0
    } else {
        (n as u32 + 1).isqrt() / 2 + 2
    }
}
/// Its distance from whom it follows.
pub(super) fn behind(m: &MissionWorld, lib: &ObjectLibrary, i: usize, j: usize) -> u32 {
    let here = [m.objects[i].x as i32, m.objects[i].y as i32];
    gap(here, footprint_rect(lib, &m.objects[j]))
}
/// How far from whom it follows a unit may stay: in the circle round it, or
/// held up behind others that already stay.
fn rests(
    sim: &mut Simulation,
    m: &MissionWorld,
    g: &MapGrid,
    lib: &ObjectLibrary,
    i: usize,
    s: &Stall,
) -> Option<(u32, u32)> {
    let j = s.target.filter(|&j| j < m.objects.len())?;
    let away = behind(m, lib, i, j);
    let room = circle(sim, m, i, j);
    let o = &m.objects[i];
    let stays = |k: usize, a: &Actor| {
        a.intent == Some(Intent::Follow(j))
            && a.movement.is_none()
            && (m.objects.get(k))
                .is_some_and(|q| q.owner == o.owner && apart(at([q.x, q.y]), at([o.x, o.y])) <= 2)
            && behind(m, lib, k, j) <= away
    };
    let near = away <= room
        || s.still >= HELD
            && away <= 2 * room + 2
            && (sim.gameplay.actors.iter().enumerate()).any(|(k, a)| stays(k, a));
    (near && open(sim, m, g, lib, i, s)).then_some((away, room))
}

/// The units on their way at a step, gathered with those they touch, and
/// where those that get on are going in each gathering.
#[derive(Clone, Debug, Default)]
pub(crate) struct Queues {
    tick: u64,
    gathering: BTreeMap<usize, usize>,
    leads: Vec<Vec<[i32; 2]>>,
}
enum Turn {
    /// Somebody before it goes where it goes: it comes up, however long.
    Near,
    /// Others about it get on: they may clear its way.
    Beside,
    /// Those about it only hold up each other.
    None,
}

/// Whether the unit stands among others of its kingdom held up like it, one
/// of whom gets on: a queue.
fn queues(sim: &mut Simulation, m: &MissionWorld, lib: &ObjectLibrary, i: usize) -> Turn {
    let now = sim.ticks;
    if sim
        .gameplay
        .pathing
        .queues
        .as_ref()
        .is_none_or(|q| q.tick != now)
    {
        let mut spots: BTreeMap<[u16; 2], Vec<usize>> = BTreeMap::new();
        for (k, a) in sim.gameplay.actors.iter().enumerate() {
            if let (Some(_), Some(o)) = (&a.stall, m.objects.get(k)) {
                spots.entry([o.x, o.y]).or_default().push(k);
            }
        }
        // At a bridge everybody waits for one machine at the front, which
        // takes as long as [`LEADS`] for a single cell.
        let decks = if sim.gameplay.restored() {
            super::travel::mouths(m, lib)
        } else {
            Vec::new()
        };
        let leads_for = |o: &MapObject| {
            let here = [o.x as i32, o.y as i32];
            if decks.iter().any(|&r| gap(here, r) == 0) {
                LIMIT
            } else {
                LEADS
            }
        };
        let mut q = Queues {
            tick: now,
            ..Queues::default()
        };
        for first in spots.values().flatten() {
            if q.gathering.contains_key(first) {
                continue;
            }
            let n = q.leads.len();
            let mut leads = Vec::new();
            q.gathering.insert(*first, n);
            let mut line = vec![*first];
            while let Some(k) = line.pop() {
                let (o, a) = (&m.objects[k], &sim.gameplay.actors[k]);
                if let (Some(s), Some(mv)) = (&a.stall, &a.movement)
                    && s.still < leads_for(o)
                    && !mv.failed
                {
                    leads.push(s.seen);
                }
                for y in o.y.saturating_sub(TOUCH)..=o.y.saturating_add(TOUCH) {
                    for x in o.x.saturating_sub(TOUCH)..=o.x.saturating_add(TOUCH) {
                        for &j in spots.get(&[x, y]).into_iter().flatten() {
                            if m.objects[j].owner == o.owner && !q.gathering.contains_key(&j) {
                                q.gathering.insert(j, n);
                                line.push(j);
                            }
                        }
                    }
                }
            }
            q.leads.push(leads);
        }
        sim.gameplay.pathing.queues = Some(q);
    }
    let q = sim.gameplay.pathing.queues.as_ref().unwrap();
    let leads = q.gathering.get(&i).map_or(&[][..], |&n| &q.leads[n]);
    let Some(s) = &sim.gameplay.actors[i].stall else {
        return Turn::None;
    };
    if leads.iter().any(|&p| apart(p, s.seen) <= SAME) {
        Turn::Near
    } else if leads.is_empty() {
        Turn::None
    } else {
        Turn::Beside
    }
}

/// The order ends: the unit stops where it is, with nothing left of that
/// walk. What the player queued with Shift after it comes next.
fn give_up(sim: &mut Simulation, i: usize, intent: &Intent) {
    finish(sim, i);
    let until = sim.ticks + LEFT_ALONE;
    let a = &mut sim.gameplay.actors[i];
    // Neither what it kept nor its queue brings the same order back.
    while a.intent.as_ref() == Some(intent) {
        a.intent = a.queued.pop_front();
        a.automatic = false;
    }
    if a.resume.as_ref() == Some(intent) {
        a.resume = None;
    }
    a.stall = None;
    a.path_cooldown = 0;
    if let Intent::Attack(j) = *intent {
        a.out_of_reach.push((j, until));
    }
}
