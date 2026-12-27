//! The computer players that learn from the player (an addition of this
//! version, in games of one player only). [`Mimic`] watches the player's
//! kingdom and writes down its lesson; each computer player with the
//! default behaviour is a [`Pupil`]: it follows the order of one of the
//! player's earlier games and, some time later, what the player does in this
//! one, trains the fighters the player likes and attacks when, and with as
//! many, as they do. Its script goes on with what is left over, so that it
//! never plays worse than before for having learned.
//!
//! Everything here is read from the simulation, or came with the game's
//! setup: a save, a replay and a repeated game go the same way. Without a
//! `Mimic` nothing of this runs.
use super::rules::{self, Watched, World, bucket};
use super::*;
use crate::study::{Lesson, RAIDS, Raid, STEPS, Step, Study};

/// The fighters a kingdom trains in number: what the player likes of them
/// is copied as proportions, not one by one.
const FIGHTERS: [usize; 15] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 29, 33, 34, 35];
const CHARIOT: usize = 37;
/// This many trained show what the player likes.
const LIKES: u32 = 10;
/// The earlier games together weigh as this many fighters of this one.
const PAST: u32 = 30;
/// How long after the player a pupil does the same, by difficulty.
const REACTION: [u64; 3] = [120_000, 60_000, 30_000];
/// The times of an earlier game, in hundredths, by difficulty.
const PACE: [u64; 3] = [125, 100, 90];
/// Things to copy asked for at once.
const PENDING: usize = 6;
/// Fighters asked for at once, for an army as the player's.
const SQUAD: u32 = 4;
/// The towers a pupil raises where the player has none, and the minutes for
/// each one more.
const TOWERS: (u64, u64) = (1, 6);
/// No outposts before this minute, and no new search for a building's place
/// for this long after one: the next building has its turn.
const OUTPOSTS: u64 = 25;
const SEARCH_AGAIN: u64 = 15_000;
/// With fewer free places than this for its people, a pupil builds a house.
const ROOM: usize = 9;
/// Fewer peasants than this go where the start needs them.
const WORKERS: u32 = 25;
/// This many fighters in another kingdom's home are an attack; without them
/// for this long it is over.
const RAIDERS: u32 = 3;
const RAID_OVER: u64 = 60_000;
/// However late the player attacks, a pupil does not wait longer.
const LATEST_RAID: u64 = 900_000;
/// An attack before this is an early one, copied with fewer forces.
const EARLY_RAID: u64 = 600_000;
/// The least and the most between two attacks, and the largest group asked
/// for.
const GAP: (u64, u64) = (60_000, 240_000);
const GROUP: u32 = 30;

pub fn fighter(kind: u16) -> bool {
    FIGHTERS.contains(&(kind as usize)) || kind as usize == CHARIOT
}
/// The most a pupil copies of a type, 0 for what it does not copy: walls,
/// houses, fields, stores and ships follow the ground, and its own parts
/// see to them.
fn most(lib: &script::Library, kind: u16) -> u16 {
    if lib.category(kind) == 3 {
        return 1;
    }
    match kind as usize {
        class::PEON => 80,
        class::COW => 20,
        // Trader, mage, priest.
        2 => 5,
        class::MAGE | class::PRIEST => 10,
        // Catapults and ballistas.
        19..=21 => 10,
        39..=43 => 8,
        class::CASTLE | class::LUMBER => 1,
        class::BARRACK | class::FARM => 8,
        class::OUTPOST | class::HOUSE | class::STORAGE | class::HARBOR => 0,
        48..=50 | 53 | 55 | 56 | 58..=60 | 65 | 69..=71 => 3,
        class::DUMMY => 10,
        _ => 0,
    }
}

/// What the player has reached of a type, and when.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Goal {
    pub ms: u64,
    pub kind: u16,
    pub count: u16,
}

/// The player watched.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Mimic {
    pub teacher: u8,
    pub study: Study,
    /// The pupils chose their lessons.
    pub begun: bool,
    /// This game's lesson so far, and its steps by type number.
    pub notes: Lesson,
    pub live: Vec<Goal>,
    /// The researches seen, the first ones being the map's.
    pub researched: usize,
    /// The attack going on was last seen then.
    pub raiding: Option<u64>,
    /// A computer player had a hand in the player's kingdom: its game is no
    /// lesson.
    pub helped: bool,
    /// The kingdom watched is a computer's on purpose (`retzar-arena`).
    pub rehearsal: bool,
}
/// What a computer player copies.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Pupil {
    /// The earlier game it follows, in its own civilization's types.
    pub lesson: Vec<Goal>,
    pub next: usize,
    /// The steps of this game it has taken note of.
    pub copied: usize,
    /// How many it wants of each type by now, and since when.
    pub wants: Vec<Goal>,
    /// The fighters of the earlier games, in shares of [`PAST`], and its own
    /// type for each one of the player's.
    pub past: BTreeMap<u16, u32>,
    pub own: BTreeMap<u16, u16>,
    /// What it trains now, by weight.
    pub likes: BTreeMap<u16, u32>,
    /// The fighters of its script it has, whatever their type.
    pub filled: BTreeMap<u16, u16>,
    /// The army of the earlier game, by minutes.
    pub army: Vec<u16>,
    /// The peasants at work in the earlier game, by minutes.
    pub work: Vec<[u16; 4]>,
    /// The player's first attack, the fighters of an attack and the time
    /// between two of them.
    pub first_raid: Option<u64>,
    pub group: u16,
    pub gap: u64,
    /// It has attacked, and does not again before then.
    pub raided: bool,
    pub next_raid: u64,
    /// The buildings a place was looked for in vain, until when.
    pub unplaced: BTreeMap<u16, u64>,
    /// It saves for a house: no new fields meanwhile.
    pub roof: bool,
}

/// The game teaches the computer players of kingdom `teacher`'s player.
pub fn start(sim: &mut Simulation, m: &MissionWorld, study: Study, rehearsal: bool) {
    if m.network || m.campaign || sim.gameplay.ai.players.is_empty() {
        return;
    }
    let teacher = m.player();
    let civilization = m
        .kingdoms
        .get(teacher as usize - 1)
        .map_or(0, |k| k.civilization);
    sim.gameplay.ai.mimic = Some(Box::new(Mimic {
        teacher,
        notes: Lesson {
            game: study.game,
            civilization,
            ..Default::default()
        },
        study,
        rehearsal,
        ..Default::default()
    }));
}
/// This game's lesson as it stands; none when it teaches nothing.
pub fn lesson(sim: &Simulation, m: &MissionWorld) -> Option<Lesson> {
    let mimic = sim.gameplay.ai.mimic.as_ref()?;
    if mimic.helped || m.cheater {
        return None;
    }
    let mut lesson = mimic.notes.clone();
    lesson.ms = sim.ticks * TICK_MS;
    lesson.won = scripting::outcome(&sim.gameplay.script, m, mimic.teacher) == Some(true);
    Some(lesson)
}

/// The types that stand for `kind` in the other civilizations, the most
/// alike first.
fn alike(kind: usize) -> &'static [&'static str] {
    match CLASSES.get(kind).copied().unwrap_or_default() {
        "longbowman" => &["horse_archer", "archer"],
        "horse_archer" => &["longbowman", "archer"],
        "pikeman" => &["maceman", "samurai", "footman"],
        "maceman" => &["samurai", "footman"],
        "footman" => &["samurai", "maceman"],
        "samurai" | "monk" | "ninja" | "jihad_warrior" => &["maceman", "footman"],
        "knight" => &["horse_samurai", "enichar", "heavy_cavalry"],
        "horse_samurai" | "crusader" => &["knight", "enichar", "heavy_cavalry"],
        "heavy_cavalry" | "enichar" => &["knight", "horse_samurai", "chariot"],
        "chariot" => &["heavy_cavalry", "knight"],
        "hcatapult" => &["catapult"],
        "church" | "cathedral" => &["mosque", "shaolinn"],
        "mosque" | "shaolinn" => &["cathedral"],
        _ => &[],
    }
}
/// The type of a civilization's tree for one of the player's.
fn translate(w: &World, names: &BTreeSet<String>, kind: u16) -> Option<u16> {
    let lib = &w.c.ai;
    let name = lib.name(kind)?.to_ascii_lowercase();
    if names.contains(&name) {
        return Some(kind);
    }
    let kind = kind as usize;
    if kind >= CLASSES.len() {
        return None;
    }
    alike(kind)
        .iter()
        .find(|n| names.contains(**n))
        .and_then(|n| lib.kind(n))
}

/// Once a step, before the players look: what is new in the player's
/// kingdom. `born` are the objects that came to it since the step before.
pub(super) fn watch(
    sim: &mut Simulation,
    m: &mut MissionWorld,
    g: &MapGrid,
    lib: &ObjectLibrary,
    c: &Catalog,
    born: &[usize],
) {
    let Some(mut mimic) = sim.gameplay.ai.mimic.take() else {
        return;
    };
    let now = sim.ticks * TICK_MS;
    let k = mimic.teacher;
    if !mimic.begun {
        // The programs are compiled by now.
        mimic.begun = true;
        mimic.researched = researches(m, k).len();
        let study = std::mem::take(&mut mimic.study);
        let mut w = World {
            sim,
            m,
            g,
            lib,
            c,
            cells: None,
        };
        enrol(&mut w, &study.lessons, k);
        // What the map gives is where the count starts.
        note_counts(w.sim, w.m, c, &mut mimic, 0);
    } else {
        for &i in born {
            let kind = m.objects[i].class as u16;
            if fighter(kind)
                && let Some(name) = c.ai.name(kind)
            {
                *mimic.notes.fighters.entry(name.to_owned()).or_default() += 1;
            }
        }
        if sim.ticks % 20 == 0 {
            mimic.helped |= !mimic.rehearsal && controls(sim, k);
            note_counts(sim, m, c, &mut mimic, now);
            note_researches(m, c, &mut mimic, now);
            note_raids(sim, &mut mimic, now);
        }
    }
    sim.gameplay.ai.mimic = Some(mimic);
}

fn push(mimic: &mut Mimic, name: &str, goal: Goal) {
    if mimic.live.len() < STEPS {
        mimic.live.push(goal);
        mimic.notes.steps.push(Step {
            ms: goal.ms,
            kind: name.to_owned(),
            count: goal.count,
        });
    }
}
fn note_counts(sim: &Simulation, m: &MissionWorld, c: &Catalog, mimic: &mut Mimic, now: u64) {
    let mut counts: BTreeMap<u16, u16> = BTreeMap::new();
    let mut army = 0u16;
    for o in &m.objects {
        if o.owner == mimic.teacher && rules::counted(o) {
            *counts.entry(o.class as u16).or_default() += 1;
            army += u16::from(fighter(o.class as u16));
        }
    }
    for (kind, count) in counts {
        if fighter(kind) || most(&c.ai, kind) == 0 {
            continue;
        }
        let before = (mimic.live.iter().rev())
            .find(|g| g.kind == kind)
            .map_or(0, |g| g.count);
        if count > before
            && let Some(name) = c.ai.name(kind)
        {
            push(
                mimic,
                name,
                Goal {
                    ms: now,
                    kind,
                    count,
                },
            );
        }
    }
    let minute = (now / 60_000) as usize;
    if sim.ticks % 1200 == 0 && mimic.notes.army.len() < minute && minute < STEPS {
        let work = at_work(sim, m, mimic.teacher);
        mimic.notes.army.resize(minute, army);
        mimic.notes.work.resize(minute, work);
    }
}
/// The peasants of a kingdom at work on gold, stone, food and wood.
fn at_work(sim: &Simulation, m: &MissionWorld, k: u8) -> [u16; 4] {
    let mut work = [0; 4];
    for (o, a) in m.objects.iter().zip(&sim.gameplay.actors) {
        if o.owner != k || o.class != class::PEON || !rules::counted(o) {
            continue;
        }
        let r = match &a.intent {
            Some(Intent::Chop(_)) => 3,
            Some(Intent::Harvest(j)) => match m.objects.get(*j).map(|x| x.class) {
                Some(class::RES_GOLD) => 0,
                Some(class::RES_STONE) => 1,
                Some(class::FIELD | class::COW | class::FISHPATCH) => 2,
                _ => continue,
            },
            _ => continue,
        };
        work[r] += 1;
    }
    work
}
fn note_researches(m: &MissionWorld, c: &Catalog, mimic: &mut Mimic, now: u64) {
    let done = researches(m, mimic.teacher);
    let before = std::mem::replace(&mut mimic.researched, done.len()).min(done.len());
    for name in &done[before..] {
        if let Some(kind) = c.ai.kind(name)
            && c.ai.category(kind) == 3
        {
            push(
                mimic,
                &name.to_ascii_lowercase(),
                Goal {
                    ms: now,
                    kind,
                    count: 1,
                },
            );
        }
    }
}
fn note_raids(sim: &Simulation, mimic: &mut Mimic, now: u64) {
    let Some(mgr) = sim.gameplay.ai.manager.as_ref() else {
        return;
    };
    let k = mimic.teacher;
    let size = (0..mgr.places.len())
        .filter_map(|slot| mgr.place(slot))
        .filter(|p| p.kind == places::kind::HOME)
        .filter(|p| sim.gameplay.ai.players.contains_key(&(p.param as u8)) && p.param != k as u32)
        .map(|p| p.present[k as usize].count(places::mask::MILITARY))
        .max()
        .unwrap_or(0);
    if size >= RAIDERS {
        let size = size.min(u16::MAX as u32) as u16;
        let raids = &mut mimic.notes.raids;
        if mimic.raiding.is_none() && raids.len() < RAIDS {
            raids.push(Raid { ms: now, size });
        } else if let Some(raid) = raids.last_mut() {
            raid.size = raid.size.max(size);
        }
        mimic.raiding = Some(now);
    } else if mimic.raiding.is_some_and(|t| now >= t + RAID_OVER) {
        mimic.raiding = None;
    }
}

/// The computer players of the default behaviour become pupils: each takes
/// an earlier game, rather one of its civilization, won, recent, and that no
/// other follows.
fn enrol(w: &mut World, lessons: &[Lesson], teacher: u8) {
    let mut taken = vec![false; lessons.len()];
    let kingdoms: Vec<u8> = (w.sim.gameplay.ai.players.iter())
        .filter(|(k, p)| **k != teacher && p.script.is_empty())
        .map(|(&k, _)| k)
        .collect();
    for k in kingdoms {
        let Some(mut p) = w.sim.gameplay.ai.players.get_mut(&k).map(std::mem::take) else {
            continue;
        };
        let names = tree::names(w.c, w.lib, p.civilization);
        let mut pupil = Pupil::default();
        let weights: Vec<i32> = (lessons.iter().enumerate())
            .map(|(i, l)| {
                let civ = if l.civilization == p.civilization {
                    4
                } else {
                    1
                };
                let won = if l.won { 2 } else { 1 };
                let new = if taken[i] { 1 } else { 10 };
                civ * won * new * (i as i32 + 1)
            })
            .collect();
        let total: i32 = weights.iter().sum();
        if total > 0 {
            let mut roll = w.sim.gameplay.game_rng.range(0, total - 1);
            let at = weights
                .iter()
                .position(|n| {
                    roll -= n;
                    roll < 0
                })
                .unwrap_or(0);
            taken[at] = true;
            pupil.follow(w, &names, &lessons[at]);
            pupil.remember(w, &names, lessons);
            take_paths(&mut p, &pupil.lesson);
        }
        p.pupil = Some(Box::new(pupil));
        if let Some(slot) = w.sim.gameplay.ai.players.get_mut(&k) {
            *slot = p;
        }
    }
    if !lessons.is_empty()
        && w.sim
            .gameplay
            .ai
            .players
            .values()
            .any(|p| p.pupil.is_some())
    {
        let line = crate::lang::fill(
            "Il rivale ha studiato le tue partite: {}",
            &[&lessons.len()],
        );
        w.sim.gameplay.script.outbox.push(Show::Line(line));
    }
}
/// The default script draws the two paths it takes (war, magic, religion or
/// trade): a pupil takes the player's.
fn take_paths(p: &mut Player, lesson: &[Goal]) {
    let mut paths: Vec<&str> = Vec::new();
    for g in lesson {
        let path = match g.kind as usize {
            class::ACADEMY => "WAR",
            class::MAGETOWER => "MAGIC",
            class::CATHEDRAL | 70 | 71 => "RELIGION",
            65 => "TRADE",
            _ => continue,
        };
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    let Some(program) = p.program.as_mut() else {
        return;
    };
    for (n, path) in paths.iter().take(2).enumerate() {
        let first = format!("PATH{}", n + 1);
        let both = [format!("{first}_{path}"), first];
        if both
            .iter()
            .all(|t| program.triggers.iter().any(|x| x.name == *t))
        {
            for t in &mut program.triggers {
                t.on |= both.contains(&t.name);
            }
        }
    }
}

impl Pupil {
    /// The earlier game whose order it follows.
    fn follow(&mut self, w: &World, names: &BTreeSet<String>, l: &Lesson) {
        let lib = &w.c.ai;
        self.lesson = (l.steps.iter())
            .filter_map(|s| {
                let kind = translate(w, names, lib.kind(&s.kind)?)?;
                Some(Goal {
                    ms: s.ms,
                    kind,
                    count: s.count,
                })
            })
            .collect();
        self.army.clone_from(&l.army);
        self.work.clone_from(&l.work);
        self.first_raid = l.raids.first().map(|r| r.ms);
        let raids = l.raids.len() as u64;
        if raids > 0 {
            self.group = (l.raids.iter().map(|r| r.size as u64).sum::<u64>() / raids) as u16;
        }
        if raids > 1 {
            let span = l.raids[l.raids.len() - 1].ms - l.raids[0].ms;
            self.gap = (span / (raids - 1)).clamp(GAP.0, GAP.1);
        }
    }
    /// The fighters of all the games, the recent ones weighing more.
    fn remember(&mut self, w: &World, names: &BTreeSet<String>, lessons: &[Lesson]) {
        let mut sums: BTreeMap<u16, u64> = BTreeMap::new();
        for (i, l) in lessons.iter().enumerate() {
            let all: u64 = l.fighters.values().map(|&n| n as u64).sum();
            if all < LIKES as u64 {
                continue;
            }
            for (name, &n) in &l.fighters {
                let Some(kind) = (w.c.ai.kind(name)).and_then(|kind| translate(w, names, kind))
                else {
                    continue;
                };
                *sums.entry(kind).or_default() += (i as u64 + 1) * 1000 * n as u64 / all;
            }
        }
        let all: u64 = sums.values().sum::<u64>().max(1);
        self.past = (sums.into_iter())
            .map(|(kind, n)| (kind, (n * PAST as u64 * 100 / all) as u32))
            .collect();
    }
    /// It wants `count` of a type since `ms`: only more than it did.
    fn want(&mut self, lib: &script::Library, kind: u16, count: u16, ms: u64) {
        let count = count.min(most(lib, kind));
        let before = (self.wants.iter().rev())
            .find(|x| x.kind == kind)
            .map_or(0, |x| x.count);
        if count > before {
            self.wants.push(Goal { ms, kind, count });
        }
    }
    /// The most it wants of a type.
    fn wanted(&self, kind: usize) -> u16 {
        (self.wants.iter().rev())
            .find(|x| x.kind as usize == kind)
            .map_or(0, |x| x.count)
    }
    /// Takes note of what is due by `now`.
    fn update(&mut self, w: &World, civ: u8, now: u64) {
        let d = w.m.game_rules.difficulty.min(2);
        let lib = &w.c.ai;
        while let Some(&g) = self.lesson.get(self.next)
            && g.ms * PACE[d] / 100 <= now
        {
            self.next += 1;
            self.want(lib, g.kind, g.count, now);
        }
        let Some(mimic) = w.sim.gameplay.ai.mimic.as_ref() else {
            return;
        };
        let mut names = None;
        let mut own = |table: &mut BTreeMap<u16, u16>, kind: u16| {
            *table.entry(kind).or_insert_with(|| {
                let names = names.get_or_insert_with(|| tree::names(w.c, w.lib, civ));
                translate(w, names, kind).unwrap_or(0)
            })
        };
        while let Some(&g) = mimic.live.get(self.copied)
            && g.ms + REACTION[d] <= now
        {
            self.copied += 1;
            let kind = own(&mut self.own, g.kind);
            self.want(lib, kind, g.count, now);
        }
        self.likes.clone_from(&self.past);
        for (name, &n) in &mimic.notes.fighters {
            if let Some(kind) = lib.kind(name) {
                let kind = own(&mut self.own, kind);
                if kind != 0 {
                    *self.likes.entry(kind).or_default() += n * 100;
                }
            }
        }
        if self.likes.values().sum::<u32>() < LIKES * 100 {
            self.likes.clear();
        }
        if !mimic.notes.raids.is_empty() {
            let raids = &mimic.notes.raids;
            let largest = raids.iter().map(|r| r.size).max().unwrap_or(0);
            self.group = if self.group == 0 {
                largest
            } else {
                self.group.min(largest.max(self.group / 2))
            };
            // Attacked before the time it knew: it answers.
            let seen = raids[0].ms + REACTION[d];
            self.first_raid = Some(self.first_raid.map_or(seen, |t| t.min(seen)));
        }
    }
    /// The player's army a pupil measures itself with.
    fn army(&self, w: &World, now: u64) -> u32 {
        let d = w.m.game_rules.difficulty.min(2);
        let at = |list: &[u16], ms: u64| {
            let minute = (ms / 60_000) as usize;
            minute
                .checked_sub(1)
                .and_then(|i| list.get(i).or(list.last()))
                .map_or(0, |&n| n as u32)
        };
        let live = (w.sim.gameplay.ai.mimic.as_ref())
            .map_or(0, |x| at(&x.notes.army, now.saturating_sub(REACTION[d])));
        at(&self.army, now * 100 / PACE[d]).max(live)
    }
}

/// The fighters kingdom `k` has or trains, by type.
fn fighters(w: &World, k: u8) -> BTreeMap<u16, u32> {
    let mut out: BTreeMap<u16, u32> = BTreeMap::new();
    for (o, a) in w.m.objects.iter().zip(&w.sim.gameplay.actors) {
        if o.owner != k || !rules::counted(o) {
            continue;
        }
        if fighter(o.class as u16) {
            *out.entry(o.class as u16).or_default() += 1;
        }
        for j in &a.jobs {
            if let JobKind::Train(kind) = j.kind
                && fighter(kind as u16)
            {
                *out.entry(kind as u16).or_default() += 1;
            }
        }
    }
    out
}

/// How a pupil goes through its Build phase.
pub(super) struct Turn {
    /// The price of a house it saves for: nothing else may eat into it.
    pub hold: [i32; 4],
    have: BTreeMap<u16, u32>,
    total: u32,
    /// The buildings kept for a research, or a unit, the player had before
    /// whatever else they train: it can be paid as soon as one is free.
    kept: BTreeSet<usize>,
    /// The fighters its script has asked for so far, by type and in all.
    asked: BTreeMap<u16, u32>,
    sum: u32,
}
impl Turn {
    /// Whether what makes `kind` is kept for something else.
    pub fn busy(&self, w: &World, p: &Player, kind: u16) -> bool {
        !self.kept.is_empty()
            && tree::producer(w.c, w.lib, p.civilization, kind as usize)
                .is_some_and(|x| self.kept.contains(&x))
    }
    /// A price with what must be left after it.
    pub fn over(&self, cost: [i32; 4]) -> [i32; 4] {
        std::array::from_fn(|r| {
            if cost[r] == 0 {
                0
            } else {
                cost[r].saturating_add(self.hold[r])
            }
        })
    }
}

/// The start of a pupil's Build phase, before its script: what the player
/// had by now, in the order they had it. `None` when it laid a building,
/// which ends the phase.
pub(super) fn copy(w: &mut World, p: &mut Player, k: u8) -> Option<Turn> {
    let mut pupil = p.pupil.take()?;
    let now = w.sim.ticks * TICK_MS;
    pupil.update(w, p.civilization, now);
    let have = fighters(w, k);
    let mut turn = Turn {
        hold: [0; 4],
        total: have.values().sum(),
        have,
        kept: BTreeSet::new(),
        asked: BTreeMap::new(),
        sum: 0,
    };
    // Of each type, the first it is short of.
    let mut wants: Vec<Goal> = Vec::new();
    let mut seen: BTreeMap<u16, u32> = BTreeMap::new();
    for &g in &pupil.wants {
        let made = *seen
            .entry(g.kind)
            .or_insert_with(|| rules::count_of(w, p, k, g.kind));
        if g.count as u32 > made && wants.iter().all(|x| x.kind != g.kind) {
            wants.push(g);
        }
    }
    let army = pupil.army(w, now).min(rules::limit(w.m, w.lib, k) / 2);
    p.pupil = Some(pupil);
    // A roof first: whoever copies without houses soon trains nobody.
    let (living, room) = crate::gameplay::population(w.m, w.lib, k);
    let roofs = class::HOUSE as u16;
    let mut roof = false;
    let full = living + ROOM >= room && room < rules::limit(w.m, w.lib, k) as usize;
    if full && rules::record(w.sim, w.m, &w.c.ai, k, roofs).1 == 0 {
        let one = rules::cost(w, p, roofs);
        if p.search.is_none()
            && rules::affordable(w, p, one, bucket::WORKERS, 1, false)
            && rules::execute(w, p, k, roofs, u32::MAX)
        {
            return None;
        }
        rules::book(p, bucket::WORKERS, one, 1);
        turn.hold = one;
        roof = true;
    }
    if let Some(x) = p.pupil.as_mut() {
        x.roof = roof;
    }
    let mut pending = 0;
    for Goal { kind, count, .. } in wants {
        let building = w.c.ai.category(kind) == 2;
        let later = |x: &Pupil| x.unplaced.get(&kind).is_some_and(|&t| now < t);
        if building && (p.search.is_some() || p.pupil.as_deref().is_some_and(later))
            || turn.busy(w, p, kind)
            || rules::left_out(w, k, kind)
            || rules::siege_full(w, k, kind)
            || !rules::available(w, p, kind)
        {
            continue;
        }
        let one = rules::cost(w, p, kind);
        let part = if kind as usize == class::PEON {
            bucket::WORKERS
        } else {
            bucket::SCRIPT
        };
        rules::book(p, part, one, 1);
        let first = matches!(kind as usize, class::CASTLE | class::LUMBER);
        if rules::affordable(w, p, turn.over(one), part, 1, first) {
            if rules::execute(w, p, k, kind, count as u32) {
                if building {
                    return None;
                }
            } else if building {
                if let Some(x) = p.pupil.as_mut() {
                    x.unplaced.insert(kind, now + SEARCH_AGAIN);
                }
            } else if w.c.ai.category(kind) == 3 {
                turn.kept
                    .extend(tree::producer(w.c, w.lib, p.civilization, kind as usize));
            }
        }
        pending += 1;
        if pending >= PENDING {
            break;
        }
    }
    // An army as the player's, whatever its script thinks of it.
    for _ in turn.total..army.min(turn.total + SQUAD) {
        recruit(w, p, k, &mut turn);
    }
    Some(turn)
}

/// Trains the fighter the pupil has fewest of for what the player likes;
/// whether it did. `None` when none of them can be trained yet.
fn recruit(w: &mut World, p: &mut Player, k: u8, turn: &mut Turn) -> Option<bool> {
    let likes = p.pupil.as_ref()?.likes.clone();
    let mut best: Option<(i64, u16)> = None;
    let open: Vec<(u16, u32)> = (likes.into_iter())
        .filter(|&(kind, n)| n > 0 && !rules::left_out(w, k, kind) && rules::available(w, p, kind))
        .collect();
    let all: i64 = open.iter().map(|x| x.1 as i64).sum();
    for (kind, n) in open {
        let have = turn.have.get(&kind).copied().unwrap_or(0) as i64;
        let short = n as i64 * (turn.total as i64 + 1) - have * all;
        if best.is_none_or(|(s, _)| short > s) {
            best = Some((short, kind));
        }
    }
    let (_, kind) = best?;
    let one = rules::cost(w, p, kind);
    rules::book(p, bucket::SCRIPT, one, 1);
    let done = rules::affordable(w, p, turn.over(one), bucket::SCRIPT, 1, false)
        && rules::execute(w, p, k, kind, u32::MAX);
    if done {
        *turn.have.entry(kind).or_default() += 1;
        turn.total += 1;
    }
    Some(done)
}

/// A goal of the script for fighters: the pupil takes its number and trains
/// the ones the player likes. Whether the goal is met; `None` leaves it to
/// the script, when it does not know what the player likes or cannot train
/// any of it yet.
pub(super) fn muster(
    w: &mut World,
    p: &mut Player,
    k: u8,
    kind: u16,
    want: u32,
    turn: &mut Turn,
) -> Option<bool> {
    if p.pupil.as_ref().is_none_or(|x| x.likes.is_empty()) {
        return None;
    }
    let asked = turn.asked.entry(kind).or_default();
    let more = want.saturating_sub(*asked);
    *asked += more;
    turn.sum += more;
    let before = turn.sum - more;
    // As many of them as there are fighters past the goals before.
    let filled = (*asked).min((*asked - more) + turn.total.saturating_sub(before));
    let filled = filled.min(u16::MAX as u32) as u16;
    let slot = p.pupil.as_mut()?.filled.entry(kind).or_default();
    if *slot != filled {
        *slot = filled;
        p.touch(Watched::Type(kind));
    }
    if turn.total >= turn.sum {
        return Some(true);
    }
    recruit(w, p, k, turn)
}

/// What a pupil counts of a type of fighters: those that fill its script's
/// goal, whatever their type, if more.
pub(super) fn counted(p: &Player, kind: u16, made: u32) -> u32 {
    match &p.pupil {
        Some(x) if fighter(kind) && !x.likes.is_empty() => {
            made.max(x.filled.get(&kind).copied().unwrap_or(0) as u32)
        }
        _ => made,
    }
}

impl Player {
    /// A pupil that saves for a house lays no field.
    pub(super) fn saves_for_roof(&self) -> bool {
        self.pupil.as_ref().is_some_and(|x| x.roof)
    }
    /// A pupil with a lesson does not raise more towers, nor outposts, than
    /// the player does, but for a few that come with time.
    pub(super) fn fortified(&self, w: &World, kind: usize) -> bool {
        let Some(x) = self.pupil.as_ref().filter(|x| !x.lesson.is_empty()) else {
            return false;
        };
        let minutes = w.sim.ticks * TICK_MS / 60_000;
        match kind {
            class::OUTPOST => minutes < OUTPOSTS,
            class::TOWER_WOOD => {
                let wanted: u64 = (39..=43).map(|t| x.wanted(t) as u64).sum();
                self.lists.towers.len() as u64 >= wanted + TOWERS.0 + minutes / TOWERS.1
            }
            _ => false,
        }
    }
    /// A pupil's peasants at work: half as its needs ask, half as the
    /// player had them at this time.
    pub(super) fn share_work(&mut self, w: &World) {
        let Some(x) = &self.pupil else {
            return;
        };
        let d = w.m.game_rules.difficulty.min(2);
        let minute = (w.sim.ticks * TICK_MS * 100 / PACE[d] / 60_000) as usize;
        let Some(work) = x.work.get(minute).or(x.work.last()) else {
            return;
        };
        let work: [u32; 4] =
            std::array::from_fn(|r| if self.blocked[r] { 0 } else { work[r] as u32 });
        let (all, total) = (
            work.iter().sum::<u32>(),
            self.wanted.iter().map(|&n| n as u32).sum::<u32>(),
        );
        if all == 0 || x.roof || total < WORKERS {
            return;
        }
        let mut left = total;
        for r in 0..3 {
            let n = (self.wanted[r] as u32 + work[r] * total / all) / 2;
            self.wanted[r] = n.min(left) as u16;
            left -= n.min(left);
        }
        self.wanted[3] = left as u16;
    }
    /// Whether a pupil keeps its fighters from another kingdom's home for
    /// now: the player has not attacked yet by this time, or not again.
    pub(super) fn waits(&self, w: &World, now: u64) -> bool {
        let Some(x) = &self.pupil else {
            return false;
        };
        let d = w.m.game_rules.difficulty.min(2);
        now < x.next_raid
            || x.first_raid
                .is_some_and(|t| now < (t * PACE[d] / 100).min(LATEST_RAID))
    }
    /// A pupil whose player attacks early dares with half the forces the
    /// first time.
    pub(super) fn dares(&self) -> bool {
        (self.pupil.as_ref())
            .is_some_and(|x| !x.raided && x.first_raid.is_some_and(|t| t < EARLY_RAID))
    }
    /// The fighters a pupil attacks with: as many as the player does, or
    /// most of those it has.
    pub(super) fn raiders(&self) -> usize {
        let army = self.lists.army.len() * 3 / 5;
        (self.pupil.as_ref()).map_or(0, |x| (x.group as usize).min(GROUP as usize).min(army))
    }
    pub(super) fn attacked(&mut self, now: u64) {
        if let Some(x) = &mut self.pupil {
            x.raided = true;
            x.next_raid = now + x.gap;
        }
    }
}

#[cfg(test)]
#[path = "mimic_tests.rs"]
mod tests;
