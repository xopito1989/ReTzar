//! Plays a demo of the original with the original's own program: it is the
//! only one that makes the same map from the same seed, and moves and fights
//! alike to the last unit. It runs inside [`Machine`], with no window, sound,
//! network or disk of the system; the host gives it the time, and takes its
//! picture.
use super::{
    cpu::{EAX, ECX, ESP},
    demo::Demo,
    machine::{Files, Machine, Pause, Snapshot},
};
use std::sync::Arc;

/// Where things are in `Tzar.exe`: the 1.11, and the 1.13b that is the same
/// program with a few numbers changed.
mod at {
    /// Each turn of the main loop, in a game: how far the step has gone.
    pub const LOOP: u32 = 0x48_c1d0;
    /// What [`LOOP`] is called on; in it, the milliseconds of the step.
    pub const TURNS: u32 = 0x9d_d3ec;
    pub const LASTS: u32 = 0x2e;
    /// In it too: when the step began, by the clock.
    pub const BEGAN: u32 = 0x3e;
    /// Reads one step of the demo.
    pub const STEP: u32 = 0x44_5410;
    /// Draws the game.
    pub const DRAW: u32 = 0x4f_3760;
    /// Where the main loop goes on after drawing. Others draw too, before and
    /// after the view moves, and that can't be left out.
    pub const DRAWN: u32 = 0x47_5063;
    /// Finds a kind of object by its name, in a table of names.
    pub const FIND: u32 = 0x49_8db0;
    pub const NAMES: u32 = 0x9e_e658;
    pub const NAMED: u32 = 0xc8_a46e;
    /// `_stricmp`.
    pub const ALIKE: u32 = 0x55_35a0;
    /// The next number of the generator of the random maps.
    pub const SHAKE: u32 = 0x51_a260;
    /// The fingerprint of the world, at the beginning of the step.
    pub const MARK: u32 = 0x9e_d858;
    /// How far the demo is read, and its length.
    pub const READ: u32 = 0x5c_fce4;
    pub const LENGTH: u32 = 0x5c_fce0;
    /// Whether the view is the recorder's (`-lockview`).
    pub const FOLLOW: u32 = 0x5c_fcd8;
}
/// What [`Machine::noted`] holds.
const STEPS: usize = 0;
const MARK: usize = 1;
const BLIND: usize = 2;
const WITHIN: usize = 3;

/// The demo by the name the program is given.
pub const DEMO: &str = "DEMOS\\DEMO.WDM";
const COMMAND: &str = "-nomovies -demo Demos\\demo.wdm";
/// Instructions for the longest the program takes between two turns.
const LONGEST: u64 = 20_000_000_000;
/// A moment is kept every so many milliseconds of the demo, and all of them
/// in so many bytes: when there are more, every other one goes.
const EVERY: u64 = 60_000;
const ROOM: usize = 700 << 20;

/// A moment of the demo to go back to.
struct Moment {
    steps: u32,
    time: u64,
    state: Snapshot,
}

pub struct Player {
    pub machine: Machine,
    pub demo: Demo,
    /// The first step whose fingerprint was another.
    pub strayed: Option<u32>,
    /// The steps whose fingerprint was compared.
    pub checked: u32,
    /// Milliseconds played, without those of the step being played.
    time: u64,
    /// Of the step being played, in microseconds.
    within: u64,
    moments: Vec<Moment>,
}

fn note(m: &mut Machine, at: u32) -> bool {
    match at {
        at::STEP => {
            m.noted[STEPS] += 1;
            m.noted[MARK] = m.cpu.mem.r32(at::MARK).unwrap_or(0);
            false
        }
        at::LOOP => {
            // The program asks how much of the step has passed since it
            // began by its clock; that is for whoever watches to say.
            if m.noted[STEPS] >= 2 {
                let began = m.cpu.mem.r32(m.cpu.regs.r[ECX] + at::BEGAN).unwrap_or(0);
                let now = began.wrapping_add(m.noted[WITHIN]);
                let _ = m.cpu.mem.w32(m.cpu.regs.r[ESP] + 4, now);
            }
            true
        }
        at::DRAW => {
            if m.noted[BLIND] != 0 && m.cpu.mem.r32(m.cpu.regs.r[ESP]) == Some(at::DRAWN) {
                let _ = m.leave(1);
            }
            false
        }
        at::FIND | at::ALIKE | at::SHAKE => {
            quick(m, at);
            false
        }
        _ => false,
    }
}

/// Half of the time to load goes in these three small functions, so they are
/// done here. They answer the same; where one can't, the program's own runs.
fn quick(m: &mut Machine, at: u32) -> Option<()> {
    let argument = |m: &Machine, n: u32| m.cpu.mem.r32(m.cpu.regs.r[ESP] + 4 + 4 * n);
    match at {
        at::FIND => {
            let name = argument(m, 0)?;
            let mut found = 0;
            if name != 0 && m.cpu.mem.r8(name)? != 0 {
                for n in 0..m.cpu.mem.r32(at::NAMED)? & 0xffff {
                    let other = m.cpu.mem.r32(at::NAMES + 4 * n)?;
                    if alike(m, other, name)? == 0 {
                        found = other;
                        break;
                    }
                }
            }
            m.cpu.regs.r[EAX] = found;
        }
        at::ALIKE => {
            let order = alike(m, argument(m, 0)?, argument(m, 1)?)?;
            m.cpu.regs.r[EAX] = order as u32;
        }
        _ => {
            let seed = m.cpu.regs.r[ECX] + 12;
            let mut n = m.cpu.mem.r32(seed)?.wrapping_add(1);
            for _ in 0..32 {
                n <<= 1;
                n += (n >> 31) ^ (n >> 30 & 1);
            }
            m.cpu.mem.w32(seed, n)?;
            m.cpu.regs.r[EAX] = n;
        }
    }
    m.leave(0).ok()
}
/// Which of two texts goes first, with capitals and small letters the same.
fn alike(m: &Machine, mut a: u32, mut b: u32) -> Option<i32> {
    loop {
        let (x, y) = (m.cpu.mem.r8(a)?, m.cpu.mem.r8(b)?);
        let (p, q) = (x.to_ascii_lowercase(), y.to_ascii_lowercase());
        if p != q {
            return Some(if p < q { -1 } else { 1 });
        }
        if x == 0 {
            return Some(0);
        }
        (a, b) = (a + 1, b + 1);
    }
}

impl Player {
    /// The program, ready to load `demo`, which `files` gives as [`DEMO`].
    pub fn new(exe: &[u8], files: Arc<dyn Files>, demo: Demo) -> Result<Self, String> {
        let mut machine = Machine::new(exe, COMMAND, files)?;
        machine.cpu.watch = vec![at::LOOP, at::STEP, at::DRAW, at::FIND, at::ALIKE, at::SHAKE];
        machine.on_watch = note;
        machine.noted = vec![0; 4];
        // Away from the borders, where the view would move.
        machine.point([512, 384]);
        Ok(Self {
            machine,
            demo,
            strayed: None,
            checked: 0,
            time: 0,
            within: 0,
            moments: Vec::new(),
        })
    }
    /// The steps the program has read: two before the first is played.
    fn read(&self) -> u32 {
        self.machine.noted[STEPS]
    }
    /// The steps played.
    pub fn step(&self) -> u32 {
        self.read().saturating_sub(2)
    }
    /// Milliseconds of the demo played.
    pub fn time(&self) -> u64 {
        self.time + self.within / 1000
    }
    fn loaded(&self) -> bool {
        self.read() >= 2
    }
    /// All of it is played.
    pub fn ended(&self) -> bool {
        self.loaded() && self.machine.cpu.mem.r32(at::READ) >= self.machine.cpu.mem.r32(at::LENGTH)
    }
    /// Loads for up to `steps` instructions. `true` once the game begins.
    pub fn load(&mut self, steps: u64) -> Result<bool, String> {
        let end = self.machine.cpu.regs.count + steps;
        while !self.loaded() {
            let left = end.saturating_sub(self.machine.cpu.regs.count);
            if left == 0 {
                return Ok(false);
            }
            match self.machine.run(left.min(5_000_000))? {
                Pause::Spent => self.machine.advance(20_000),
                Pause::Watched => {}
                Pause::Ended => return Err(self.why()),
            }
            if !self.machine.shown.is_empty() {
                return Err(self.why());
            }
        }
        // To the main loop, where every turn ends.
        while self.machine.run(LONGEST)? != Pause::Watched {}
        self.keep();
        Ok(true)
    }
    fn why(&self) -> String {
        let said = self.machine.shown.first().cloned();
        said.unwrap_or("the program ended".into())
    }
    /// Microseconds left of the step being played.
    pub fn left(&self) -> u64 {
        let mem = &self.machine.cpu.mem;
        let lasts = (mem.r32(at::TURNS)).and_then(|t| mem.r32(t + at::LASTS));
        (lasts.unwrap_or(0) as u64 * 1000).saturating_sub(self.within)
    }
    /// One turn of the program's loop: `clock` microseconds go by for who
    /// watches, and `micros` of the demo, no more than [`Player::left`].
    /// `draw` is whether it draws the game.
    pub fn turn(&mut self, clock: u64, micros: u64, draw: bool) -> Result<(), String> {
        self.within += micros;
        self.machine.noted[BLIND] = !draw as u32;
        self.machine.noted[WITHIN] = self.within.div_ceil(1000) as u32;
        self.machine.advance(clock);
        let before = self.read();
        match self.machine.run(LONGEST)? {
            Pause::Watched => {}
            Pause::Spent => return Err("the program does not go on".into()),
            Pause::Ended => return Err(self.why()),
        }
        if self.read() != before {
            self.time += self.within / 1000;
            self.within = 0;
            self.compare();
            if self
                .moments
                .last()
                .is_some_and(|m| self.time >= m.time + EVERY)
            {
                self.keep();
            }
        }
        Ok(())
    }
    /// The world's fingerprint against the ones the players sent then.
    fn compare(&mut self) {
        let marks = (self.read().checked_sub(2)).and_then(|n| self.demo.marks.get(n as usize));
        let Some(marks) = marks.filter(|m| !m.is_empty()) else {
            return;
        };
        self.checked += 1;
        if !marks.contains(&self.machine.noted[MARK]) && self.strayed.is_none() {
            self.strayed = Some(self.step());
        }
    }
    /// This moment is kept, to come back to it.
    fn keep(&mut self) {
        let last = self.moments.last().map(|m| &m.state);
        let state = self.machine.snapshot(last);
        self.moments.push(Moment {
            steps: self.read(),
            time: self.time,
            state,
        });
        let held = |m: &[Moment]| -> usize {
            let mut seen = std::collections::HashSet::new();
            (m.iter().flat_map(|m| m.state.pages()))
                .filter(|p| seen.insert(Arc::as_ptr(p) as *const u8))
                .map(|p| p.len())
                .sum()
        };
        if held(&self.moments) > ROOM && self.moments.len() > 3 {
            let mut n = 0;
            let end = self.moments.len() - 1;
            self.moments.retain(|_| {
                n += 1;
                n % 2 == 1 || n > end
            });
        }
    }
    /// Goes back to the last moment kept at `time` or before, if from here
    /// the way is longer or none.
    pub fn back(&mut self, time: u64) {
        let Some(m) = self.moments.iter().rev().find(|m| m.time <= time) else {
            return;
        };
        if self.time() <= time && m.time <= self.time {
            return;
        }
        self.machine.restore(&m.state);
        debug_assert_eq!(self.machine.noted[STEPS], m.steps);
        self.time = m.time;
        self.within = 0;
    }
    /// The view moves by itself as that of who recorded the demo did.
    pub fn follow(&mut self, on: bool) {
        let _ = self.machine.cpu.mem.w32(at::FOLLOW, on as u32);
    }
}
