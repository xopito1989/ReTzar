//! The demos of the original Tzar, `.wdm`: who played, on which map, and
//! every order of every step. Only read, never written.
//!
//! A step is what each player sent (`u16` sender, `u16` length with itself,
//! kind, …) up to `0xffff`, then where the recorder was looking and how many
//! milliseconds the step lasts. In a network game each player also sends the
//! fingerprint of its own world, [`Demo::marks`]: the game compares them to
//! find out that a player has strayed, and so do we.

/// What the files of the original begin with.
pub const MAGIC: &[u8; 4] = b"medt";
/// The header, up to the first step.
const HEADER: usize = 0x1ce0;
const SEATS: usize = 0x12;
const SEAT: usize = 106;
/// The kind of an order that is a fingerprint.
const MARK: u8 = 0x64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    pub name: String,
    pub race: u8,
    pub team: u8,
    pub color: u8,
}

#[derive(Clone, Debug)]
pub struct Demo {
    /// The version of the orders and of the game, as the file has them.
    pub net: u32,
    pub game: u32,
    pub seats: Vec<Seat>,
    /// The ground it was played on, as the game calls it: "grass".
    pub ground: String,
    /// The milliseconds of each step.
    pub steps: Vec<u16>,
    /// The fingerprints of each step, one per player that sent it.
    pub marks: Vec<Vec<u32>>,
    /// The file ends in the middle of a step.
    pub cut: bool,
    /// Where the last whole step ends.
    pub end: usize,
}

/// Why a file is not a demo that can be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// It does not begin as one.
    NotADemo,
    /// Shorter than its own header.
    Truncated,
    /// Made by a version whose files are laid out otherwise.
    Unknown { net: u32, game: u32 },
}

/// What a file begins with is enough to know it is one of these.
pub fn is(data: &[u8]) -> bool {
    data.starts_with(MAGIC)
}

fn u16_at(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?))
}
fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}
fn text(d: &[u8]) -> String {
    let end = d.iter().position(|b| *b == 0).unwrap_or(d.len());
    d[..end].iter().map(|b| *b as char).collect()
}

impl Demo {
    pub fn read(data: &[u8]) -> Result<Demo, Refusal> {
        if !is(data) {
            return Err(Refusal::NotADemo);
        }
        let (Some(net), Some(game)) = (u32_at(data, 4), u32_at(data, 8)) else {
            return Err(Refusal::Truncated);
        };
        // Every demo from 2002 on, of the 1.11 and of the 1.13b, has these.
        if net != 0x20 || game & 0xff != 0x52 {
            return Err(Refusal::Unknown { net, game });
        }
        if data.len() < HEADER {
            return Err(Refusal::Truncated);
        }
        // The first seat is nobody's: the kingdoms count from one.
        let seats = (1..=8)
            .map(|k| &data[SEATS + k * SEAT..][..SEAT])
            .filter(|r| r[0] != 0)
            .map(|r| Seat {
                color: r[5],
                race: r[6],
                team: r[8],
                name: text(&r[14..]),
            })
            .collect();
        let mut demo = Demo {
            net,
            game,
            seats,
            ground: text(&data[0x5a0..0x5e0]),
            steps: Vec::new(),
            marks: Vec::new(),
            cut: false,
            end: HEADER,
        };
        let mut at = HEADER;
        while at < data.len() {
            let Some((next, ms, marks)) = step(data, at) else {
                demo.cut = true;
                break;
            };
            demo.steps.push(ms);
            demo.marks.push(marks);
            at = next;
            demo.end = at;
        }
        Ok(demo)
    }
    /// How long it lasts, in milliseconds.
    pub fn duration(&self) -> u64 {
        self.steps.iter().map(|ms| *ms as u64).sum()
    }
}

/// The step at `at`: where the next one is, its time and its fingerprints.
fn step(d: &[u8], mut at: usize) -> Option<(usize, u16, Vec<u32>)> {
    let mut marks = Vec::new();
    while u16_at(d, at)? != 0xffff {
        let len = u16_at(d, at + 2)? as usize;
        if len < 3 {
            return None;
        }
        let order = d.get(at + 2..at + 2 + len)?;
        if order[2] == MARK && len >= 8 {
            marks.push(u32_at(order, 4)?);
        }
        at += 2 + len;
    }
    Some((at + 8, u16_at(d, at + 6)?, marks))
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        use crate::lang::{fill, t};
        match self {
            Self::NotADemo => f.write_str(t("Replica non riconosciuta")),
            Self::Truncated => f.write_str(t("Replica danneggiata")),
            Self::Unknown { net, game } => f.write_str(&fill(
                "Questa demo è di una versione di Tzar che ReTzar non conosce ({}, {})",
                &[net, game],
            )),
        }
    }
}
impl std::error::Error for Refusal {}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A demo of two players and `steps` steps of 100 ms, each with an
    /// order and the fingerprint of both.
    pub fn made(steps: u32) -> Vec<u8> {
        let mut d = vec![0; HEADER];
        d[..4].copy_from_slice(MAGIC);
        d[4] = 0x20;
        d[8] = 0x52;
        for (k, name) in [(1, "Ana"), (2, "Luis")] {
            let seat = &mut d[SEATS + k * SEAT..][..SEAT];
            (seat[0], seat[5], seat[6], seat[8]) = (1, k as u8, 2, 4);
            seat[14..14 + name.len()].copy_from_slice(name.as_bytes());
        }
        d[0x5a0..0x5a5].copy_from_slice(b"grass");
        for n in 0..steps {
            for player in 1..=2u16 {
                d.extend(player.to_le_bytes());
                d.extend(8u16.to_le_bytes());
                d.extend([MARK, 0]);
                d.extend((1000 + n).to_le_bytes());
            }
            d.extend([1, 0, 5, 0, 7, 9, 9]);
            d.extend([0xff, 0xff, 3, 0, 4, 0, 100, 0]);
        }
        d
    }

    #[test]
    fn a_demo_is_read_whole() {
        let d = Demo::read(&made(3)).unwrap();
        let names: Vec<_> = d.seats.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Ana", "Luis"]);
        assert_eq!((d.ground.as_str(), d.cut), ("grass", false));
        assert_eq!((d.steps.as_slice(), d.duration()), (&[100; 3][..], 300));
        assert_eq!(d.marks, [[1000; 2], [1001; 2], [1002; 2]]);
    }
    #[test]
    fn what_is_no_demo_says_why() {
        let whole = made(3);
        assert_eq!(Demo::read(b"RTZDEMO1").unwrap_err(), Refusal::NotADemo);
        assert_eq!(Demo::read(&whole[..900]).unwrap_err(), Refusal::Truncated);
        let mut other = whole.clone();
        other[4] = 0x1f;
        let why = Demo::read(&other).unwrap_err();
        assert_eq!(
            why,
            Refusal::Unknown {
                net: 0x1f,
                game: 0x52
            }
        );
        // Without its end, up to the last whole step; and no length of a
        // file, nor any byte changed in it, brings the reading down.
        for len in 0..whole.len() {
            if let Ok(d) = Demo::read(&whole[..len]) {
                assert!(d.end <= len && d.cut == (d.end != len));
            }
        }
        for at in 0..whole.len() {
            let mut d = whole.clone();
            d[at] = 0xff;
            let _ = Demo::read(&d);
        }
    }
}
