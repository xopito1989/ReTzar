//! The ranking of the online mode: one ladder for the games of one against
//! one and one for those of two teams, with the points of an ELO system, and
//! what each player did in them.
//!
//! - The lobby says which games count ([`contest`]) and tells the relay who
//!   plays them.
//! - Every game sends the relay what it sees of the end ([`Report`]). The
//!   simulation is the same everywhere, so they agree; the relay also knows
//!   who left before the end ([`Judge`]).
//! - The lobby keeps the results ([`Board`]), a line of a file for each: the
//!   points are worked out again from them whenever it starts.
//!
//! A player is known by a key made the first time and kept on their computer
//! ([`own_key`]), not by the name: only its digest is ever shown.
use super::{RoomGame, RoomMap, Seat, Who};
use crate::gameplay::tally::Tally;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// The points of who has not played yet.
pub const FIRST_POINTS: i32 = 1200;
/// The most points a game moves; between equals, half of them.
const STAKE: f64 = 32.;
/// Shorter games do not count: a wrong map, somebody who had to go.
pub const SHORTEST_MS: u64 = 120_000;
/// Who loses the link counts as gone after as long as the others wait.
const ABSENCE: Duration = Duration::from_secs(60);
/// The rows of a ladder a player gets.
pub const ROWS: usize = 500;
/// The games a player's page lists.
pub const LATEST: usize = 10;
/// The names kept of a player.
const NAMES: usize = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ladder {
    #[default]
    Duel,
    Team,
}
impl Ladder {
    pub const ALL: [Self; 2] = [Self::Duel, Self::Team];
    pub fn index(self) -> usize {
        self as usize
    }
    /// Its name, in Italian for [`crate::lang::tr`].
    pub fn name(self) -> &'static str {
        match self {
            Self::Duel => "1 contro 1",
            Self::Team => "A squadre",
        }
    }
}

/// Whether the game of a room counts, for its players to know.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rated {
    Counts(Ladder),
    /// Why it does not, in Italian for [`crate::lang::tr`].
    No(String),
}

/// A player of a game that counts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entrant {
    /// The number in the room.
    pub id: u32,
    pub account: String,
    pub name: String,
    pub team: u8,
    /// Its kingdom, 1–8.
    pub kingdom: u8,
}
/// A game that counts: two sides, by [`Entrant::team`] (0 and 1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contest {
    pub ladder: Ladder,
    pub players: Vec<Entrant>,
}

/// The two sides of a room's game, by place, when it counts. `known` tells
/// whether a player has a key, and which account it is.
pub fn sides(
    game: &RoomGame,
    places: &[Seat],
    known: impl Fn(u32) -> Option<String>,
) -> Result<(Ladder, Vec<(u32, u8)>), &'static str> {
    if !matches!(game.map, RoomMap::Random { .. }) {
        return Err("solo le mappe casuali");
    }
    if places.iter().any(|s| s.who == Who::Computer) {
        return Err("gioca il computer");
    }
    let players: Vec<(u32, u8)> = places
        .iter()
        .filter_map(|s| match s.who {
            Who::Player(id) => Some((id, s.team)),
            _ => None,
        })
        .collect();
    let mut accounts = Vec::new();
    for &(id, _) in &players {
        let account = known(id).ok_or("un giocatore non ha una chiave")?;
        if accounts.contains(&account) {
            return Err("lo stesso giocatore due volte");
        }
        accounts.push(account);
    }
    match players[..] {
        [] | [_] => Err("mancano giocatori"),
        [(a, x), (b, y)] if x == 0 || x != y => Ok((Ladder::Duel, vec![(a, 0), (b, 1)])),
        [_, _] => Err("tutti nella stessa squadra"),
        _ => {
            let first = players[0].1;
            let sides: Vec<(u32, u8)> = players
                .iter()
                .map(|&(id, team)| (id, u8::from(team != first)))
                .collect();
            let other = players.iter().map(|p| p.1).find(|&t| t != first);
            let two = players
                .iter()
                .all(|p| p.1 != 0 && (p.1 == first || Some(p.1) == other));
            let here = sides.iter().filter(|s| s.1 == 0).count();
            if two && 2 * here == players.len() {
                Ok((Ladder::Team, sides))
            } else {
                Err("servono due squadre uguali")
            }
        }
    }
}

/// The contest of a room's game as it starts; `kingdoms` are the players'.
pub fn contest(
    game: &RoomGame,
    places: &[Seat],
    kingdoms: &[(u32, u8)],
    known: impl Fn(u32) -> Option<(String, String)>,
) -> Option<Contest> {
    let (ladder, sides) = sides(game, places, |id| known(id).map(|k| k.0)).ok()?;
    let players = sides
        .into_iter()
        .map(|(id, team)| {
            let (account, name) = known(id)?;
            let kingdom = kingdoms.iter().find(|k| k.0 == id)?.1;
            (1..=8).contains(&kingdom).then_some(Entrant {
                id,
                account,
                name,
                team,
                kingdom,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Contest { ladder, players })
}

/// What a player's game sees of a game that counts: sent whenever a kingdom
/// wins or loses, now and then, and by who leaves.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    /// Game time.
    pub ms: u64,
    /// Somebody used the cheats.
    pub cheats: bool,
    pub rows: Vec<ReportRow>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportRow {
    pub kingdom: u8,
    pub won: Option<bool>,
    /// 1 European, 2 Arab, 3 Asian.
    pub race: u8,
    pub tally: Tally,
}

/// A game that counted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outcome {
    pub session: String,
    pub ladder: Ladder,
    /// Seconds since 1970.
    pub at: u64,
    pub ms: u64,
    pub players: Vec<Played>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Played {
    pub account: String,
    pub name: String,
    pub won: bool,
    pub race: u8,
    pub tally: Tally,
}

/// How a game that counts ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Not yet.
    Open,
    /// It does not count after all; why, in Italian.
    Void(&'static str),
    Won(u8),
}

#[derive(Clone, Copy)]
struct Gone {
    at: Instant,
    /// It said so; otherwise its link broke, and it may come back.
    left: bool,
}
/// The relay's judge of one game.
pub struct Judge {
    contest: Contest,
    reports: BTreeMap<u32, Report>,
    gone: BTreeMap<u32, Gone>,
    /// Who has not come into the game yet.
    missing: Vec<u32>,
}
impl Judge {
    pub fn new(contest: Contest) -> Self {
        Self {
            missing: contest.players.iter().map(|p| p.id).collect(),
            contest,
            reports: BTreeMap::new(),
            gone: BTreeMap::new(),
        }
    }
    fn plays(&self, id: u32) -> bool {
        self.contest.players.iter().any(|p| p.id == id)
    }
    pub fn report(&mut self, id: u32, mut report: Report) {
        if self.plays(id) && report.rows.len() <= super::MAX_PLAYERS {
            // No real game is longer.
            report.ms = report.ms.min(24 * 3_600_000);
            self.reports.insert(id, report);
        }
    }
    pub fn left(&mut self, id: u32, at: Instant) {
        if self.plays(id) {
            self.gone.insert(id, Gone { at, left: true });
        }
    }
    pub fn lost(&mut self, id: u32, at: Instant) {
        if self.plays(id) && !self.gone.contains_key(&id) {
            self.gone.insert(id, Gone { at, left: false });
        }
    }
    pub fn back(&mut self, id: u32) {
        self.gone.remove(&id);
        self.missing.retain(|&m| m != id);
    }

    /// Who won, for one game: a side with a winner, or the one whose rival
    /// lost all its kingdoms.
    fn opinion(&self, report: &Report) -> Option<Verdict> {
        let side = |team: u8| {
            let ends: Vec<Option<bool>> = self
                .contest
                .players
                .iter()
                .filter(|p| p.team == team)
                .map(|p| {
                    let row = report.rows.iter().find(|r| r.kingdom == p.kingdom);
                    row.and_then(|r| r.won)
                })
                .collect();
            if ends.contains(&Some(true)) {
                Some(true)
            } else if ends.iter().all(|e| *e == Some(false)) {
                Some(false)
            } else {
                None
            }
        };
        match (side(0), side(1)) {
            (None, None) => None,
            (Some(a), Some(b)) if a == b => Some(Verdict::Void("nessuno ha vinto da solo")),
            (Some(true), _) | (_, Some(false)) => Some(Verdict::Won(0)),
            _ => Some(Verdict::Won(1)),
        }
    }
    fn votes(&self) -> Vec<(Verdict, usize)> {
        let mut votes: Vec<(Verdict, usize)> = Vec::new();
        for v in self.reports.values().filter_map(|r| self.opinion(r)) {
            match votes.iter_mut().find(|x| x.0 == v) {
                Some(x) => x.1 += 1,
                None => votes.push((v, 1)),
            }
        }
        votes.sort_by_key(|v| std::cmp::Reverse(v.1));
        votes
    }
    /// When the last player of a side went away, and whether for good.
    fn out(&self, team: u8) -> Option<Gone> {
        let mut last: Option<Gone> = None;
        let mut left = true;
        for p in self.contest.players.iter().filter(|p| p.team == team) {
            let g = self.gone.get(&p.id)?;
            left &= g.left;
            if last.is_none_or(|l| g.at > l.at) {
                last = Some(*g);
            }
        }
        last.map(|g| Gone { left, ..g })
    }
    fn ms(&self) -> u64 {
        self.reports.values().map(|r| r.ms).max().unwrap_or(0)
    }

    /// How the game ended; `over` once nobody will come back to it.
    pub fn verdict(&self, over: bool) -> Verdict {
        let verdict = self.decision(over);
        if !matches!(verdict, Verdict::Won(_)) {
            return verdict;
        }
        if !self.missing.is_empty() {
            return Verdict::Void("un giocatore non è mai entrato");
        }
        if self.ms() < SHORTEST_MS {
            return Verdict::Void("è durata meno di due minuti");
        }
        let cheats = self.reports.values().filter(|r| r.cheats).count();
        if 2 * cheats > self.reports.len() {
            return Verdict::Void("si sono usati i trucchi");
        }
        verdict
    }
    fn decision(&self, over: bool) -> Verdict {
        let votes = self.votes();
        if let Some((first, n)) = votes.first() {
            // Who still plays may not have got there yet.
            let waiting = self.contest.players.iter().any(|p| {
                !self.gone.contains_key(&p.id)
                    && !self.missing.contains(&p.id)
                    && self
                        .reports
                        .get(&p.id)
                        .is_none_or(|r| self.opinion(r).is_none())
            });
            if waiting && !over {
                return Verdict::Open;
            }
            return if votes.get(1).is_some_and(|v| v.1 == *n) {
                Verdict::Void("i giocatori non vedono lo stesso risultato")
            } else {
                first.clone()
            };
        }
        // Nobody had won: who goes away first gives the game up.
        match (self.out(0), self.out(1)) {
            (None, None) => Verdict::Open,
            (Some(g), None) if g.left => Verdict::Won(1),
            (None, Some(g)) if g.left => Verdict::Won(0),
            (Some(_), None) | (None, Some(_)) => Verdict::Open,
            (Some(a), Some(b)) => {
                let (first, last, winner) = if a.at <= b.at { (a, b, 1) } else { (b, a, 0) };
                if first.left {
                    Verdict::Won(winner)
                } else if !last.left && !over {
                    Verdict::Open
                } else if last.at.duration_since(first.at) >= ABSENCE {
                    Verdict::Won(winner)
                } else {
                    Verdict::Void("si è persa la connessione di tutti")
                }
            }
        }
    }

    /// The game won by side `team`.
    pub fn outcome(&self, session: &str, team: u8) -> Outcome {
        // The figures of the game that went furthest, of those that agree.
        let report = self
            .reports
            .values()
            .filter(|r| self.opinion(r).is_none_or(|v| v == Verdict::Won(team)))
            .max_by_key(|r| (self.opinion(r).is_some(), r.ms));
        let players = self
            .contest
            .players
            .iter()
            .map(|p| {
                let row = report.and_then(|r| r.rows.iter().find(|r| r.kingdom == p.kingdom));
                Played {
                    account: p.account.clone(),
                    name: p.name.clone(),
                    won: p.team == team,
                    race: row.map_or(0, |r| r.race),
                    tally: row.map(|r| r.tally).unwrap_or_default(),
                }
            })
            .collect();
        Outcome {
            session: session.into(),
            ladder: self.contest.ladder,
            at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            ms: report.map_or(0, |r| r.ms),
            players,
        }
    }
}

/// The points a win takes from the losers, by the points of both sides.
pub fn stake(winner: f64, loser: f64) -> i32 {
    let expected = 1. / (1. + 10f64.powf((loser - winner) / 400.));
    ((STAKE * (1. - expected)).round() as i32).max(1)
}

/// A row of a ladder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankRow {
    /// What asks for the player's page.
    pub player: String,
    pub name: String,
    pub place: usize,
    pub points: i32,
    pub won: u32,
    pub lost: u32,
}
/// A ladder, as far as [`ROWS`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ranking {
    pub ladder: Ladder,
    /// The players it has.
    pub total: usize,
    pub rows: Vec<RankRow>,
    /// The row of who asked.
    pub own: Option<RankRow>,
}

/// What a player did with a civilization.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RaceTotals {
    pub ms: u64,
    pub units_killed: u64,
    pub units_lost: u64,
    /// Gold, stone, food and wood.
    pub gathered: [u64; 4],
    pub gold_traded: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Standing {
    /// Its place in the ladder, once it played.
    pub place: Option<usize>,
    pub points: i32,
    /// The most points it ever had.
    pub best: i32,
    pub won: u32,
    pub lost: u32,
    /// Won and lost by civilization: European, Arab, Asian.
    pub races: [[u32; 2]; 3],
}
impl Default for Standing {
    fn default() -> Self {
        Self {
            place: None,
            points: FIRST_POINTS,
            best: FIRST_POINTS,
            won: 0,
            lost: 0,
            races: Default::default(),
        }
    }
}
/// A game of a player's page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PastGame {
    pub ladder: Ladder,
    pub at: u64,
    pub ms: u64,
    pub race: u8,
    pub won: bool,
    /// The points it gave or took.
    pub change: i32,
    pub mates: Vec<String>,
    pub rivals: Vec<String>,
}
/// A player's page.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub player: String,
    pub name: String,
    /// The other names it played with.
    pub names: Vec<String>,
    /// Time in the games that counted.
    pub ms: u64,
    /// By [`Ladder::index`].
    pub ladders: [Standing; 2],
    /// By civilization: European, Arab, Asian.
    pub races: [RaceTotals; 3],
    /// The newest first.
    pub latest: Vec<PastGame>,
}
/// What a game that counted did to a player's points.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub ladder: Ladder,
    pub points: i32,
    pub change: i32,
}

/// The players and their points, worked out from the results.
#[derive(Default)]
pub struct Board {
    players: HashMap<String, Profile>,
    /// Who first played under each name (in small letters).
    names: HashMap<String, String>,
    /// The results already counted.
    seen: std::collections::HashSet<String>,
    file: Option<PathBuf>,
}
impl Board {
    pub const FILE: &str = "clasificatoria.jsonl";
    /// The board kept in `folder`; without one it lasts as long as the
    /// program.
    pub fn open(folder: Option<&Path>) -> crate::Result<Self> {
        let mut board = Self::default();
        let Some(folder) = folder else {
            return Ok(board);
        };
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        let path = folder.join(Self::FILE);
        let say = |e: std::io::Error| format!("{}: {e}", path.display());
        // Written now, a folder nobody may write in is told at once.
        let mut file = std::fs::File::options()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(say)?;
        let bytes = std::fs::read(&path).map_err(say)?;
        for (i, line) in bytes.split(|&b| b == b'\n').enumerate() {
            if line.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            match serde_json::from_slice(line) {
                Ok(outcome) => {
                    board.count(&outcome);
                }
                // A line cut short when the machine went down.
                Err(e) => super::serve::log(&format!("{} riga {}: {e}", path.display(), i + 1)),
            }
        }
        if bytes.last().is_some_and(|&b| b != b'\n') {
            file.write_all(b"\n").map_err(say)?;
        }
        board.file = Some(path);
        Ok(board)
    }
    pub fn games(&self) -> usize {
        self.seen.len()
    }
    /// Keep a result and count it; what it did to each player's points.
    /// Nothing for one already counted.
    pub fn add(&mut self, outcome: &Outcome) -> crate::Result<Vec<(String, Change)>> {
        if self.seen.contains(&outcome.session) {
            return Ok(Vec::new());
        }
        if let Some(path) = &self.file {
            let mut file = std::fs::File::options()
                .create(true)
                .append(true)
                .open(path)?;
            file.write_all(super::encode(outcome).as_bytes())?;
            file.sync_data()?;
        }
        Ok(self.count(outcome))
    }
    fn count(&mut self, o: &Outcome) -> Vec<(String, Change)> {
        let sides = [true, false].map(|won| o.players.iter().filter(|p| p.won == won).count());
        if sides.contains(&0) || !self.seen.insert(o.session.clone()) {
            return Vec::new();
        }
        let l = o.ladder.index();
        let mean = |won: bool, n: usize| {
            let points = o.players.iter().filter(|p| p.won == won).map(|p| {
                self.players
                    .get(&p.account)
                    .map_or(FIRST_POINTS, |x| x.ladders[l].points)
            });
            points.map(f64::from).sum::<f64>() / n as f64
        };
        let stake = stake(mean(true, sides[0]), mean(false, sides[1]));
        let mut changes = Vec::new();
        for (i, p) in o.players.iter().enumerate() {
            let small = p.name.to_lowercase();
            self.names.entry(small).or_insert_with(|| p.account.clone());
            let x = self.players.entry(p.account.clone()).or_default();
            x.player = p.account.clone();
            if x.name != p.name {
                x.names.retain(|n| *n != p.name);
                if !x.name.is_empty() {
                    x.names.insert(0, std::mem::take(&mut x.name));
                    x.names.truncate(NAMES);
                }
                x.name = p.name.clone();
            }
            x.ms = x.ms.saturating_add(o.ms);
            let s = &mut x.ladders[l];
            let change = if p.won { stake } else { -stake };
            s.points += change;
            s.best = s.best.max(s.points);
            *(if p.won { &mut s.won } else { &mut s.lost }) += 1;
            if let Some(race) = usize::from(p.race).checked_sub(1).filter(|&r| r < 3) {
                s.races[race][usize::from(!p.won)] += 1;
                let (t, r) = (&p.tally, &mut x.races[race]);
                let add = |a: &mut u64, b: u64| *a = a.saturating_add(b);
                add(&mut r.ms, o.ms);
                add(&mut r.units_killed, t.units_killed.into());
                add(&mut r.units_lost, t.units_lost.into());
                add(&mut r.gold_traded, t.gold_traded);
                for (a, b) in r.gathered.iter_mut().zip(t.gathered) {
                    add(a, b);
                }
            }
            let points = s.points;
            let others = |won: bool| {
                (o.players.iter().enumerate())
                    .filter(|(j, q)| *j != i && q.won == won)
                    .map(|(_, q)| q.name.clone())
                    .collect()
            };
            let past = PastGame {
                ladder: o.ladder,
                at: o.at,
                ms: o.ms,
                race: p.race,
                won: p.won,
                change,
                mates: others(p.won),
                rivals: others(!p.won),
            };
            let mut latest: VecDeque<PastGame> = std::mem::take(&mut x.latest).into();
            latest.push_front(past);
            latest.truncate(LATEST);
            x.latest = latest.into();
            changes.push((
                p.account.clone(),
                Change {
                    ladder: o.ladder,
                    points,
                    change,
                },
            ));
        }
        changes
    }
    /// The name as the ranking shows it: who took a name that another
    /// already had gets a mark of their own.
    fn shown(&self, x: &Profile) -> String {
        match self.names.get(&x.name.to_lowercase()) {
            Some(first) if *first != x.player => {
                let mark: String = x.player.chars().take(4).collect();
                format!("{} #{}", x.name, mark.to_uppercase())
            }
            _ => x.name.clone(),
        }
    }
    /// Who played on a ladder, the best first.
    fn order(&self, ladder: Ladder) -> Vec<&Profile> {
        let l = ladder.index();
        let mut all: Vec<&Profile> = self
            .players
            .values()
            .filter(|x| x.ladders[l].won + x.ladders[l].lost > 0)
            .collect();
        all.sort_by(|a, b| {
            let (s, t) = (&a.ladders[l], &b.ladders[l]);
            (t.points, t.won, s.lost)
                .cmp(&(s.points, s.won, t.lost))
                .then_with(|| a.player.cmp(&b.player))
        });
        all
    }
    pub fn ranking(&self, ladder: Ladder, asker: Option<&str>) -> Ranking {
        let order = self.order(ladder);
        let row = |(i, x): (usize, &&Profile)| {
            let s = &x.ladders[ladder.index()];
            RankRow {
                player: x.player.clone(),
                name: self.shown(x),
                place: i + 1,
                points: s.points,
                won: s.won,
                lost: s.lost,
            }
        };
        Ranking {
            ladder,
            total: order.len(),
            rows: order.iter().enumerate().take(ROWS).map(row).collect(),
            own: (order.iter().enumerate())
                .find(|(_, x)| Some(x.player.as_str()) == asker)
                .map(row),
        }
    }
    pub fn profile(&self, player: &str) -> Option<Profile> {
        let mut x = self.players.get(player)?.clone();
        x.name = self.shown(&x);
        for ladder in Ladder::ALL {
            let place = self.order(ladder).iter().position(|p| p.player == player);
            x.ladders[ladder.index()].place = place.map(|i| i + 1);
        }
        Some(x)
    }
}

/// The account of a key, or none when it is no key. The digest cannot be
/// turned back into the key, so everybody may see it.
pub fn account(key: &str) -> Option<String> {
    let key = key.trim();
    if !(32..=128).contains(&key.len()) {
        return None;
    }
    let digest = blake3::derive_key("ReTzar 2026-12 ranking account", key.as_bytes());
    Some(digest[..12].iter().map(|b| format!("{b:02x}")).collect())
}

/// Where the player's key is: in the user's own folder, not beside the game,
/// so that a copy of the game given to a friend does not take it along and a
/// new version finds it.
fn key_file() -> Option<PathBuf> {
    let var = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    if let Some(file) = var("RETZAR_KEY_FILE") {
        return Some(file);
    }
    let folder = if cfg!(windows) {
        var("APPDATA")?.join("ReTzar")
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Application Support/ReTzar")
    } else {
        var("XDG_DATA_HOME")
            .or_else(|| Some(var("HOME")?.join(".local/share")))?
            .join("retzar")
    };
    Some(folder.join("clave-jugador.txt"))
}
/// The key of this computer's player, made the first time. Without a place
/// to keep it there is none, and the games do not count.
pub fn own_key() -> Option<String> {
    key_in(&key_file()?)
}
fn key_in(path: &Path) -> Option<String> {
    let read = || {
        let text = std::fs::read_to_string(path).ok()?;
        account(&text).map(|_| text.trim().to_owned())
    };
    if let Some(key) = read() {
        return Some(key);
    }
    std::fs::create_dir_all(path.parent()?).ok()?;
    let key = super::pass::random(32);
    let mut options = std::fs::File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    // Two games opened at once: the first one's key is the one that stays.
    match options.open(path) {
        Ok(mut file) => {
            writeln!(file, "{key}").ok()?;
            Some(key)
        }
        Err(_) => {
            std::thread::sleep(Duration::from_millis(100));
            read()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seats(teams: &[u8]) -> Vec<Seat> {
        (teams.iter().zip(1..))
            .map(|(&team, id)| Seat {
                who: Who::Player(id),
                color: id as u8,
                team,
                race: 0,
                ready: true,
                ai: String::new(),
            })
            .collect()
    }
    fn known(id: u32) -> Option<String> {
        Some(format!("cuenta {id}"))
    }
    fn kind(teams: &[u8]) -> Result<Ladder, &'static str> {
        sides(&RoomGame::default(), &seats(teams), known).map(|s| s.0)
    }

    #[test]
    fn only_even_sides_of_people_count() {
        assert_eq!(kind(&[1, 2]), Ok(Ladder::Duel));
        assert_eq!(kind(&[0, 0]), Ok(Ladder::Duel));
        assert_eq!(kind(&[1, 1, 2, 2]), Ok(Ladder::Team));
        assert_eq!(kind(&[3, 1, 1, 3, 1, 3]), Ok(Ladder::Team));
        for no in [
            &[1][..],
            &[1, 1],
            &[1, 2, 2],
            &[1, 2, 3, 4],
            &[1, 1, 2, 3],
            &[0, 0, 0, 0],
            &[1, 1, 0, 0],
        ] {
            assert!(kind(no).is_err(), "{no:?}");
        }
        let mut places = seats(&[1, 2, 2]);
        places[2].who = Who::Computer;
        assert!(sides(&RoomGame::default(), &places, known).is_err());
        places[2].who = Who::Open;
        assert!(sides(&RoomGame::default(), &places, known).is_ok());
        // Without a key, or twice the same player.
        assert!(
            sides(&RoomGame::default(), &places, |id| known(id)
                .filter(|_| id == 1))
            .is_err()
        );
        assert!(sides(&RoomGame::default(), &places, |_| known(1)).is_err());
    }

    fn judge(teams: &[u8]) -> Judge {
        let places = seats(teams);
        let kingdoms: Vec<(u32, u8)> = (1..=teams.len() as u32).map(|i| (i, i as u8)).collect();
        let contest = contest(&RoomGame::default(), &places, &kingdoms, |id| {
            Some((format!("cuenta {id}"), format!("J{id}")))
        });
        let mut judge = Judge::new(contest.unwrap());
        for (id, _) in kingdoms {
            judge.back(id);
        }
        judge
    }
    fn report(ms: u64, ends: &[Option<bool>]) -> Report {
        Report {
            ms,
            cheats: false,
            rows: (ends.iter().zip(1..))
                .map(|(&won, kingdom)| ReportRow {
                    kingdom,
                    won,
                    race: 1,
                    tally: Tally::default(),
                })
                .collect(),
        }
    }
    const Y: Option<bool> = Some(true);
    const N: Option<bool> = Some(false);

    #[test]
    fn the_games_reports_decide() {
        let mut j = judge(&[1, 2]);
        assert_eq!(j.verdict(false), Verdict::Open);
        j.report(1, report(600_000, &[Y, N]));
        // The other has not got there yet.
        assert_eq!(j.verdict(false), Verdict::Open);
        j.report(2, report(600_000, &[Y, N]));
        assert_eq!(j.verdict(false), Verdict::Won(0));
        let o = j.outcome("s", 0);
        assert!(o.players[0].won && !o.players[1].won && o.ms == 600_000);
        // One against the other: nobody is believed.
        j.report(2, report(600_000, &[N, Y]));
        assert!(matches!(j.verdict(false), Verdict::Void(_)));
        // Allies in the game both win: that is no contest.
        j.report(1, report(600_000, &[Y, Y]));
        j.report(2, report(600_000, &[Y, Y]));
        assert!(matches!(j.verdict(false), Verdict::Void(_)));
        // Too short, or with cheats.
        let mut j = judge(&[1, 2]);
        j.report(1, report(60_000, &[Y, N]));
        j.report(2, report(60_000, &[Y, N]));
        assert!(matches!(j.verdict(false), Verdict::Void(_)));
        for id in [1, 2] {
            j.report(
                id,
                Report {
                    cheats: true,
                    ..report(600_000, &[Y, N])
                },
            );
        }
        assert!(matches!(j.verdict(false), Verdict::Void(_)));
    }

    #[test]
    fn a_team_wins_together_and_the_most_are_believed() {
        let mut j = judge(&[1, 1, 2, 2]);
        // The second fell, and left; the first won for both.
        let t = Instant::now();
        j.report(2, report(300_000, &[None, N, None, None]));
        j.left(2, t);
        assert_eq!(j.verdict(false), Verdict::Open);
        for id in [1, 3] {
            j.report(id, report(900_000, &[Y, N, N, N]));
        }
        assert_eq!(j.verdict(false), Verdict::Open);
        // One lies.
        j.report(4, report(900_000, &[N, N, Y, Y]));
        assert_eq!(j.verdict(false), Verdict::Won(0));
        let o = j.outcome("s", 0);
        assert_eq!(
            o.players.iter().map(|p| p.won).collect::<Vec<_>>(),
            [true, true, false, false]
        );
    }

    #[test]
    fn who_leaves_first_gives_the_game_up() {
        let t = Instant::now();
        let after = |s| t + Duration::from_secs(s);
        let play = || {
            let mut j = judge(&[1, 2]);
            for id in [1, 2] {
                j.report(id, report(600_000, &[None, None]));
            }
            j
        };
        let mut j = play();
        j.left(1, t);
        assert_eq!(j.verdict(false), Verdict::Won(1));
        // A broken link may be taken up again.
        let mut j = play();
        j.lost(2, t);
        assert_eq!(j.verdict(false), Verdict::Open);
        j.back(2);
        j.left(2, after(5));
        assert_eq!(j.verdict(false), Verdict::Won(0));
        // It did not come back, and the other waited long enough.
        let mut j = play();
        j.lost(2, t);
        j.left(1, after(90));
        assert_eq!(j.verdict(false), Verdict::Won(0));
        let mut j = play();
        j.lost(2, t);
        j.left(1, after(10));
        assert!(matches!(j.verdict(false), Verdict::Void(_)));
        // The relay's own line went: nobody loses for it.
        let mut j = play();
        j.lost(1, t);
        j.lost(2, after(1));
        assert_eq!(j.verdict(false), Verdict::Open);
        assert!(matches!(j.verdict(true), Verdict::Void(_)));
        // Who never came in takes no part, nor do the others then.
        let mut j = play();
        j.missing.push(2);
        j.left(1, after(300));
        assert!(matches!(j.verdict(true), Verdict::Void(_)));
        // In a team only the last one's leaving counts.
        let mut j = judge(&[1, 1, 2, 2]);
        j.report(1, report(600_000, &[None; 4]));
        j.left(1, t);
        assert_eq!(j.verdict(false), Verdict::Open);
        j.left(2, after(9));
        assert_eq!(j.verdict(false), Verdict::Won(1));
    }

    fn game(session: &str, ladder: Ladder, players: &[(&str, bool)]) -> Outcome {
        Outcome {
            session: session.into(),
            ladder,
            at: 1_800_000_000,
            ms: 600_000,
            players: players
                .iter()
                .map(|&(name, won)| Played {
                    account: format!("cuenta {name}"),
                    name: name.into(),
                    won,
                    race: 2,
                    tally: Tally {
                        units_killed: 7,
                        gathered: [10, 20, 30, 40],
                        ..Default::default()
                    },
                })
                .collect(),
        }
    }

    #[test]
    fn points_follow_elo() {
        assert_eq!(stake(1200., 1200.), 16);
        // A win that was expected gives little, a surprise much.
        assert_eq!(stake(1600., 1200.), 3);
        assert_eq!(stake(1200., 1600.), 29);
        assert_eq!(stake(3000., 1000.), 1);
        let mut b = Board::default();
        let changes = b.add(&game("1", Ladder::Duel, &[("Ana", true), ("Bea", false)]));
        assert_eq!(
            changes
                .unwrap()
                .iter()
                .map(|c| c.1.points)
                .collect::<Vec<_>>(),
            [1216, 1184]
        );
        // The same result told twice counts once.
        let again = b.add(&game("1", Ladder::Duel, &[("Ana", true), ("Bea", false)]));
        assert!(again.unwrap().is_empty());
        let r = b.ranking(Ladder::Duel, Some("cuenta Bea"));
        assert_eq!((r.total, r.rows[0].name.as_str()), (2, "Ana"));
        assert_eq!(r.own.unwrap().place, 2);
        assert_eq!(b.ranking(Ladder::Team, None).total, 0);
        // Teams: everybody of a side gets the same.
        let teams = [
            ("Ana", false),
            ("Bea", false),
            ("Ciro", true),
            ("Dora", true),
        ];
        b.add(&game("2", Ladder::Team, &teams)).unwrap();
        let r = b.ranking(Ladder::Team, None);
        assert_eq!(
            r.rows.iter().map(|r| r.points).collect::<Vec<_>>(),
            [1216, 1216, 1184, 1184]
        );
        let p = b.profile("cuenta Ana").unwrap();
        assert_eq!((p.ladders[0].points, p.ladders[1].points), (1216, 1184));
        assert_eq!((p.ladders[0].place, p.ladders[1].place), (Some(1), Some(3)));
        assert_eq!(p.ladders[0].races[1], [1, 0]);
        assert_eq!((p.ms, p.races[1].gathered[2]), (1_200_000, 60));
        assert_eq!(p.latest.len(), 2);
        assert_eq!(p.latest[0].mates, ["Bea"]);
        assert_eq!(p.latest[0].rivals, ["Ciro", "Dora"]);
        assert!(b.profile("nadie").is_none());
    }

    #[test]
    fn a_name_belongs_to_who_had_it_first() {
        let mut b = Board::default();
        let mut o = game("1", Ladder::Duel, &[("Ana", true), ("Bea", false)]);
        b.add(&o).unwrap();
        o.session = "2".into();
        o.players[1].name = "ANA".into();
        b.add(&o).unwrap();
        let r = b.ranking(Ladder::Duel, None);
        assert_eq!(r.rows[0].name, "Ana");
        assert_eq!(r.rows[1].name, "ANA #CUEN");
        assert_eq!(b.profile("cuenta Bea").unwrap().names, ["Bea"]);
    }

    #[test]
    fn the_board_outlives_the_program() {
        let folder =
            std::env::temp_dir().join(format!("retzar-rank-{}", super::super::pass::random(9)));
        let mut b = Board::open(Some(&folder)).unwrap();
        for i in 0..30 {
            let won = i % 3 != 0;
            b.add(&game(
                &i.to_string(),
                Ladder::Duel,
                &[("Ana", won), ("Bea", !won)],
            ))
            .unwrap();
        }
        // The last line was cut short.
        let path = folder.join(Board::FILE);
        let mut f = std::fs::File::options().append(true).open(&path).unwrap();
        f.write_all(b"{\"session\":\"x").unwrap();
        let mut again = Board::open(Some(&folder)).unwrap();
        assert_eq!(again.games(), 30);
        assert_eq!(
            again.ranking(Ladder::Duel, None),
            b.ranking(Ladder::Duel, None)
        );
        again
            .add(&game("31", Ladder::Duel, &[("Ana", true), ("Bea", false)]))
            .unwrap();
        assert_eq!(Board::open(Some(&folder)).unwrap().games(), 31);
        std::fs::remove_dir_all(&folder).unwrap();
        // A place where nothing can be kept is told, not passed over.
        std::fs::write(&folder, "").unwrap();
        assert!(Board::open(Some(&folder)).is_err());
        std::fs::remove_file(&folder).unwrap();
    }

    #[test]
    fn a_key_is_made_once_and_never_shown() {
        let folder =
            std::env::temp_dir().join(format!("retzar-key-{}", super::super::pass::random(9)));
        let file = folder.join("a/clave.txt");
        let key = key_in(&file).unwrap();
        assert_eq!(key_in(&file).as_ref(), Some(&key));
        let shown = account(&key).unwrap();
        assert!(shown.len() == 24 && !key.contains(&shown));
        assert_eq!(account(&format!(" {key}\n")), Some(shown));
        assert_eq!(account("corta"), None);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
