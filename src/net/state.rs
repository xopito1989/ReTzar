//! The whole state of a network game at the start of a turn, which one
//! computer hands to another: to the one whose game went another way, or to
//! the one that comes back without its game open.
use crate::{
    Result,
    map::MapGrid,
    replay::Recording,
    save::Snapshot,
    simulation::Simulation,
    world::{Cheats, MissionWorld},
};
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};

/// The largest state sent, compressed, and what it may hold.
pub const MAX_PACKED: usize = 16 << 20;
const MAX_RAW: u64 = 256 << 20;
/// How much of a state goes in a message, before base64.
pub const PART: usize = 60_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GameState {
    /// The state is that before the orders of this turn.
    pub turn: u64,
    pub snapshot: Snapshot,
    /// The saves leave these out: they belong to the session.
    pub cheats: Cheats,
    /// A player had stopped the game.
    pub paused: bool,
}
impl GameState {
    /// `mission` and `simulation` as the turns leave them, with the
    /// simulation's own fog and streams and nothing of the interface.
    pub fn take(
        turn: u64,
        grid: MapGrid,
        biome: &str,
        mut mission: MissionWorld,
        simulation: Simulation,
        recording: Option<Recording>,
        paused: bool,
    ) -> Self {
        mission.simulation = None;
        Self {
            turn,
            cheats: mission.cheats,
            paused,
            snapshot: Snapshot {
                schema: 1,
                grid,
                biome: biome.to_owned(),
                title: String::new(),
                description: String::new(),
                starting_positions: mission.starting_positions,
                mission,
                simulation,
                source_entries: Default::default(),
                external_entries: Default::default(),
                portraits: Default::default(),
                hud: Default::default(),
                groups: Default::default(),
                health_kept: false,
                idle: 0,
                visual_time: Default::default(),
                flyers: Vec::new(),
                language: crate::lang::current().index(),
                recording,
            },
        }
    }
    pub fn encode(&self) -> Result<Vec<u8>> {
        let mut out = ZlibEncoder::new(Vec::new(), Compression::fast());
        serde_json::to_writer(std::io::BufWriter::new(&mut out), self)?;
        out.flush()?;
        let bytes = out.finish()?;
        if bytes.len() > MAX_PACKED {
            return Err("Stato della partita troppo grande".into());
        }
        Ok(bytes)
    }
    /// The state another computer sent, checked as a save is.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let mut raw = Vec::new();
        ZlibDecoder::new(bytes)
            .take(MAX_RAW + 1)
            .read_to_end(&mut raw)?;
        if raw.len() as u64 > MAX_RAW {
            return Err("Stato della partita troppo grande".into());
        }
        let mut s: Self = serde_json::from_slice(&raw)?;
        s.snapshot.validate()?;
        let m = &mut s.snapshot.mission;
        m.cheats = s.cheats;
        m.starting_positions = s.snapshot.starting_positions;
        m.network = true;
        Ok(s)
    }
}

const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
/// Base64 of URLs, without padding.
pub fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16
            | (c.get(1).copied().unwrap_or(0) as u32) << 8
            | c.get(2).copied().unwrap_or(0) as u32;
        for i in 0..=c.len() {
            out.push(DIGITS[(n >> (18 - 6 * i)) as usize & 63] as char);
        }
    }
    out
}
pub fn unbase64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3 + 2);
    for c in text.as_bytes().chunks(4) {
        if c.len() == 1 {
            return None;
        }
        let mut n = 0u32;
        for i in 0..4 {
            let v = match c.get(i) {
                None => 0,
                Some(b @ b'A'..=b'Z') => b - b'A',
                Some(b @ b'a'..=b'z') => b - b'a' + 26,
                Some(b @ b'0'..=b'9') => b - b'0' + 52,
                Some(b'-') => 62,
                Some(b'_') => 63,
                Some(_) => return None,
            };
            n = n << 6 | v as u32;
        }
        out.extend(&n.to_be_bytes()[1..c.len()]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn base64_comes_back() {
        for n in 0..70usize {
            let bytes: Vec<u8> = (0..n).map(|i| (i * 37 + n) as u8).collect();
            assert_eq!(unbase64(&base64(&bytes)), Some(bytes));
        }
        assert_eq!(base64(b"Tzar"), "VHphcg");
        assert_eq!(unbase64("A"), None);
        assert_eq!(unbase64("A+=="), None);
    }
}
