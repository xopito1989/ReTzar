//! A game being played, as its server sees it: it hands out the turns, waits
//! for who falls behind or loses the link, and mends the games that go
//! another way. The room server and the relay both play on it; it knows
//! nothing of sockets, and its messages wait in [`Table::take`].
//!
//! Every so often each game sends a fingerprint of its state. When they
//! differ, most of them are right (with as many on each side, the host's):
//! one of those hands its whole state to the ones that went another way, and
//! they go on from it. Who comes back after losing the link gets the turns
//! it missed; when they are no longer kept, or the program was closed, it
//! gets another game's state too.
use super::{CHECK_EVERY, ChatTo, FromServer, Member, StatePart, TURN_MS, encode, journal::Note};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
    time::{Duration, Instant},
};

/// The turns a game may fall behind before the others wait for it.
const LAG_LIMIT: u64 = 3 * CHECK_EVERY;
/// How long the others wait for a game that is still opening the map.
const LOAD_LIMIT: Duration = Duration::from_secs(180);
/// How long they wait for a player who lost the link: each time, and in the
/// whole game.
const WAIT: Duration = Duration::from_secs(60);
const WAIT_IN_ALL: Duration = Duration::from_secs(180);
/// A game nobody is at waits this long for its players.
const EMPTY_LIMIT: Duration = Duration::from_secs(900);
/// How long a player is waited for when it was the server that closed: its
/// own player has to open the game and the map again.
const REOPENED_WAIT: Duration = Duration::from_secs(150);
/// The turns kept for who comes back (five minutes), and their size.
const LOG_TURNS: usize = 3000;
const LOG_BYTES: usize = 8 << 20;
/// How long a game has to send its state before another is asked.
const STATE_LIMIT: Duration = Duration::from_secs(30);
/// A game that keeps going another way is mended this many times in
/// [`MEND_SPAN`], then again as they pass.
const MENDS: usize = 8;
const MEND_SPAN: Duration = Duration::from_secs(600);
/// The orders taken for one turn, from all the players.
const TURN_ORDERS: usize = 4096;
/// Those that wait for the turns after it: past them a player's program is
/// out of its mind.
const ORDERS_KEPT: usize = 16 * TURN_ORDERS;

pub type Line = Arc<str>;

struct Player {
    name: String,
    /// It knows of coming back and of states ([`super::ToServer::Hello`]).
    able: bool,
    loaded: bool,
    away: Option<Instant>,
    /// It was here at least once.
    arrived: bool,
    /// How long the others already waited for it.
    waited: Duration,
    /// How long they wait each time.
    wait: Duration,
    /// The number of its last order taken.
    ordered: u64,
    /// The last turn it said to have carried out.
    done: u64,
    /// Nobody waits for it until it catches up.
    behind: bool,
    /// It gets no turns before the state that precedes them.
    deaf: bool,
    /// It has no game that could go on: only another's state helps.
    stale: bool,
    /// Its fingerprints count from this turn.
    judged_from: u64,
    mending: Option<Mending>,
    mended: VecDeque<Instant>,
}
/// A game that waits for another's state.
#[derive(Default)]
struct Mending {
    /// Who was asked, for which turn, when.
    asked: Option<(u32, u64, Instant)>,
}

pub struct Table {
    start: Line,
    players: BTreeMap<u32, Player>,
    /// The host first.
    order: Vec<u32>,
    running: bool,
    since: Instant,
    next: u64,
    due: Instant,
    /// Who gave them, their numbers when they have one.
    pending: Vec<(u32, Option<u64>, serde_json::Value)>,
    /// The last turns, up to `next`.
    log: VecDeque<Line>,
    log_bytes: usize,
    checks: BTreeMap<u64, BTreeMap<u32, u64>>,
    /// The fingerprint taken for right, by turn.
    verdicts: BTreeMap<u64, u64>,
    /// The players were told that a game cannot be mended.
    told: bool,
    empty_since: Option<Instant>,
    /// The game goes on after its server closed, since then.
    reopened: Option<Instant>,
    /// What the server writes down before the messages go out.
    notes: Vec<Note>,
    out: Vec<(u32, Line)>,
}

impl Table {
    /// The game opens for `players` (number, name, able), the host first.
    /// They are all `here`, or come one by one with [`Table::back`].
    pub fn new(
        game: serde_json::Value,
        players: Vec<(u32, String, bool)>,
        here: bool,
        now: Instant,
    ) -> Self {
        let seats = players
            .iter()
            .map(|(id, name, _)| Member {
                id: *id,
                name: name.clone(),
            })
            .collect();
        let mut table = Self {
            start: encode(&FromServer::Start { game, seats }).into(),
            order: players.iter().map(|p| p.0).collect(),
            players: players
                .into_iter()
                .map(|(id, name, able)| {
                    let player = Player {
                        name,
                        able,
                        loaded: false,
                        away: (!here).then_some(now),
                        arrived: here,
                        waited: Duration::ZERO,
                        wait: WAIT,
                        ordered: 0,
                        done: 0,
                        behind: false,
                        deaf: false,
                        stale: false,
                        judged_from: 0,
                        mending: None,
                        mended: VecDeque::new(),
                    };
                    (id, player)
                })
                .collect(),
            running: false,
            since: now,
            next: 0,
            due: now,
            pending: Vec::new(),
            log: VecDeque::new(),
            log_bytes: 0,
            checks: BTreeMap::new(),
            verdicts: BTreeMap::new(),
            told: false,
            empty_since: None,
            reopened: None,
            notes: Vec::new(),
            out: Vec::new(),
        };
        if here {
            for &id in &table.order {
                table.out.push((id, table.start.clone()));
            }
        }
        table
    }
    /// The same game as its server left it when it closed: everybody is
    /// away, and comes back as after losing the link.
    pub(super) fn reopen(
        game: serde_json::Value,
        players: Vec<(u32, String, bool)>,
        notes: Vec<Note>,
        now: Instant,
    ) -> Self {
        let mut table = Self::new(game, players, false, now);
        table.reopened = Some(now);
        for note in notes {
            match note {
                Note::Turn { n, orders, taken } => {
                    table.running = true;
                    table.next = n + 1;
                    let line = encode(&FromServer::Turn { n, orders }).into();
                    table.keep(line);
                    for (id, seq) in taken {
                        if let Some(p) = table.players.get_mut(&id) {
                            p.ordered = seq;
                        }
                    }
                }
                Note::Quit(id) => {
                    table.players.remove(&id);
                    table.order.retain(|&o| o != id);
                }
                Note::Behind(id, on) => {
                    if let Some(p) = table.players.get_mut(&id) {
                        p.behind = on;
                    }
                }
            }
        }
        let next = table.next;
        for p in table.players.values_mut() {
            p.arrived = true;
            p.done = next;
            p.wait = REOPENED_WAIT;
        }
        table
    }
    /// What changed since the last call, to be written before
    /// [`Table::take`]'s messages go out.
    pub(super) fn notes(&mut self) -> Vec<Note> {
        std::mem::take(&mut self.notes)
    }
    /// A turn for who comes back.
    fn keep(&mut self, line: Line) {
        self.log_bytes += line.len();
        self.log.push_back(line);
        while self.log.len() > LOG_TURNS || self.log_bytes > LOG_BYTES {
            let Some(old) = self.log.pop_front() else {
                break;
            };
            self.log_bytes -= old.len();
        }
    }
    /// The messages to send since the last call, in order.
    pub fn take(&mut self) -> Vec<(u32, Line)> {
        std::mem::take(&mut self.out)
    }
    pub fn has(&self, id: u32) -> bool {
        self.players.contains_key(&id)
    }
    pub fn is_away(&self, id: u32) -> bool {
        self.players.get(&id).is_some_and(|p| p.away.is_some())
    }
    /// Nobody plays it any longer, nor will come back in time.
    pub fn over(&self, now: Instant) -> bool {
        self.players.is_empty()
            || self
                .empty_since
                .is_some_and(|t| now.saturating_duration_since(t) > EMPTY_LIMIT)
    }

    fn send(&mut self, id: u32, m: &FromServer) {
        self.out.push((id, encode(m).into()));
    }
    fn tell(&mut self, m: &FromServer, but: Option<u32>, able: bool) {
        let line: Line = encode(m).into();
        for (&id, p) in &self.players {
            if p.away.is_none() && Some(id) != but && (p.able || !able) {
                self.out.push((id, line.clone()));
            }
        }
    }

    /// The player has the game open.
    pub fn loaded(&mut self, id: u32, now: Instant) {
        let running = self.running;
        let Some(p) = self.players.get_mut(&id) else {
            return;
        };
        if p.loaded {
            return;
        }
        p.loaded = true;
        // It opened the game anew while the others play.
        if running && p.deaf && p.mending.is_none() {
            p.mending = Some(Mending::default());
            self.send(id, &FromServer::Go);
        }
        self.tick(now);
    }
    /// An order for the next turn. One that came already, before the link
    /// broke, is not taken twice.
    pub fn order(&mut self, id: u32, seq: u64, data: serde_json::Value) {
        let Some(p) = self.players.get_mut(&id).filter(|_| self.running) else {
            return;
        };
        if seq <= p.ordered || self.pending.len() >= ORDERS_KEPT {
            return;
        }
        p.ordered = seq;
        self.pending.push((id, Some(seq), data));
    }
    pub fn chat(&mut self, id: u32, text: &str, to: Option<ChatTo>, place: Option<[u16; 2]>) {
        let Some(p) = self.players.get(&id) else {
            return;
        };
        if let Some(text) = super::clean_chat(text) {
            let from = p.name.clone();
            let side = to.as_ref().map(|t| t.side);
            let line: Line = encode(&FromServer::Chat {
                from,
                text,
                side,
                place,
            })
            .into();
            for (&other, p) in &self.players {
                if p.away.is_none() && ChatTo::reaches(to.as_ref(), id, other) {
                    self.out.push((other, line.clone()));
                }
            }
        }
    }

    /// A player leaves for good.
    pub fn quit(&mut self, id: u32, now: Instant) {
        let Some(p) = self.players.remove(&id) else {
            return;
        };
        self.order.retain(|&o| o != id);
        self.notes.push(Note::Quit(id));
        self.forget_source(id);
        // Who leaves for good gives up, at the same turn for everybody: the
        // others do not play on against a kingdom nobody orders.
        if self.running
            && let Ok(resign) = serde_json::to_value(super::Order::Resign)
        {
            self.pending.push((id, None, resign));
        }
        self.tell(&FromServer::Gone { id, name: p.name }, None, false);
        self.tick(now);
    }
    /// The link with a player broke.
    pub fn lost(&mut self, id: u32, now: Instant) {
        let Some(p) = self.players.get_mut(&id) else {
            return;
        };
        if !p.able {
            return self.quit(id, now);
        }
        if p.away.is_some() {
            return;
        }
        p.away = Some(now);
        // It may have got another's state only in part.
        if let Some(m) = &mut p.mending {
            m.asked = None;
        }
        let wait = if p.behind {
            0
        } else {
            p.wait.min(WAIT_IN_ALL.saturating_sub(p.waited)).as_secs()
        };
        if wait == 0 && !p.behind {
            self.notes.push(Note::Behind(id, true));
            p.behind = true;
        }
        let name = p.name.clone();
        self.forget_source(id);
        self.tell(&FromServer::Away { name, wait }, None, true);
        self.tick(now);
    }
    /// A player is back, with the turns before `next`; whether there was
    /// a place for it.
    pub fn back(&mut self, id: u32, next: Option<u64>, now: Instant) -> bool {
        // The computer that was the server went off before its last turns
        // were on the disk: the game goes on from those of the first player.
        if let Some(n) = next.filter(|&n| n > self.next)
            && self.reopened.is_some()
            && self.players.values().all(|p| p.away.is_some())
        {
            self.running = true;
            self.next = n;
            self.log.clear();
            self.log_bytes = 0;
            for p in self.players.values_mut() {
                p.done = n;
            }
        }
        let (running, turn, kept) = (self.running, self.next, self.log.len() as u64);
        let start = self.start.clone();
        let Some(p) = self.players.get_mut(&id) else {
            return false;
        };
        if let Some(since) = p.away.take()
            && !p.behind
        {
            // Its server's closing is not its own fault.
            if p.wait == WAIT {
                p.waited += now.saturating_duration_since(since);
            }
        }
        p.wait = WAIT;
        self.empty_since = None;
        let name = p.name.clone();
        let open = next.is_some();
        // The turns it lacks, when they are still kept.
        let missed = next
            .filter(|&n| !p.stale && n <= turn && n + kept >= turn)
            .map(|n| (kept - (turn - n)) as usize);
        let returns = std::mem::replace(&mut p.arrived, true);
        let orders = p.ordered;
        if returns {
            self.out
                .push((id, encode(&FromServer::Resumed { open, orders }).into()));
        }
        if !open {
            // Its fingerprints of before mean nothing any more.
            p.loaded = false;
            p.deaf = running;
            p.stale = running;
            p.behind |= running;
            p.mending = None;
            self.out.push((id, start));
        } else if running {
            self.out.push((id, encode(&FromServer::Go).into()));
            match missed {
                Some(from) => self
                    .out
                    .extend(self.log.iter().skip(from).map(|l| (id, l.clone()))),
                None => {
                    p.deaf = true;
                    p.stale = true;
                    p.behind = true;
                    p.mending = Some(Mending::default());
                }
            }
        }
        if returns {
            self.tell(&FromServer::Back { name }, Some(id), true);
        }
        // After its server closed it does not know who else is missing.
        if self.reopened.is_some() {
            let missing: Vec<FromServer> = (self.players.values())
                .filter_map(|p| {
                    let gone = now.saturating_duration_since(p.away.filter(|_| !p.behind)?);
                    let wait = p.wait.min(WAIT_IN_ALL.saturating_sub(p.waited));
                    let wait = wait.saturating_sub(gone).as_secs();
                    (wait > 0).then(|| FromServer::Away { name: p.name.clone(), wait })
                })
                .collect();
            for m in missing {
                self.send(id, &m);
            }
        }
        self.tick(now);
        true
    }

    /// A game's fingerprint before the orders of `turn`.
    pub fn check(&mut self, id: u32, turn: u64, hash: u64, now: Instant) {
        let next = self.next;
        let Some(p) = self.players.get_mut(&id) else {
            return;
        };
        if turn > next || p.mending.is_some() || p.deaf || turn < p.judged_from {
            return;
        }
        p.done = p.done.max(turn);
        if p.behind && p.done + 2 * CHECK_EVERY >= next {
            p.behind = false;
            self.notes.push(Note::Behind(id, false));
        }
        if turn + 10 * LAG_LIMIT < next {
            return;
        }
        match self.verdicts.get(&turn) {
            Some(&right) => {
                if right != hash {
                    self.astray(id, turn, now);
                }
            }
            None => {
                self.checks.entry(turn).or_default().insert(id, hash);
                self.judge(turn, false, now);
            }
        }
        let keep = next.saturating_sub(10 * LAG_LIMIT);
        self.checks.retain(|&t, _| t >= keep);
        self.verdicts.retain(|&t, _| t >= keep);
    }
    /// Which fingerprint of `turn` is the right one, once everybody who
    /// keeps up sent its own (or `anyway`).
    fn judge(&mut self, turn: u64, anyway: bool, now: Instant) {
        let Some(checks) = self.checks.get(&turn) else {
            return;
        };
        let missing = self.players.iter().any(|(id, p)| {
            p.away.is_none()
                && !p.behind
                && !p.deaf
                && p.mending.is_none()
                && turn >= p.judged_from
                && !checks.contains_key(id)
        });
        if missing && !anyway {
            return;
        }
        let mut votes: BTreeMap<u64, usize> = BTreeMap::new();
        for &hash in checks.values() {
            *votes.entry(hash).or_default() += 1;
        }
        let most = votes.values().copied().max().unwrap_or(0);
        let right = self
            .order
            .iter()
            .filter_map(|id| checks.get(id))
            .chain(checks.values())
            .copied()
            .find(|h| votes[h] == most);
        let Some(right) = right else {
            return;
        };
        let astray: Vec<u32> = checks
            .iter()
            .filter(|&(_, &h)| h != right)
            .map(|(&id, _)| id)
            .collect();
        self.checks.remove(&turn);
        self.verdicts.insert(turn, right);
        for id in astray {
            self.astray(id, turn, now);
        }
    }
    /// The game of `id` went another way.
    fn astray(&mut self, id: u32, turn: u64, now: Instant) {
        let sources = self
            .players
            .iter()
            .any(|(&o, p)| o != id && p.able && p.mending.is_none());
        let Some(p) = self.players.get_mut(&id) else {
            return;
        };
        if p.mending.is_some() {
            return;
        }
        while p
            .mended
            .front()
            .is_some_and(|&t| now.saturating_duration_since(t) > MEND_SPAN)
        {
            p.mended.pop_front();
        }
        if p.able && sources && p.mended.len() < MENDS {
            p.mending = Some(Mending::default());
            for checks in self.checks.values_mut() {
                checks.remove(&id);
            }
            self.mend(now);
        } else if !std::mem::replace(&mut self.told, true) {
            self.tell(&FromServer::Desync { turn }, None, false);
        }
    }

    /// Ask a sound game for its state, for those who wait for one.
    fn mend(&mut self, now: Instant) {
        if !self.running {
            return;
        }
        for p in self.players.values_mut() {
            if let Some(m) = &mut p.mending
                && m.asked
                    .is_some_and(|(_, _, at)| now.saturating_duration_since(at) > STATE_LIMIT)
            {
                m.asked = None;
            }
        }
        let waiting: Vec<u32> = self
            .players
            .iter()
            .filter(|(_, p)| {
                p.away.is_none() && p.mending.as_ref().is_some_and(|m| m.asked.is_none())
            })
            .map(|(&id, _)| id)
            .collect();
        if waiting.is_empty() {
            return;
        }
        let Some(source) = self.sound() else {
            // Nobody has the game any longer, nor may bring it back. The
            // players of a server that closed find it again one by one.
            let reopened = (self.reopened)
                .is_some_and(|t| now.saturating_duration_since(t) < EMPTY_LIMIT);
            let hope = self
                .players
                .values()
                .any(|p| !p.stale && (p.away.is_some() && p.loaded || reopened));
            for id in waiting {
                let p = self.players.get_mut(&id).unwrap();
                if !p.stale {
                    p.mending = None;
                    self.send(id, &FromServer::Keep);
                } else if !hope {
                    self.end(id, "La partita è finita", now);
                }
            }
            return;
        };
        let turn = self.next;
        self.send(source, &FromServer::StateWanted { turn });
        for id in waiting {
            self.send(id, &FromServer::Resync { turn });
            let p = self.players.get_mut(&id).unwrap();
            p.deaf = false;
            p.mending = Some(Mending {
                asked: Some((source, turn, now)),
            });
        }
    }
    /// Whose state to ask for: the one that keeps up and needed mending
    /// least.
    fn sound(&self) -> Option<u32> {
        self.order
            .iter()
            .filter_map(|&id| {
                let p = &self.players[&id];
                let fit = p.able && p.loaded && p.away.is_none() && !p.stale && p.mending.is_none();
                fit.then_some((p.behind, p.mended.len(), id))
            })
            .min_by_key(|&(behind, mended, _)| (behind, mended))
            .map(|(_, _, id)| id)
    }
    /// The game cannot go on for `id`.
    fn end(&mut self, id: u32, reason: &str, now: Instant) {
        self.send(
            id,
            &FromServer::Lost {
                reason: reason.into(),
            },
        );
        self.quit(id, now);
    }
    /// Who waits for the state of `id` needs another's.
    fn forget_source(&mut self, id: u32) {
        for p in self.players.values_mut() {
            if let Some(m) = &mut p.mending
                && m.asked.is_some_and(|(from, _, _)| from == id)
            {
                m.asked = None;
            }
        }
    }
    /// A part of the state `id` was asked for, passed on to who waits.
    pub fn state(&mut self, id: u32, part: StatePart, now: Instant) {
        if part.parts == 0 || part.part >= part.parts || part.parts > 1024 {
            return;
        }
        let line: Line = encode(&FromServer::State(part.clone())).into();
        for (&to, p) in &mut self.players {
            let Some((from, turn, at)) = p.mending.as_mut().and_then(|m| m.asked.as_mut()) else {
                continue;
            };
            if *from != id || *turn != part.turn {
                continue;
            }
            *at = now;
            self.out.push((to, line.clone()));
            if part.part + 1 == part.parts {
                p.mending = None;
                p.mended.push_back(now);
                p.judged_from = part.turn;
                p.done = part.turn;
                p.behind = true;
                p.stale = false;
            }
        }
    }

    /// Hand out the turns that are due.
    pub fn tick(&mut self, now: Instant) {
        // Who is away too long is not waited for any more.
        let mut late = Vec::new();
        for (&id, p) in &mut self.players {
            if let Some(since) = p.away
                && !p.behind
                && now.saturating_duration_since(since)
                    >= p.wait.min(WAIT_IN_ALL.saturating_sub(p.waited))
            {
                if p.wait == WAIT {
                    p.waited += now.saturating_duration_since(since);
                }
                p.behind = true;
                self.notes.push(Note::Behind(id, true));
                late.push(p.name.clone());
            }
        }
        for name in late {
            self.tell(&FromServer::Away { name, wait: 0 }, None, true);
        }
        let here = self
            .players
            .values()
            .any(|p| p.away.is_none() && (p.loaded || !self.running));
        if self.players.values().all(|p| p.away.is_some()) {
            self.empty_since.get_or_insert(now);
        }
        if !self.running {
            let all = self
                .players
                .values()
                .all(|p| p.loaded || p.behind && p.away.is_some());
            let late = now.saturating_duration_since(self.since) > LOAD_LIMIT;
            if !here || !(all || late) || self.players.is_empty() {
                return;
            }
            self.running = true;
            self.due = now;
            self.tell(&FromServer::Go, None, false);
        }
        self.mend(now);
        if !here {
            // The game stands still until somebody comes back.
            self.due = now + Duration::from_millis(TURN_MS);
            return;
        }
        // Fingerprints that did not arrive hold nothing up.
        if let Some((&turn, _)) = self.checks.first_key_value()
            && turn + LAG_LIMIT < self.next
        {
            self.judge(turn, true, now);
        }
        let mut sent = 0;
        let mut taken = BTreeMap::new();
        while self.due <= now && sent < 50 {
            let slowest = self
                .players
                .values()
                .filter(|p| !p.behind && p.mending.is_none())
                .map(|p| p.done)
                .min()
                .unwrap_or(self.next);
            if self.next > slowest + LAG_LIMIT {
                // Wait for the slowest game, without saving up turns.
                self.due = now + Duration::from_millis(TURN_MS);
                break;
            }
            let n = self.next;
            let orders: Vec<_> = self
                .pending
                .drain(..self.pending.len().min(TURN_ORDERS))
                .map(|(id, seq, data)| {
                    if let Some(seq) = seq {
                        taken.insert(id, seq);
                    }
                    (id, data)
                })
                .collect();
            self.notes.push(Note::Turn {
                n,
                orders: orders.clone(),
                taken: std::mem::take(&mut taken).into_iter().collect(),
            });
            let line: Line = encode(&FromServer::Turn { n, orders }).into();
            for (&id, p) in &self.players {
                if p.away.is_none() && !p.deaf {
                    self.out.push((id, line.clone()));
                }
            }
            self.keep(line);
            self.next += 1;
            self.due += Duration::from_millis(TURN_MS);
            sent += 1;
        }
        if self.due + Duration::from_secs(2) < now {
            self.due = now;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A game as small as a number: each turn mixes its orders into it.
    struct Fake {
        id: u32,
        able: bool,
        state: u64,
        applied: u64,
        received: u64,
        turns: VecDeque<(u64, Vec<(u32, serde_json::Value)>)>,
        hold: Option<u64>,
        wanted: Vec<u64>,
        started: bool,
        go: bool,
        lost: bool,
        mute: bool,
        heard: Vec<FromServer>,
    }
    impl Fake {
        fn new(id: u32, able: bool) -> Self {
            Self {
                id,
                able,
                state: 1,
                applied: 0,
                received: 0,
                turns: VecDeque::new(),
                hold: None,
                wanted: Vec::new(),
                started: false,
                go: false,
                lost: false,
                mute: false,
                heard: Vec::new(),
            }
        }
        fn count(&self, f: impl Fn(&FromServer) -> bool) -> usize {
            self.heard.iter().filter(|m| f(m)).count()
        }
    }
    struct World {
        table: Table,
        games: BTreeMap<u32, Fake>,
        now: Instant,
        ordered: u64,
    }
    impl World {
        fn new(able: &[bool]) -> Self {
            let now = Instant::now();
            let ids: Vec<(u32, bool)> = (1..).zip(able.iter().copied()).collect();
            let players = ids.iter().map(|&(i, a)| (i, format!("P{i}"), a)).collect();
            Self {
                table: Table::new(json!({"map": 1}), players, true, now),
                games: ids.iter().map(|&(i, a)| (i, Fake::new(i, a))).collect(),
                now,
                ordered: 0,
            }
        }
        fn deliver(&mut self) {
            for (id, line) in self.table.take() {
                let g = self.games.get_mut(&id).unwrap();
                assert!(!g.lost, "messaggio a chi non c'è");
                let m: FromServer = serde_json::from_str(&line).unwrap();
                match &m {
                    FromServer::Start { .. } => g.started = true,
                    FromServer::Go => g.go = true,
                    FromServer::Turn { n, orders } => {
                        assert_eq!(*n, g.received, "turno saltato da {id}");
                        g.received += 1;
                        g.turns.push_back((*n, orders.clone()));
                    }
                    FromServer::Resync { turn } => {
                        g.received = *turn;
                        g.hold = Some(*turn);
                    }
                    FromServer::Keep => g.hold = None,
                    FromServer::StateWanted { turn } => g.wanted.push(*turn),
                    FromServer::State(p) => {
                        if p.part + 1 == p.parts && g.hold == Some(p.turn) {
                            g.state = p.data.parse().unwrap();
                            g.applied = p.turn;
                            g.turns.retain(|t| t.0 >= p.turn);
                            g.hold = None;
                        }
                    }
                    _ => {}
                }
                if !matches!(m, FromServer::Turn { .. }) {
                    g.heard.push(m);
                }
            }
        }
        /// `n` turns of real time.
        fn run(&mut self, n: usize) {
            for _ in 0..n {
                self.now += Duration::from_millis(TURN_MS);
                self.table.tick(self.now);
                self.deliver();
                for g in self.games.values_mut() {
                    if g.lost || !g.started {
                        continue;
                    }
                    self.table.loaded(g.id, self.now);
                    for _ in 0..10 {
                        if g.wanted.contains(&g.applied) && !g.mute {
                            g.wanted.retain(|&t| t != g.applied);
                            for part in 0..3 {
                                self.table.state(
                                    g.id,
                                    StatePart {
                                        turn: g.applied,
                                        part,
                                        parts: 3,
                                        data: g.state.to_string(),
                                    },
                                    self.now,
                                );
                            }
                        }
                        if g.hold.is_some_and(|h| g.applied >= h)
                            || g.turns.front().is_none_or(|t| t.0 != g.applied)
                        {
                            break;
                        }
                        let (n, orders) = g.turns.pop_front().unwrap();
                        if n % CHECK_EVERY == 0 {
                            self.table.check(g.id, n, g.state, self.now);
                        }
                        for (id, o) in orders {
                            // Who left gives up: a word, not a number.
                            g.state = g.state.wrapping_mul(31).wrapping_add(id as u64)
                                ^ o.as_u64().unwrap_or(1 << 40);
                        }
                        g.state = g
                            .state
                            .wrapping_mul(6_364_136_223_846_793_005)
                            .wrapping_add(n);
                        g.applied += 1;
                    }
                }
                self.deliver();
            }
        }
        fn order(&mut self, id: u32, v: u64) {
            self.ordered += 1;
            self.table.order(id, self.ordered, json!(v));
        }
        fn drop_link(&mut self, id: u32) {
            self.table.lost(id, self.now);
            // What was on its way is lost with the link.
            self.table.out.retain(|m| m.0 != id);
            self.games.get_mut(&id).unwrap().lost = true;
            self.deliver();
        }
        fn come_back(&mut self, id: u32, open: bool) {
            let g = self.games.get_mut(&id).unwrap();
            let next = open.then_some(g.received);
            if !open {
                *g = Fake::new(id, true);
            }
            g.lost = false;
            assert!(self.table.back(id, next, self.now));
            self.deliver();
        }
        /// All of them at the same turn with the same state.
        fn agree(&mut self, ids: &[u32]) {
            self.run(60);
            let g: Vec<_> = ids.iter().map(|i| &self.games[i]).collect();
            for x in &g {
                assert_eq!(
                    (x.applied, x.state),
                    (g[0].applied, g[0].state),
                    "partita {}",
                    x.id
                );
                assert_eq!(x.applied, self.table.next);
            }
        }
    }

    /// The server closes and another takes the game up from what it wrote.
    fn reopened(w: &mut World, notes: Vec<Note>) {
        let players = w.games.values().map(|g| (g.id, format!("P{}", g.id), g.able)).collect();
        w.table = Table::reopen(json!({"map": 1}), players, notes, w.now);
        for g in w.games.values_mut() {
            g.lost = true;
        }
    }
    #[test]
    fn a_game_goes_on_after_its_server_closed() {
        for lose in [0, 7] {
            let mut w = World::new(&[true; 3]);
            w.run(50);
            w.order(2, 9);
            w.run(30);
            let mut notes = w.table.notes();
            notes.truncate(notes.len() - lose);
            reopened(&mut w, notes);
            w.run(20);
            // The host's own program was the server: it has nothing left.
            w.come_back(2, true);
            assert_eq!(
                w.games[&2].count(|m| matches!(m, FromServer::Away { wait, .. } if *wait > 60)),
                2,
                "si sa chi manca ancora"
            );
            w.run(100);
            w.come_back(3, true);
            w.come_back(1, false);
            w.run(20);
            w.order(1, 4);
            w.agree(&[1, 2, 3]);
            assert!(w.table.next > 80);
        }
    }
    #[test]
    fn a_server_that_closed_while_the_map_opened() {
        let mut w = World::new(&[true; 2]);
        let notes = w.table.notes();
        w.table.take();
        reopened(&mut w, notes);
        w.come_back(1, false);
        w.come_back(2, true);
        w.games.get_mut(&2).unwrap().started = true;
        w.agree(&[1, 2]);
    }

    #[test]
    fn a_game_that_goes_another_way_is_mended() {
        for players in 2..=5u32 {
            let mut w = World::new(&vec![true; players as usize]);
            w.run(33);
            for time in 0..3 {
                w.order(1, 7 + time);
                w.games.get_mut(&players).unwrap().state ^= 0x55;
                w.run(25);
                w.order(players, 3);
                w.agree(&(1..=players).collect::<Vec<_>>());
            }
            for g in w.games.values() {
                assert_eq!(g.count(|m| matches!(m, FromServer::Desync { .. })), 0);
                let mended = g.count(|m| matches!(m, FromServer::Resync { .. }));
                assert_eq!(mended, if g.id == players { 3 } else { 0 });
            }
        }
    }

    /// Of two games the host's is right; of three, the two that agree.
    #[test]
    fn most_games_are_right() {
        let mut w = World::new(&[true; 3]);
        w.run(30);
        w.games.get_mut(&1).unwrap().state = 9;
        w.run(60);
        assert_eq!(
            w.games[&1].count(|m| matches!(m, FromServer::Resync { .. })),
            1
        );
        w.agree(&[1, 2, 3]);
        // All three at once.
        for (i, g) in &mut w.games {
            g.state ^= *i as u64;
        }
        w.agree(&[1, 2, 3]);
    }

    #[test]
    fn a_short_cut_costs_no_turn() {
        let mut w = World::new(&[true; 3]);
        w.run(50);
        w.drop_link(2);
        w.order(1, 5);
        w.run(300);
        // The others wait where they are.
        assert!(w.table.next <= 50 + LAG_LIMIT + CHECK_EVERY + 1);
        assert!(
            w.games[&1]
                .heard
                .iter()
                .any(|m| matches!(m, FromServer::Away { name, wait: 60 } if name == "P2"))
        );
        w.come_back(2, true);
        w.agree(&[1, 2, 3]);
        assert_eq!(
            w.games[&2].count(|m| matches!(m, FromServer::Resync { .. })),
            0
        );
        assert_eq!(
            w.games[&1].count(|m| matches!(m, FromServer::Back { .. })),
            1
        );
    }

    #[test]
    fn after_a_minute_the_others_go_on_and_it_may_still_return() {
        let mut w = World::new(&[true; 3]);
        w.run(50);
        w.drop_link(1);
        w.run(1000);
        w.order(2, 8);
        w.agree(&[2, 3]);
        assert!(w.table.next > 300);
        w.come_back(1, true);
        w.agree(&[1, 2, 3]);
        // Longer than the turns kept: with another's state.
        w.drop_link(1);
        w.run(LOG_TURNS + 700);
        w.come_back(1, true);
        w.agree(&[1, 2, 3]);
        assert_eq!(
            w.games[&1].count(|m| matches!(m, FromServer::Resync { .. })),
            1
        );
    }

    #[test]
    fn a_closed_program_takes_the_game_up_again() {
        let mut w = World::new(&[true; 2]);
        w.run(140);
        w.order(2, 11);
        w.run(10);
        w.drop_link(2);
        w.run(30);
        w.come_back(2, false);
        w.agree(&[1, 2]);
        assert!(w.games[&2].started && w.games[&2].go);
        // Also when it closes before the game began.
        let mut w = World::new(&[true; 2]);
        w.deliver();
        w.drop_link(2);
        w.run(20);
        assert!(!w.table.running);
        w.come_back(2, false);
        w.agree(&[1, 2]);
    }

    /// The game asked for its state leaves, loses the link or keeps quiet:
    /// another is asked.
    #[test]
    fn another_game_gives_the_state_when_the_first_does_not() {
        for how in 0..3 {
            let mut w = World::new(&[true; 3]);
            w.run(45);
            for g in w.games.values_mut() {
                g.mute = true;
            }
            w.games.get_mut(&3).unwrap().state = 4;
            w.run(40);
            let asked = |g: &Fake| g.count(|m| matches!(m, FromServer::StateWanted { .. })) > 0;
            let source = *w.games.iter().find(|(_, g)| asked(g)).unwrap().0;
            let other = 3 - source;
            w.games.get_mut(&other).unwrap().mute = false;
            match how {
                0 => {
                    w.table.quit(source, w.now);
                    w.games.get_mut(&source).unwrap().lost = true;
                }
                1 => w.drop_link(source),
                _ => {}
            }
            if how == 2 {
                // The quiet one is asked again only if it is still the best;
                // sooner or later it answers.
                w.run(310);
                w.games.get_mut(&source).unwrap().mute = false;
                w.run(310);
                w.agree(&[1, 2, 3]);
            } else {
                w.run(620);
                w.agree(&[other, 3]);
            }
        }
    }

    #[test]
    fn everybody_may_be_away_for_a_while() {
        let mut w = World::new(&[true; 2]);
        w.run(75);
        w.drop_link(1);
        w.drop_link(2);
        let turn = w.table.next;
        w.run(2000);
        assert_eq!(w.table.next, turn);
        assert!(!w.table.over(w.now));
        w.come_back(2, true);
        w.run(100);
        w.come_back(1, true);
        w.agree(&[1, 2]);
        w.drop_link(1);
        w.drop_link(2);
        w.run(9100);
        assert!(w.table.over(w.now));
    }

    /// Who closed the program and finds nobody who has the game is told so.
    #[test]
    fn a_game_nobody_has_is_over() {
        let mut w = World::new(&[true; 2]);
        w.run(75);
        w.drop_link(2);
        w.run(10);
        w.table.quit(1, w.now);
        w.games.get_mut(&1).unwrap().lost = true;
        w.come_back(2, false);
        w.run(10);
        assert_eq!(
            w.games[&2].count(|m| matches!(m, FromServer::Lost { .. })),
            1
        );
        assert!(w.table.over(w.now));
    }

    /// Who was waiting for a state when the last other player left goes on
    /// with its own game.
    #[test]
    fn a_game_left_alone_goes_on() {
        let mut w = World::new(&[true; 2]);
        w.run(45);
        w.games.get_mut(&1).unwrap().mute = true;
        w.games.get_mut(&2).unwrap().state = 4;
        w.run(40);
        assert!(w.games[&2].hold.is_some());
        w.table.quit(1, w.now);
        w.games.get_mut(&1).unwrap().lost = true;
        w.agree(&[2]);
    }

    /// Orders sent again after the link broke are carried out once, in the
    /// order they were given.
    #[test]
    fn an_order_sent_twice_is_taken_once() {
        let mut w = World::new(&[true; 2]);
        w.run(20);
        let orders = |w: &mut World| -> Vec<u64> {
            w.now += Duration::from_millis(TURN_MS);
            w.table.tick(w.now);
            let lines = w.table.out.iter().filter(|(to, _)| *to == 1);
            let given = lines.filter_map(|(_, l)| match serde_json::from_str(l).unwrap() {
                FromServer::Turn { orders, .. } => Some(orders),
                _ => None,
            });
            given.flatten().map(|(_, o)| o.as_u64().unwrap()).collect()
        };
        w.table.order(2, 1, json!(10));
        w.table.order(2, 2, json!(20));
        w.table.lost(2, w.now);
        w.games.get_mut(&2).unwrap().lost = true;
        assert_eq!(orders(&mut w), [10, 20]);
        w.table.out.retain(|m| m.0 != 2);
        w.deliver();
        // It never heard that the second one arrived.
        w.come_back(2, true);
        let told = w.games[&2].heard.iter().find_map(|m| match m {
            FromServer::Resumed { orders, .. } => Some(*orders),
            _ => None,
        });
        assert_eq!(told, Some(2));
        w.table.order(2, 2, json!(20));
        w.table.order(2, 3, json!(30));
        w.table.order(2, 3, json!(30));
        assert_eq!(orders(&mut w), [30]);
    }
    /// More orders than a turn takes wait for the next ones: none is lost.
    #[test]
    fn orders_past_a_turn_wait_for_the_next() {
        let mut w = World::new(&[true; 2]);
        w.run(20);
        let n = TURN_ORDERS + 10;
        for v in 0..n {
            w.order(1, v as u64);
        }
        let mut given = Vec::new();
        for _ in 0..2 {
            w.now += Duration::from_millis(TURN_MS);
            w.table.tick(w.now);
            for (to, line) in w.table.take() {
                if let (2, FromServer::Turn { orders, .. }) = (to, serde_json::from_str(&line).unwrap()) {
                    given.extend(orders.into_iter().map(|(_, o)| o.as_u64().unwrap()));
                }
            }
        }
        assert_eq!(given, (0..n as u64).collect::<Vec<_>>());
    }

    /// Games that do not know of all this are treated as they always were.
    #[test]
    fn older_games_play_as_before() {
        let mut w = World::new(&[true, false]);
        w.run(45);
        w.games.get_mut(&2).unwrap().state = 4;
        w.run(100);
        for g in w.games.values() {
            assert_eq!(g.count(|m| matches!(m, FromServer::Desync { .. })), 1);
            assert_eq!(g.count(|m| matches!(m, FromServer::Resync { .. })), 0);
        }
        w.drop_link(2);
        w.run(100);
        assert_eq!(
            w.games[&1].count(|m| matches!(m, FromServer::Gone { .. })),
            1
        );
        w.agree(&[1]);
        let mut w = World::new(&[false, true]);
        w.run(45);
        w.drop_link(2);
        w.run(20);
        assert!(w.games[&1].heard.iter().all(|m| !matches!(
            m,
            FromServer::Away { .. } | FromServer::Resumed { .. } | FromServer::Back { .. }
        )));
        assert!(!w.games[&1].able);
    }
}
