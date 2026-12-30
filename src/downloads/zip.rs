//! The files of a ZIP, stored or deflated: what the usual programs make. No
//! encryption, no ZIP64 (nothing here comes near 4 GB).
use crate::{Result, invalid, lang::t};
use flate2::{Crc, read::DeflateDecoder};
use std::{
    fs::File,
    io::{BufReader, Read, Seek, SeekFrom, Write},
    path::Path,
};

fn bad() -> Box<dyn std::error::Error + Send + Sync> {
    invalid(t("Il file scaricato è danneggiato"))
}
fn u16_at(b: &[u8], i: usize) -> Result<usize> {
    let b = b.get(i..i + 2).ok_or_else(bad)?;
    Ok(u16::from_le_bytes([b[0], b[1]]).into())
}
fn u32_at(b: &[u8], i: usize) -> Result<u64> {
    Ok(crate::u32_at(b, i).map_err(|_| bad())?.into())
}

#[derive(Clone, Debug)]
pub struct Entry {
    /// As written in the archive, with `/` between folders.
    pub name: String,
    pub size: u64,
    packed: u64,
    deflated: bool,
    crc: u32,
    at: u64,
}
pub struct Zip {
    file: File,
    /// The files; the folders are left out.
    pub entries: Vec<Entry>,
}
impl Zip {
    pub fn open(path: &Path) -> Result<Self> {
        let mut file = File::open(path)?;
        let length = file.metadata()?.len();
        // The last record ends the file, but for a comment.
        let tail = length.min(22 + 0xffff);
        file.seek(SeekFrom::Start(length - tail))?;
        let mut end = Vec::new();
        file.read_to_end(&mut end)?;
        let i = (0..end.len().saturating_sub(21))
            .rev()
            .find(|&i| end[i..].starts_with(b"PK\x05\x06"))
            .ok_or_else(bad)?;
        let end = &end[i..];
        let (count, size, start) = (u16_at(end, 10)?, u32_at(end, 12)?, u32_at(end, 16)?);
        if start + size > length || count == 0xffff {
            return Err(bad());
        }
        file.seek(SeekFrom::Start(start))?;
        let mut table = vec![0; size as usize];
        file.read_exact(&mut table)?;
        let mut entries = Vec::with_capacity(count);
        let mut at = 0;
        for _ in 0..count {
            let e = table.get(at..).ok_or_else(bad)?;
            if !e.starts_with(b"PK\x01\x02") {
                return Err(bad());
            }
            let (flags, method) = (u16_at(e, 8)?, u16_at(e, 10)?);
            let [name, extra, note] = [u16_at(e, 28)?, u16_at(e, 30)?, u16_at(e, 32)?];
            let text = std::str::from_utf8(e.get(46..46 + name).ok_or_else(bad)?);
            at += 46 + name + extra + note;
            let text = text.map_err(|_| bad())?;
            if text.ends_with('/') {
                continue;
            }
            if flags & 1 != 0 || !matches!(method, 0 | 8) {
                return Err(bad());
            }
            entries.push(Entry {
                name: text.into(),
                size: u32_at(e, 24)?,
                packed: u32_at(e, 20)?,
                deflated: method == 8,
                crc: u32_at(e, 16)? as u32,
                at: u32_at(e, 42)?,
            });
        }
        Ok(Self { file, entries })
    }
    /// Writes a file out, checked; `beat` hears of every piece and says
    /// whether to go on.
    pub fn extract(
        &mut self,
        entry: &Entry,
        out: &mut dyn Write,
        beat: &mut dyn FnMut(u64) -> bool,
    ) -> Result<()> {
        self.file.seek(SeekFrom::Start(entry.at))?;
        let mut head = [0; 30];
        self.file.read_exact(&mut head)?;
        if !head.starts_with(b"PK\x03\x04") {
            return Err(bad());
        }
        let skip = u16_at(&head, 26)? + u16_at(&head, 28)?;
        self.file.seek(SeekFrom::Current(skip as i64))?;
        let packed = BufReader::with_capacity(1 << 18, &mut self.file).take(entry.packed);
        let mut data: Box<dyn Read + '_> = if entry.deflated {
            Box::new(DeflateDecoder::new(packed))
        } else {
            Box::new(packed)
        };
        let (mut crc, mut done, mut piece) = (Crc::new(), 0, vec![0; 1 << 18]);
        loop {
            let n = data.read(&mut piece).map_err(|_| bad())?;
            if n == 0 {
                break;
            }
            done += n as u64;
            // No more than it says it holds.
            if done > entry.size {
                return Err(bad());
            }
            crc.update(&piece[..n]);
            out.write_all(&piece[..n])?;
            if !beat(n as u64) {
                return Err(invalid(super::STOPPED));
            }
        }
        if done != entry.size || crc.sum() != entry.crc {
            return Err(bad());
        }
        Ok(())
    }
}
