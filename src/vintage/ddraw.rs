//! The DirectDraw the program draws with: surfaces of 16 bits (5-6-5) in its
//! own memory, one of them the screen.
use super::machine::{Done, Machine};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
pub struct Surface {
    pub size: [u32; 2],
    pub bits: u32,
    /// The surface it flips with.
    back: u32,
    key: Option<u32>,
}
#[derive(Clone, Debug)]
pub struct Screen {
    pub size: [u32; 2],
    pub surfaces: BTreeMap<u32, Surface>,
    /// The one shown.
    pub primary: u32,
    /// How many times it was shown anew.
    pub shown: u64,
    /// What was drawn without DirectDraw, 5-6-5.
    pub pixels: Vec<u16>,
    tables: BTreeMap<String, u32>,
}
impl Default for Screen {
    fn default() -> Self {
        Self {
            size: [1024, 768],
            surfaces: BTreeMap::new(),
            primary: 0,
            shown: 0,
            pixels: Vec::new(),
            tables: BTreeMap::new(),
        }
    }
}

/// The arguments of each method, without the object.
const DRAW: [u32; 24] = [
    2, 0, 0, 0, 3, 4, 3, 2, 4, 4, 0, 2, 1, 2, 1, 1, 1, 1, 1, 0, 2, 5, 2, 3,
];
const SURFACE: [u32; 40] = [
    2, 0, 0, 1, 1, 5, 3, 5, 2, 2, 3, 2, 2, 1, 1, 1, 2, 1, 1, 2, 1, 1, 1, 2, 0, 4, 1, 0, 1, 2, 2, 1,
    1, 5, 1, 2, 1, 1, 1, 2,
];
const CLIPPER: [u32; 9] = [2, 0, 0, 3, 1, 2, 1, 2, 2];
const PALETTE: [u32; 7] = [2, 0, 0, 1, 4, 3, 4];

const FAIL: u32 = 0x8000_4005;
const NO_INTERFACE: u32 = 0x8000_4002;

impl Machine {
    fn object(&mut self, kind: &str) -> Done<u32> {
        let table = match self.sys.screen.tables.get(kind) {
            Some(t) => *t,
            None => {
                let methods = match kind {
                    "draw" => &DRAW[..],
                    "surface" => &SURFACE,
                    "clipper" => &CLIPPER,
                    _ => &PALETTE,
                };
                let t = self.sys.heap.take(4 * 64, 16).ok_or("no memory")?;
                for n in 0..methods.len() as u32 {
                    let to = self.host(&format!("com:{kind}:{n}"));
                    self.w32(t + 4 * n, to)?;
                }
                self.sys.screen.tables.insert(kind.into(), t);
                t
            }
        };
        let o = self.sys.heap.take(32, 16).ok_or("no memory")?;
        self.w32(o, table)?;
        Ok(o)
    }
    pub(super) fn create_draw(&mut self, out: u32) -> Done<u32> {
        let o = self.object("draw")?;
        self.w32(out, o)?;
        Ok(0)
    }
    fn surface(&mut self, size: [u32; 2]) -> Done<u32> {
        let o = self.object("surface")?;
        let len = size[0].max(1) * size[1].max(1) * 2;
        let bits = self.sys.heap.take(len, 4096).ok_or("no memory")?;
        let clean = self.cpu.mem.slice_mut(bits, len).ok_or("no memory")?;
        clean.fill(0);
        let s = Surface {
            size,
            bits,
            back: 0,
            key: None,
        };
        self.sys.screen.surfaces.insert(o, s);
        Ok(o)
    }
    fn known(&self, o: u32) -> Done<Surface> {
        (self.sys.screen.surfaces.get(&o).copied()).ok_or_else(|| format!("surface {o:#x}"))
    }
    fn pixel_format(&mut self, at: u32) -> Done<()> {
        for (n, v) in [32, 0x40, 0, 16, 0xf800, 0x7e0, 0x1f, 0]
            .into_iter()
            .enumerate()
        {
            self.w32(at + 4 * n as u32, v)?;
        }
        Ok(())
    }
    fn describe(&mut self, at: u32, s: Surface, caps: u32) -> Done<()> {
        self.w32(at + 4, 0x100f)?;
        self.w32(at + 8, s.size[1])?;
        self.w32(at + 12, s.size[0])?;
        self.w32(at + 16, s.size[0] * 2)?;
        self.w32(at + 36, s.bits)?;
        self.pixel_format(at + 72)?;
        self.w32(at + 104, caps)
    }
    fn rect(&self, at: u32, s: Surface) -> Done<[i32; 4]> {
        if at == 0 {
            return Ok([0, 0, s.size[0] as i32, s.size[1] as i32]);
        }
        let mut r = [0; 4];
        for (n, v) in r.iter_mut().enumerate() {
            *v = self.r32(at + 4 * n as u32)? as i32;
        }
        Ok(r)
    }
    /// The pixels shown, 5-6-5, row by row.
    pub fn picture(&self) -> Option<([u32; 2], Vec<u16>)> {
        let screen = &self.sys.screen;
        if let Some(s) = screen.surfaces.get(&screen.primary) {
            let bytes = self.cpu.mem.slice(s.bits, s.size[0] * s.size[1] * 2)?;
            let v = bytes.chunks_exact(2);
            return Some((
                s.size,
                v.map(|c| u16::from_le_bytes([c[0], c[1]])).collect(),
            ));
        }
        (!screen.pixels.is_empty()).then(|| (screen.size, screen.pixels.clone()))
    }
    fn blit(
        &mut self,
        to: u32,
        d: [i32; 4],
        from: Option<(u32, [i32; 4], bool)>,
        fill: u16,
    ) -> Done<()> {
        let t = self.known(to)?;
        let (w, h) = (d[2] - d[0], d[3] - d[1]);
        let source = match from {
            Some((o, r, keyed)) => {
                let s = self.known(o)?;
                Some((s, r, if keyed { s.key } else { None }))
            }
            None => None,
        };
        // The view scrolls by copying the surface over itself, so what is
        // read must not be what was just written.
        let mut put = Vec::new();
        for y in d[1].max(0)..d[3].min(t.size[1] as i32) {
            for x in d[0].max(0)..d[2].min(t.size[0] as i32) {
                let mut v = fill;
                if let Some((s, r, key)) = source {
                    let sx = r[0] + (x - d[0]) * (r[2] - r[0]) / w;
                    let sy = r[1] + (y - d[1]) * (r[3] - r[1]) / h;
                    if sx < 0 || sy < 0 || sx >= s.size[0] as i32 || sy >= s.size[1] as i32 {
                        continue;
                    }
                    let a = s.bits + 2 * (sy as u32 * s.size[0] + sx as u32);
                    v = self.cpu.mem.r16(a).ok_or("blit")?;
                    if key == Some(v as u32) {
                        continue;
                    }
                }
                let a = t.bits + 2 * (y as u32 * t.size[0] + x as u32);
                put.push((a, v));
            }
        }
        for (a, v) in put {
            self.cpu.mem.w16(a, v).ok_or("blit")?;
        }
        if to == self.sys.screen.primary {
            self.sys.screen.shown += 1;
        }
        Ok(())
    }
    /// The method `n` of an object: what it answers, and its arguments.
    pub(super) fn com(&mut self, kind: &str, n: usize) -> Done<(u32, u32)> {
        let a = |k: u32| self.arg(k);
        let this = a(0)?;
        let (value, args) = match kind {
            "draw" => (self.draw(n, this)?, DRAW[n]),
            "surface" => (self.on_surface(n, this)?, SURFACE[n]),
            "clipper" => (0, CLIPPER[n]),
            _ => (0, PALETTE[n]),
        };
        Ok((value, args + 1))
    }
    fn draw(&mut self, n: usize, this: u32) -> Done<u32> {
        let a = [self.arg(1)?, self.arg(2)?, self.arg(3)?, self.arg(4)?];
        Ok(match n {
            0 => {
                self.w32(a[1], this)?;
                0
            }
            1 | 2 => 1,
            4 => {
                let o = self.object("clipper")?;
                self.w32(a[1], o)?;
                0
            }
            5 => {
                let o = self.object("palette")?;
                self.w32(a[2], o)?;
                0
            }
            6 => {
                let (flags, caps) = (self.r32(a[0] + 4)?, self.r32(a[0] + 104)?);
                let main = caps & 0x200 != 0;
                let size = if main || flags & 6 != 6 {
                    self.sys.screen.size
                } else {
                    [self.r32(a[0] + 12)?, self.r32(a[0] + 8)?]
                };
                let o = self.surface(size)?;
                if main {
                    self.sys.screen.primary = o;
                    if flags & 0x20 != 0 {
                        let back = self.surface(size)?;
                        if let Some(s) = self.sys.screen.surfaces.get_mut(&o) {
                            s.back = back;
                        }
                    }
                }
                self.w32(a[1], o)?;
                0
            }
            8 => {
                // The modes: 16 bits, of the sizes the program knows.
                let (context, f) = (a[2], a[3]);
                let d = super::machine::SCRATCH + 0x800;
                for size in [[640, 480], [800, 600], [1024, 768], [1280, 1024]] {
                    self.w32(d, 108)?;
                    let s = Surface {
                        size,
                        bits: 0,
                        back: 0,
                        key: None,
                    };
                    self.describe(d, s, 0)?;
                    self.w32(d + 24, 60)?;
                    if self.call(f, &[d, context])? == 0 {
                        break;
                    }
                }
                0
            }
            11 => {
                for at in &a[..2] {
                    if *at != 0 {
                        let size = self.r32(*at)?.min(1024);
                        (self.cpu.mem.slice_mut(*at + 4, size.saturating_sub(4)))
                            .ok_or("caps")?
                            .fill(0);
                    }
                }
                0
            }
            12 => {
                let s = Surface {
                    size: self.sys.screen.size,
                    bits: 0,
                    back: 0,
                    key: None,
                };
                self.describe(a[0], s, 0)?;
                0
            }
            15 => {
                self.w32(a[0], 60)?;
                0
            }
            21 => {
                self.sys.screen.size = [a[0], a[1]];
                if a[2] == 16 { 0 } else { FAIL }
            }
            23 => {
                for at in &a[1..3] {
                    if *at != 0 {
                        self.w32(*at, 16 << 20)?;
                    }
                }
                0
            }
            3 | 10 | 16..=20 | 22 => 0,
            _ => FAIL,
        })
    }
    fn on_surface(&mut self, n: usize, this: u32) -> Done<u32> {
        let a = [
            self.arg(1)?,
            self.arg(2)?,
            self.arg(3)?,
            self.arg(4)?,
            self.arg(5)?,
        ];
        Ok(match n {
            0 => {
                // Other versions of the same object, but nothing of 3D.
                let first = self.r32(a[0])?;
                let known = [0x6c14_db81, 0x5780_5885, 0xda04_4e00, 0x0b2b_8630].contains(&first);
                self.w32(a[1], if known { this } else { 0 })?;
                if known { 0 } else { NO_INTERFACE }
            }
            1 | 2 => 1,
            5 => {
                let t = self.known(this)?;
                let to = self.rect(a[0], t)?;
                if a[3] & 0x400 != 0 {
                    let v = self.r32(a[4] + 80)? as u16;
                    self.blit(this, to, None, v)?;
                } else {
                    let s = self.known(a[1])?;
                    let r = self.rect(a[2], s)?;
                    self.blit(this, to, Some((a[1], r, a[3] & 0x8000 != 0)), 0)?;
                }
                0
            }
            7 => {
                let s = self.known(a[2])?;
                let r = self.rect(a[3], s)?;
                let (x, y) = (a[0] as i32, a[1] as i32);
                let to = [x, y, x + r[2] - r[0], y + r[3] - r[1]];
                self.blit(this, to, Some((a[2], r, a[4] & 1 != 0)), 0)?;
                0
            }
            11 => {
                let front = self.known(this)?;
                if front.back != 0 {
                    let back = self.known(front.back)?;
                    let all = &mut self.sys.screen.surfaces;
                    if let Some(s) = all.get_mut(&this) {
                        s.bits = back.bits;
                    }
                    if let Some(s) = all.get_mut(&front.back) {
                        s.bits = front.bits;
                    }
                }
                self.sys.screen.shown += 1;
                0
            }
            12 => {
                let back = self.known(this)?.back;
                self.w32(a[1], back)?;
                if back == 0 { FAIL } else { 0 }
            }
            14 => {
                self.w32(a[0], 0x840)?;
                0
            }
            21 => {
                self.pixel_format(a[0])?;
                0
            }
            22 | 25 => {
                let s = self.known(this)?;
                let at = if n == 22 { a[0] } else { a[1] };
                self.describe(at, s, 0x840)?;
                if n == 25 && a[0] != 0 {
                    let r = self.rect(a[0], s)?;
                    let off = 2 * (r[1] * s.size[0] as i32 + r[0]);
                    self.w32(at + 36, s.bits + off as u32)?;
                }
                0
            }
            29 => {
                let key = if a[1] == 0 {
                    None
                } else {
                    Some(self.r32(a[1])?)
                };
                if a[0] & 8 != 0
                    && let Some(s) = self.sys.screen.surfaces.get_mut(&this)
                {
                    s.key = key;
                }
                0
            }
            32 => {
                if this == self.sys.screen.primary {
                    self.sys.screen.shown += 1;
                }
                0
            }
            3 | 13 | 18 | 23 | 24 | 26..=28 | 31 | 37 | 38 => 0,
            _ => FAIL,
        })
    }
}
