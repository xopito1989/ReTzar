//! HD packs: folders of pictures that take the place of the original art,
//! at [`SCALE`] times its size, chosen in «Pacchetto HD» of the «GRAFICA»
//! page. A pack lives in `hd-packs/<folder>/` beside the settings, with a
//! `pack.ini` and its pictures named after the archive's, in capitals:
//! `IMAGES/BUILDING/EURO CASTLE.RLE.png` for the sheet `IMAGES/BUILDING/EURO
//! CASTLE.RLE`, twice its size; a sheet with kingdom colours in its light
//! greys, with `<NAME>.PLAYER.png`, the mask of those parts. See
//! `docs/hd-packs.md`.
//!
//! A sheet may also be a compact one, `<NAME>.hds` ([`Art`]): each frame
//! trimmed and packed on its own, so that a unit which starts a new movement
//! during a battle reads only the frames of that movement. `retzar-tools
//! --hd-compact` makes them from the PNG ones.
//!
//! `RETZAR_HD` (a pack folder) and `RETZAR_HD_TERRAIN` (`0` or `1`) take
//! the place of the settings.
use crate::bitmap::Bitmap;
use crate::{Result, invalid};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

/// How many times larger a pack's pictures are than the originals.
pub const SCALE: u32 = 2;
/// The folder of the packs, beside the settings.
pub const FOLDER: &str = "hd-packs";

/// A pack's `pack.ini`, `[pack]`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pack {
    /// Its folder in [`FOLDER`], the name the settings keep.
    pub folder: String,
    pub name: String,
    pub author: String,
    pub license: String,
    pub description: String,
    /// Whether it has the ground atlases.
    pub terrain: bool,
}

/// The packs in `root`'s [`FOLDER`] that ReTzar can draw, by name.
pub fn packs(root: &Path) -> Vec<Pack> {
    let mut packs: Vec<Pack> = std::fs::read_dir(root.join(FOLDER))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let folder = e.file_name().to_str()?.to_owned();
            let ini = crate::assets::Ini::parse(&std::fs::read(e.path().join("pack.ini")).ok()?);
            let get = |k: &str| ini.get("pack", k).unwrap_or("").trim().to_owned();
            let scale = get("scale").parse().unwrap_or(SCALE);
            (scale == SCALE).then(|| Pack {
                name: Some(get("name"))
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| folder.clone()),
                author: get("author"),
                license: get("license"),
                description: get("description"),
                terrain: get("terrain") == "1",
                folder,
            })
        })
        .collect();
    packs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    packs
}

/// The pack drawn by the next scene loaded, and whether its ground too.
static ACTIVE: RwLock<Option<(PathBuf, bool)>> = RwLock::new(None);

/// Chooses the pack for the scenes loaded from now on: `folder` in `root`'s
/// [`FOLDER`], none when empty; its ground atlases if `terrain`.
pub fn select(root: &Path, folder: &str, terrain: bool) {
    let chosen = (!folder.is_empty())
        .then(|| packs(root).into_iter().find(|p| p.folder == folder))
        .flatten()
        .map(|p| (root.join(FOLDER).join(&p.folder), terrain && p.terrain));
    if let Ok(mut active) = ACTIVE.write() {
        *active = chosen;
    }
}

/// The folder of the pack drawn.
pub fn dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("RETZAR_HD") {
        return Some(PathBuf::from(dir));
    }
    ACTIVE.read().ok()?.as_ref().map(|(dir, _)| dir.clone())
}

/// Whether the scene drawn uses a pack: it is then shown in true colour and
/// with all its pixels, whatever the settings of the original art say.
pub fn active() -> bool {
    std::env::var_os("RETZAR_HD").is_some() || ACTIVE.read().is_ok_and(|a| a.is_some())
}

/// Whether the pack drawn takes the place of the ground too.
pub fn terrain() -> bool {
    match std::env::var_os("RETZAR_HD_TERRAIN") {
        Some(v) => v == "1",
        None => ACTIVE
            .read()
            .ok()
            .and_then(|a| a.as_ref().map(|(_, t)| *t))
            .unwrap_or(false),
    }
}

/// The first bytes of a compact sheet.
const MAGIC: &[u8; 8] = b"RTZHDS1\0";
/// The kingdom mask's picture, beside its sheet.
const PLAYER: &str = ".PLAYER";

/// One frame of a compact sheet: where its trimmed picture lies in the band,
/// and its PNG with the one of its kingdom mask (empty when it has none).
#[derive(Clone, Copy, Debug)]
struct Band {
    at: [u32; 4],
    colour: (usize, usize),
    mask: (usize, usize),
}
#[derive(Debug)]
enum Store {
    /// A PNG of the whole sheet, and of its kingdom mask.
    Whole(Bitmap, Option<Bitmap>),
    /// Bands of `height` rows, each read on its own.
    Bands {
        height: u32,
        bands: Vec<Band>,
        data: Vec<u8>,
    },
}
/// A sheet of the pack drawn, at [`SCALE`] times the original's size.
#[derive(Debug)]
pub struct Art {
    pub width: u32,
    pub height: u32,
    store: Store,
}
impl Art {
    /// The sheet `name` of the pack drawn, for an original of `width ×
    /// height`: none if the pack lacks it, or has it at another size.
    pub fn open(name: &str, width: u32, height: u32) -> Option<Arc<Self>> {
        let dir = dir()?;
        let name = name.to_ascii_uppercase();
        // The sheets last used: a battle asks for the same few again and
        // again. Compact ones only, small enough to keep.
        type Recent = Vec<(PathBuf, Arc<Art>)>;
        static RECENT: Mutex<Recent> = Mutex::new(Vec::new());
        const KEPT: usize = 48;
        let compact = dir.join(format!("{name}.hds"));
        let fits = |a: &Art| a.width == width * SCALE && a.height == height * SCALE;
        if let Ok(mut recent) = RECENT.lock()
            && let Some(i) = recent.iter().position(|(p, _)| *p == compact)
        {
            let found = recent.remove(i);
            recent.push(found.clone());
            return Some(found.1).filter(|a| fits(a));
        }
        if let Ok(data) = std::fs::read(&compact) {
            let art = Arc::new(Self::compact(data).ok()?);
            if let Ok(mut recent) = RECENT.lock() {
                if recent.len() >= KEPT {
                    recent.remove(0);
                }
                recent.push((compact, art.clone()));
            }
            return Some(art).filter(|a| fits(a));
        }
        let png = |suffix: &str| {
            let data = std::fs::read(dir.join(format!("{name}{suffix}.png"))).ok()?;
            Bitmap::decode_png(&data).ok()
        };
        let colour = png("")?;
        let mask = png(PLAYER).filter(|m| m.width == colour.width && m.height == colour.height);
        Some(Arc::new(Self {
            width: colour.width,
            height: colour.height,
            store: Store::Whole(colour, mask),
        }))
        .filter(|a| fits(a))
    }
    /// Reads the table of a compact sheet; its pictures stay packed.
    fn compact(data: Vec<u8>) -> Result<Self> {
        let bad = || invalid("Foglio HD compatto non valido");
        if !data.starts_with(MAGIC) {
            return Err(bad());
        }
        let word = |i: usize| -> Result<u32> {
            let b = data.get(8 + i * 4..12 + i * 4).ok_or_else(bad)?;
            Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        };
        let (width, total, height, count) = (word(0)?, word(1)?, word(2)?, word(3)? as usize);
        if width == 0
            || height == 0
            || width > 1 << 15
            || total > 1 << 20
            || count != total.div_ceil(height) as usize
        {
            return Err(bad());
        }
        let mut at = 8 + (4 + count * 6) * 4;
        let mut bands = Vec::with_capacity(count);
        for i in 0..count {
            let w = |k: usize| word(4 + i * 6 + k);
            let (rect, colour, mask) = ([w(0)?, w(1)?, w(2)?, w(3)?], w(4)?, w(5)?);
            if rect[0].checked_add(rect[2]).is_none_or(|r| r > width)
                || rect[1].checked_add(rect[3]).is_none_or(|b| b > height)
            {
                return Err(bad());
            }
            let mut part = |len: u32| {
                let range = (at, at + len as usize);
                at = range.1;
                range
            };
            let (colour, mask) = (part(colour), part(mask));
            bands.push(Band {
                at: rect,
                colour,
                mask,
            });
        }
        if at > data.len() {
            return Err(bad());
        }
        Ok(Self {
            width,
            height: total,
            store: Store::Bands {
                height,
                bands,
                data,
            },
        })
    }
    /// A compact sheet of `colour` (and its kingdom mask), in bands of
    /// `height` rows, each trimmed to what it shows.
    pub fn to_compact(colour: &Bitmap, mask: Option<&Bitmap>, height: u32) -> Result<Vec<u8>> {
        let (width, total) = (colour.width, colour.height);
        if height == 0 || mask.is_some_and(|m| m.width != width || m.height != total) {
            return Err(invalid("Foglio HD: misure non valide"));
        }
        let count = total.div_ceil(height);
        let mut out = MAGIC.to_vec();
        for v in [width, total, height, count] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        let mut body = Vec::new();
        for band in 0..count {
            let top = band * height;
            let rows = height.min(total - top);
            let (mut x0, mut y0, mut x1, mut y1) = (width, rows, 0, 0);
            for y in 0..rows {
                for x in 0..width {
                    if colour.rgba[(((top + y) * width + x) * 4 + 3) as usize] != 0 {
                        (x0, y0) = (x0.min(x), y0.min(y));
                        (x1, y1) = (x1.max(x + 1), y1.max(y + 1));
                    }
                }
            }
            if x1 == 0 {
                out.extend_from_slice(&[0; 24]);
                continue;
            }
            let (w, h) = (x1 - x0, y1 - y0);
            let picture = colour.crop(x0, top + y0, w, h)?.to_compact_png()?;
            let mask = match mask {
                Some(m) => {
                    let m = m.crop(x0, top + y0, w, h)?;
                    if m.rgba.chunks_exact(4).any(|p| p[0] != 0) {
                        m.to_compact_png()?
                    } else {
                        Vec::new()
                    }
                }
                None => Vec::new(),
            };
            for v in [x0, y0, w, h, picture.len() as u32, mask.len() as u32] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            body.extend_from_slice(&picture);
            body.extend_from_slice(&mask);
        }
        out.extend_from_slice(&body);
        Ok(out)
    }
    /// The part of the sheet at (`x`, `y`), and of its kingdom mask.
    pub fn rect(&self, x: u32, y: u32, w: u32, h: u32) -> Option<(Bitmap, Option<Bitmap>)> {
        if x + w > self.width || y + h > self.height {
            return None;
        }
        match &self.store {
            Store::Whole(colour, mask) => Some((
                colour.crop(x, y, w, h).ok()?,
                match mask {
                    Some(m) => Some(m.crop(x, y, w, h).ok()?),
                    None => None,
                },
            )),
            Store::Bands {
                height,
                bands,
                data,
            } => {
                let empty = || Bitmap {
                    width: w,
                    height: h,
                    rgba: vec![0; (w * h * 4) as usize],
                };
                let (mut colour, mut mask) = (empty(), None);
                for i in y / height..(y + h).div_ceil(*height) {
                    let band = bands[i as usize];
                    let origin = [band.at[0] as i64, (i * height + band.at[1]) as i64];
                    let mut paint = |range: (usize, usize), out: &mut Bitmap| -> Option<()> {
                        if range.0 == range.1 {
                            return Some(());
                        }
                        let p = Bitmap::decode_png(&data[range.0..range.1]).ok()?;
                        let left = origin[0].max(x as i64);
                        let right = (origin[0] + p.width as i64).min((x + w) as i64);
                        if left >= right {
                            return Some(());
                        }
                        let len = (right - left) as usize * 4;
                        for row in 0..p.height as i64 {
                            let to = origin[1] + row - y as i64;
                            if (0..h as i64).contains(&to) {
                                let from = ((row * p.width as i64 + left - origin[0]) * 4) as usize;
                                let to = ((to * w as i64 + left - x as i64) * 4) as usize;
                                out.rgba[to..to + len].copy_from_slice(&p.rgba[from..from + len]);
                            }
                        }
                        Some(())
                    };
                    paint(band.colour, &mut colour)?;
                    if band.mask.0 != band.mask.1 {
                        paint(band.mask, mask.get_or_insert_with(empty))?;
                    }
                }
                Some((colour, mask))
            }
        }
    }
    /// Whether it marks its kingdom parts.
    pub fn has_mask(&self) -> bool {
        match &self.store {
            Store::Whole(_, mask) => mask.is_some(),
            Store::Bands { bands, .. } => bands.iter().any(|b| b.mask.0 != b.mask.1),
        }
    }
    /// The whole sheet.
    pub fn whole(&self) -> Option<Bitmap> {
        self.rect(0, 0, self.width, self.height).map(|p| p.0)
    }
}

/// A kingdom's colour for each brightness of the light greys, darkest first.
pub type Shades = Vec<(f32, [f32; 3])>;
fn luma(p: &[u8]) -> u32 {
    (p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000
}
/// The shades of a kingdom, read from an original as stored (`greys`) and in
/// that kingdom's colours.
pub fn shades(greys: &Bitmap, coloured: &Bitmap) -> Shades {
    let mut shades: BTreeMap<u32, ([u32; 3], u32)> = BTreeMap::new();
    for (g, c) in greys
        .rgba
        .chunks_exact(4)
        .zip(coloured.rgba.chunks_exact(4))
    {
        if g[3] != 0 && g[..3] != c[..3] {
            let e = shades.entry(luma(g)).or_insert(([0; 3], 0));
            for k in 0..3 {
                e.0[k] += c[k] as u32;
            }
            e.1 += 1;
        }
    }
    shades
        .into_iter()
        .map(|(l, (sum, n))| (l as f32, sum.map(|v| v as f32 / n as f32)))
        .collect()
}
/// Gives the kingdom parts of `picture`, marked by `mask`, the colour of
/// their brightness among `shades`.
pub fn dye(picture: &mut Bitmap, mask: &Bitmap, shades: &Shades) {
    if shades.is_empty() {
        return;
    }
    let colour = |l: f32| -> [f32; 3] {
        match shades.iter().position(|&(rl, _)| rl >= l) {
            Some(0) => shades[0].1,
            None => shades[shades.len() - 1].1,
            Some(i) => {
                let ((l0, c0), (l1, c1)) = (shades[i - 1], shades[i]);
                let t = ((l - l0) / (l1 - l0).max(1.)).clamp(0., 1.);
                std::array::from_fn(|k| c0[k] + (c1[k] - c0[k]) * t)
            }
        }
    };
    for (p, m) in picture
        .rgba
        .chunks_exact_mut(4)
        .zip(mask.rgba.chunks_exact(4))
    {
        let weight = m[0] as f32 / 255.;
        if weight > 0. {
            let c = colour(luma(p) as f32);
            for k in 0..3 {
                p[k] = (p[k] as f32 + (c[k] - p[k] as f32) * weight).round() as u8;
            }
        }
    }
}

/// A picture of light (a fire, an explosion) is drawn by adding it to the
/// map, so what it doesn't light must be black to the last pixel. The network
/// that repainted the packs' pictures left there what it leaves at the edges
/// of any picture: a grey line round the sheet, ripples round the flames and
/// a fall in the transparency, which added to the ground show as a square.
/// The original tells where there is light and how much: the repainted pixel
/// keeps its own drawing and colour and gives no more light than the original
/// ones it stands for, with a quarter of margin for its finer detail.
pub fn keep_dark(hd: &mut Bitmap, original: &Bitmap) {
    /// In 256ths of the original's light.
    const MARGIN: u32 = 320;
    let (w, h) = (original.width as usize, original.height as usize);
    if w < 3 || h < 3 || hd.width as usize % w != 0 || hd.height as usize % h != 0 {
        return;
    }
    let light: Vec<u32> = original
        .rgba
        .chunks_exact(4)
        .enumerate()
        .map(|(k, p)| {
            let (x, y) = (k % w, k / w);
            let (low, high) = (p[..3].iter().min(), p[..3].iter().max());
            let (low, high) = (low.map_or(0, |v| *v), high.map_or(0, |v| *v));
            // The faint grey frame of the cells of some of the sheets is no
            // light of the fire.
            let edge = x == 0 || y == 0 || x == w - 1 || y == h - 1;
            if p[3] == 0 || edge && high - low < 12 {
                0
            } else {
                high.into()
            }
        })
        .collect();
    let [sx, sy] = [hd.width as usize / w, hd.height as usize / h];
    let width = hd.width as usize;
    // The two originals a repainted pixel lies between, on each axis.
    let near = |v: usize, scale: usize, size: usize| {
        let at = v / scale;
        let other = if 2 * (v % scale) + 1 < scale {
            at.saturating_sub(1)
        } else {
            (at + 1).min(size - 1)
        };
        [at, other]
    };
    for (k, p) in hd.rgba.chunks_exact_mut(4).enumerate() {
        let (xs, ys) = (near(k % width, sx, w), near(k / width, sy, h));
        let most = (ys.iter())
            .flat_map(|y| xs.iter().map(move |x| y * w + x))
            .map(|at| light[at])
            .max()
            .unwrap_or(0);
        let limit = (most * MARGIN / 256).min(255);
        let has = p[..3].iter().copied().max().unwrap_or(0) as u32;
        if has > limit {
            for c in &mut p[..3] {
                *c = (*c as u32 * limit / has) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_compact_sheet_gives_back_every_frame() {
        // Three frames of 6×4, the second empty, the third with a kingdom
        // part.
        let (w, h) = (6u32, 12u32);
        let mut colour = Bitmap {
            width: w,
            height: h,
            rgba: vec![0; (w * h * 4) as usize],
        };
        let mut mask = colour.clone();
        for (x, y, c) in [(1, 1, 200), (4, 2, 90), (0, 8, 250), (5, 11, 30)] {
            let at = ((y * w + x) * 4) as usize;
            colour.rgba[at..at + 4].copy_from_slice(&[c, c / 2, 7, 255 - c / 3]);
        }
        mask.rgba.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        let at = ((8 * w) * 4) as usize;
        mask.rgba[at..at + 3].fill(255);
        let data = Art::to_compact(&colour, Some(&mask), 4).unwrap();
        let art = Art::compact(data.clone()).unwrap();
        assert_eq!(art.whole().unwrap().rgba, colour.rgba);
        let (second, none) = art.rect(0, 4, w, 4).unwrap();
        assert!(second.rgba.iter().all(|&v| v == 0) && none.is_none());
        // A part across two frames, and off the left edge of the trimmed one.
        let (part, _) = art.rect(3, 2, 3, 8).unwrap();
        assert_eq!(part.rgba, colour.crop(3, 2, 3, 8).unwrap().rgba);
        let (_, m) = art.rect(0, 8, w, 4).unwrap();
        assert_eq!(m.unwrap().rgba[..8], [255, 255, 255, 255, 0, 0, 0, 255]);
        assert!(art.rect(0, 9, w, 4).is_none());
        for cut in [4, 20, 50, data.len() - 1] {
            assert!(Art::compact(data[..cut].to_vec()).is_err());
        }
    }
    #[test]
    fn packs_are_read_from_their_manifests() {
        let root = std::env::temp_dir().join(format!("retzar-hd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let write = |folder: &str, ini: &str| {
            let dir = root.join(FOLDER).join(folder);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("pack.ini"), ini).unwrap();
        };
        write(
            "b",
            "[pack]\nname = Beta\nterrain = 1\nlicense = CC-BY-4.0\n",
        );
        write("a", "[pack]\nname = alpha\n");
        write("big", "[pack]\nname = Four times\nscale = 4\n");
        std::fs::create_dir_all(root.join(FOLDER).join("no manifest")).unwrap();
        let found = packs(&root);
        let names: Vec<_> = found.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["alpha", "Beta"]);
        assert!(found[1].terrain && found[1].license == "CC-BY-4.0");
        select(&root, "b", false);
        assert!(dir().is_some_and(|d| d.ends_with("b")) || std::env::var_os("RETZAR_HD").is_some());
        select(&root, "", true);
        let _ = std::fs::remove_dir_all(&root);
    }
    #[test]
    fn a_repainted_light_shows_no_square() {
        // An original cell: its faint grey frame, black, and a flame.
        let (w, h) = (8, 8);
        let mut original = Bitmap {
            width: w,
            height: h,
            rgba: [0, 0, 0, 255].repeat((w * h) as usize),
        };
        for y in 0..h {
            for x in 0..w {
                let at = ((y * w + x) * 4) as usize;
                if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                    original.rgba[at..at + 3].fill(24);
                } else if (3..5).contains(&x) && (3..5).contains(&y) {
                    original.rgba[at..at + 3].copy_from_slice(&[200, 120, 40]);
                }
            }
        }
        // Repainted: grey at the edges, less opaque there, a halo inside.
        let mut hd = Bitmap {
            width: 2 * w,
            height: 2 * h,
            rgba: [20, 18, 18, 255].repeat((4 * w * h) as usize),
        };
        for y in 0..16usize {
            for x in 0..16usize {
                let at = (y * 16 + x) * 4;
                if x == 0 || y == 0 || x == 15 || y == 15 {
                    hd.rgba[at..at + 4].copy_from_slice(&[156, 156, 156, 135]);
                } else if (6..10).contains(&x) && (6..10).contains(&y) {
                    hd.rgba[at..at + 4].copy_from_slice(&[220, 110, 30, 255]);
                }
            }
        }
        keep_dark(&mut hd, &original);
        for y in 0..16usize {
            for x in 0..16usize {
                let at = (y * 16 + x) * 4;
                let p = &hd.rgba[at..at + 3];
                if (6..10).contains(&x) && (6..10).contains(&y) {
                    assert_eq!(p, [220, 110, 30], "the flame stays");
                } else if !(5..11).contains(&x) || !(5..11).contains(&y) {
                    assert_eq!(p, [0, 0, 0], "{x},{y}");
                }
            }
        }
    }
}
