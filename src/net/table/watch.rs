//! The spectators of a game. They get the turns the players get and carry
//! them out on their own computers, and that is all there is between them
//! and the game: nothing they send can reach it. They are never waited for,
//! have no say in which game is right, and the game ends without them.
//!
//! Who comes in when the game is under way gets the state of a player's
//! game, as a player who comes back does. One state serves everybody who
//! comes while the turns after it are few: the players are not asked again.
use super::{CHECK_EVERY, LAG_LIMIT, Line, MEND_SPAN, MENDS, STATE_LIMIT, Table};
use crate::net::{FromServer, StatePart, encode};
use std::{
    collections::{BTreeMap, VecDeque},
    time::Instant,
};

/// The turns a spectator may have to carry out at once to catch up: with
/// more of them (a minute) a newer state comes sooner.
const CATCH_UP: u64 = 600;

#[derive(Default)]
struct Watcher {
    /// It has the game open.
    loaded: bool,
    /// It has a game of its own that goes on with the turns.
    live: bool,
    /// Its fingerprints of turns nobody judged yet.
    checks: BTreeMap<u64, u64>,
    mended: VecDeque<Instant>,
}

/// A player's state on its way, or whole.
struct Kept {
    source: u32,
    turn: u64,
    /// Whether it was asked, or its last part came, at this moment.
    at: Instant,
    parts: Vec<Line>,
    whole: bool,
}

#[derive(Default)]
pub(super) struct Watchers {
    all: BTreeMap<u32, Watcher>,
    state: Option<Kept>,
}

impl Watchers {
    pub fn ids(&self) -> impl Iterator<Item = u32> {
        self.all.keys().copied()
    }
    /// Those the next turn goes to.
    pub fn live(&self) -> impl Iterator<Item = u32> {
        self.all.iter().filter(|(_, w)| w.live).map(|(&id, _)| id)
    }
    /// The state of `id` is wrong, or will not come.
    pub fn forget(&mut self, id: u32, whole_too: bool) {
        self.state
            .take_if(|s| s.source == id && (whole_too || !s.whole));
    }
}

impl Table {
    /// A spectator comes in.
    pub fn watch(&mut self, id: u32) {
        if self.players.contains_key(&id) || self.watchers.all.contains_key(&id) {
            return;
        }
        self.watchers.all.insert(id, Watcher::default());
        self.out.push((id, self.start.clone()));
    }
    /// A spectator leaves, or its link broke: nobody is told.
    pub fn unwatch(&mut self, id: u32) {
        self.watchers.all.remove(&id);
        self.out.retain(|(to, _)| *to != id);
    }
    /// The spectator has the game open.
    pub(super) fn watcher_loaded(&mut self, id: u32, now: Instant) {
        if let Some(w) = self.watchers.all.get_mut(&id)
            && !w.loaded
        {
            w.loaded = true;
            if self.running {
                self.send(id, &FromServer::Go);
                self.show(now);
            }
        }
    }
    /// The game begins.
    pub(super) fn tell_watchers_go(&mut self) {
        let line: Line = encode(&FromServer::Go).into();
        for (&id, _) in self.watchers.all.iter().filter(|(_, w)| w.loaded) {
            self.out.push((id, line.clone()));
        }
    }
    /// Bring those who have the game open, but not as it is now, up to it.
    pub(super) fn show(&mut self, now: Instant) {
        let waiting: Vec<u32> = self
            .watchers
            .all
            .iter()
            .filter(|(_, w)| w.loaded && !w.live)
            .map(|(&id, _)| id)
            .collect();
        if waiting.is_empty() || !self.running {
            return;
        }
        let reach = CATCH_UP.min(self.log.len() as u64);
        // Those who have it as it began need no state in the first minute.
        if self.next <= reach {
            let (fresh, other): (Vec<u32>, Vec<u32>) = waiting
                .into_iter()
                .partition(|id| self.watchers.all[id].mended.is_empty());
            for id in fresh {
                self.send_turns_from(id, 0);
            }
            if other.is_empty() {
                return;
            }
            return self.show_state(&other, reach, now);
        }
        self.show_state(&waiting, reach, now);
    }
    fn show_state(&mut self, waiting: &[u32], reach: u64, now: Instant) {
        if let Some(s) = &self.watchers.state {
            if s.whole && s.turn + reach >= self.next {
                let (turn, parts) = (s.turn, s.parts.clone());
                for &id in waiting {
                    self.send(id, &FromServer::Resync { turn });
                    self.out.extend(parts.iter().map(|p| (id, p.clone())));
                    self.send_turns_from(id, turn);
                }
                return;
            }
            if !s.whole && now.saturating_duration_since(s.at) <= STATE_LIMIT {
                return;
            }
        }
        let Some(source) = self.sound() else {
            return;
        };
        let turn = self.next;
        self.watchers.state = Some(Kept {
            source,
            turn,
            at: now,
            parts: Vec::new(),
            whole: false,
        });
        self.send(source, &FromServer::StateWanted { turn });
    }
    fn send_turns_from(&mut self, id: u32, turn: u64) {
        let skip = self.log.len() - (self.next - turn) as usize;
        self.out
            .extend(self.log.iter().skip(skip).map(|l| (id, l.clone())));
        let w = self.watchers.all.get_mut(&id).unwrap();
        w.live = true;
        w.checks.clear();
    }
    /// A part of the state asked for the spectators.
    pub(super) fn watchers_state(&mut self, id: u32, part: &StatePart, line: &Line, now: Instant) {
        let Some(s) = &mut self.watchers.state else {
            return;
        };
        if s.whole || s.source != id || s.turn != part.turn || s.parts.len() != part.part as usize {
            return;
        }
        s.at = now;
        s.parts.push(line.clone());
        s.whole = part.part + 1 == part.parts;
        if s.whole {
            self.show(now);
        }
    }
    /// A spectator's fingerprint only says how its own game goes.
    pub(super) fn watcher_check(&mut self, id: u32, turn: u64, hash: u64, now: Instant) {
        let next = self.next;
        let verdict = self.verdicts.get(&turn).copied();
        let Some(w) = self.watchers.all.get_mut(&id) else {
            return;
        };
        if !w.live || turn > next || turn + 10 * LAG_LIMIT < next || !turn.is_multiple_of(CHECK_EVERY)
        {
            return;
        }
        match verdict {
            Some(right) if right != hash => self.watcher_astray(id, now),
            Some(_) => {}
            None => {
                w.checks.insert(turn, hash);
            }
        }
    }
    /// The right fingerprint of `turn` is known.
    pub(super) fn judge_watchers(&mut self, turn: u64, right: u64, now: Instant) {
        let mut astray = Vec::new();
        for (&id, w) in &mut self.watchers.all {
            if w.checks.remove(&turn).is_some_and(|h| h != right) {
                astray.push(id);
            }
            w.checks.retain(|&t, _| t > turn);
        }
        for id in astray {
            self.watcher_astray(id, now);
        }
    }
    /// The game a spectator sees went another way than the players'.
    fn watcher_astray(&mut self, id: u32, now: Instant) {
        // The state it began from may be to blame.
        self.watchers.state.take_if(|s| s.whole);
        let Some(w) = self.watchers.all.get_mut(&id) else {
            return;
        };
        w.live = false;
        w.checks.clear();
        w.mended
            .retain(|&t| now.saturating_duration_since(t) <= MEND_SPAN);
        w.mended.push_back(now);
        if w.mended.len() > MENDS {
            self.unwatch(id);
            self.send(
                id,
                &FromServer::WatchEnd {
                    reason: "Questo computer non riesce a seguire la partita".into(),
                },
            );
            return;
        }
        self.show(now);
    }
}
