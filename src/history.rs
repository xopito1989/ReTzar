//! The games against other people this computer took part in, over TCP/IP and
//! online (an addition of this version). Each has a file of its own in
//! `Historial`, written when the game starts and brought up to date while it
//! is played: a game cut short, by a lost link or a closed program, stays
//! there as interrupted. Beside it goes its replay, which no later game
//! writes over.
use crate::{
    Result,
    gameplay::{
        self,
        tally::{self, Report},
    },
    menu::Selection,
    simulation::Simulation,
    world::MissionWorld,
};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// The folder of the history, beside the saves and the replays.
pub const FOLDER: &str = "Historial";
/// How often an unfinished game is written again.
const WRITE_EVERY: Duration = Duration::from_secs(10);
/// A game taken up again is the one left within this time.
const RESUMED_WITHIN: u64 = 24 * 3600;
/// The longest file read back, far over any that is written.
const MAX_FILE: u64 = 1 << 20;

/// A date and a time of the clock on the wall.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moment {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
}
impl Moment {
    /// `at` by the time zone of this computer.
    pub fn local(at: SystemTime) -> Self {
        let seconds = at
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        Self::of(seconds + offset(seconds))
    }
    /// Seconds since 1970, of the clock it is to show.
    fn of(seconds: i64) -> Self {
        // Days to a date of the Gregorian calendar, its years starting in
        // March.
        let z = seconds.div_euclid(86_400) + 719_468;
        let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let (day, month) = (doy - (153 * mp + 2) / 5 + 1, (mp + 2) % 12 + 1);
        let of_day = seconds.rem_euclid(86_400);
        Self {
            year: (yoe + era * 400 + i64::from(month <= 2)) as i32,
            month: month as u8,
            day: day as u8,
            hour: (of_day / 3600) as u8,
            minute: (of_day / 60 % 60) as u8,
        }
    }
    /// For a file's name, in the order of time.
    pub fn file_words(&self) -> String {
        let Self {
            year,
            month,
            day,
            hour,
            minute,
        } = self;
        format!("{year}-{month:02}-{day:02} {hour:02}.{minute:02}")
    }
}
impl std::fmt::Display for Moment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{:02}/{:02}/{} {:02}:{:02}",
            self.day, self.month, self.year, self.hour, self.minute
        )
    }
}
/// The seconds the clock of this computer was ahead of UTC at `seconds`.
fn offset(seconds: i64) -> i64 {
    /// `struct tm` of C, with room for what some systems add to it.
    #[repr(C)]
    #[derive(Default)]
    struct Tm {
        sec: i32,
        min: i32,
        hour: i32,
        mday: i32,
        mon: i32,
        year: i32,
        wday: i32,
        yday: i32,
        isdst: i32,
        rest: [u64; 4],
    }
    let mut tm = Tm::default();
    #[cfg(windows)]
    let done = {
        unsafe extern "C" {
            fn _localtime64_s(out: *mut Tm, at: *const i64) -> i32;
        }
        // Both point to live values of the types the C runtime expects.
        unsafe { _localtime64_s(&mut tm, &seconds) == 0 }
    };
    #[cfg(not(windows))]
    let done = {
        unsafe extern "C" {
            fn localtime_r(at: *const i64, out: *mut Tm) -> *mut Tm;
        }
        // Both point to live values of the types the C library expects.
        unsafe { !localtime_r(&seconds, &mut tm).is_null() }
    };
    if !done {
        return 0;
    }
    // The same day of the year at most one apart: the difference is of hours.
    let there = Moment::of(seconds);
    let day = match tm.mday - i32::from(there.day) {
        0 => 0,
        // The end of a month against the first of the next.
        d if d == 1 || d < -1 => 1,
        _ => -1,
    };
    let local =
        day * 86_400 + i64::from(tm.hour) * 3600 + i64::from(tm.min) * 60 + i64::from(tm.sec);
    local - seconds.rem_euclid(86_400)
}

/// A kingdom of a game of the history.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub kingdom: u8,
    pub name: String,
    /// 1 to 3: European, Arab, Asian.
    pub civilization: u8,
    pub computer: bool,
}
/// A game of the history.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    /// The name of its files.
    pub id: String,
    /// When it began: seconds since 1970, and by the clock here.
    pub at: u64,
    pub date: Moment,
    /// Online, or by TCP/IP.
    pub online: bool,
    pub title: String,
    pub selection: Selection,
    /// This computer's kingdom.
    pub me: u8,
    pub players: Vec<Player>,
    /// How long it lasted and what each kingdom did, as last seen.
    pub report: Report,
    /// It reached its end; else it was interrupted.
    pub finished: bool,
    /// Whether this computer's kingdom won.
    pub won: Option<bool>,
}
impl Game {
    pub fn replay(&self, root: &Path) -> PathBuf {
        replay_of(root, &self.id)
    }
}
fn file(root: &Path, id: &str) -> PathBuf {
    root.join(FOLDER).join(format!("{id}.json"))
}
fn replay_of(root: &Path, id: &str) -> PathBuf {
    root.join(FOLDER)
        .join(format!("{id}.{}", crate::replay::EXTENSION))
}
fn read(path: &Path) -> Option<Game> {
    if std::fs::metadata(path).ok()?.len() > MAX_FILE {
        return None;
    }
    let game: Game = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    // The name says which files are its own.
    (path.file_stem()?.to_str()? == game.id).then_some(game)
}
/// The games of the history, the newest first. A file that cannot be read is
/// left out, and left where it is.
pub fn list(root: &Path) -> Vec<Game> {
    let mut out: Vec<Game> = std::fs::read_dir(root.join(FOLDER))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .filter_map(|p| read(&p))
        .collect();
    out.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| b.id.cmp(&a.id)));
    out
}

/// The game being played, kept in the history. Dropped, it writes what it
/// last saw.
pub struct Keeper {
    root: PathBuf,
    game: Game,
    written: Option<Instant>,
    /// Something changed since.
    dirty: bool,
}
impl Keeper {
    /// A game begins, or goes on when this computer comes back to it.
    pub fn new(
        root: &Path,
        online: bool,
        title: &str,
        selection: &Selection,
        me: u8,
        resumed: bool,
    ) -> Self {
        let now = SystemTime::now();
        let at = now.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let left = resumed
            .then(|| {
                list(root).into_iter().find(|g| {
                    !g.finished
                        && g.me == me
                        && g.title == title
                        && g.online == online
                        && at.saturating_sub(g.at) < RESUMED_WITHIN
                })
            })
            .flatten();
        let game = left.unwrap_or_else(|| {
            let date = Moment::local(now);
            let first = date.file_words();
            let id = std::iter::once(first.clone())
                .chain((2..).map(|n| format!("{first} ({n})")))
                .find(|id| !file(root, id).exists())
                .unwrap_or_default();
            Game {
                id,
                at,
                date,
                online,
                title: title.to_owned(),
                selection: selection.clone(),
                me,
                players: Vec::new(),
                report: Report::default(),
                finished: false,
                won: None,
            }
        });
        Self {
            root: root.to_owned(),
            game,
            written: None,
            dirty: true,
        }
    }
    /// Where the replay of the game goes.
    pub fn replay(&self) -> PathBuf {
        self.game.replay(&self.root)
    }
    /// The game as it stands. It is written now and then, and as soon as its
    /// end is known: whether it was now.
    pub fn update(&mut self, sim: &Simulation, m: &MissionWorld) -> bool {
        let due = self.written.is_none_or(|at| at.elapsed() > WRITE_EVERY);
        let script = &sim.gameplay.script;
        let won = gameplay::network_outcome(script, self.game.me);
        let finished = won.is_some() || script.decided;
        if !due && won == self.game.won && finished == self.game.finished {
            return false;
        }
        self.look(sim, m);
        if let Err(e) = self.write() {
            eprintln!("{FOLDER}: {e}");
        }
        true
    }
    /// Take the game as it stands, without writing it yet.
    pub fn look(&mut self, sim: &Simulation, m: &MissionWorld) {
        let script = &sim.gameplay.script;
        let game = &mut self.game;
        game.won = gameplay::network_outcome(script, game.me);
        game.finished = game.won.is_some() || script.decided;
        game.report = tally::report(sim, m);
        if game.players.is_empty() {
            game.players = (m.active_kingdoms())
                .map(|(k, kingdom)| Player {
                    kingdom: k,
                    name: (game.report.rows.iter())
                        .find(|r| r.player == k)
                        .map_or_else(String::new, |r| r.name.clone()),
                    civilization: kingdom.civilization,
                    computer: kingdom.computer,
                })
                .collect();
        }
        self.dirty = true;
    }
    fn write(&mut self) -> Result<()> {
        self.written = Some(Instant::now());
        self.dirty = false;
        let bytes = serde_json::to_vec_pretty(&self.game)?;
        crate::write_atomic(&file(&self.root, &self.game.id), &bytes)
    }
}
impl Drop for Keeper {
    fn drop(&mut self) {
        // A game nobody got to see is none.
        if self.dirty
            && !self.game.players.is_empty()
            && let Err(e) = self.write()
        {
            eprintln!("{FOLDER}: {e}");
        }
    }
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
