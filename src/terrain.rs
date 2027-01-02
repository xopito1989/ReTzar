use crate::{
    Result,
    assets::{GameAssets, Ini, legacy_text},
    bitmap::Bitmap,
    invalid,
    map::MapGrid,
};
use std::collections::BTreeMap;

pub struct Sheet {
    pub name: String,
    pub image: Bitmap,
    pub columns: usize,
    pub rows: usize,
    /// Additional temporal pages; all share the base page's UV coordinates.
    pub frames: Vec<Bitmap>,
    /// HD pack with its ground ([`crate::hd::terrain`]): the page and its frames at
    /// [`crate::world::HD_SCALE`] times the size, drawn in their place.
    pub hd: Option<Bitmap>,
    pub hd_frames: Vec<Bitmap>,
    /// `hd` compressed for the graphics card, in its place.
    pub packed: Option<crate::bc7::Blocks>,
    /// Its tiles have holes, through which the water under them is seen
    /// ([`Terrain::under`]).
    pub over: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Tile {
    pub sheet: usize,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub auxiliary: u16,
}
pub struct Terrain {
    pub biome: String,
    pub clouds: bool,
    pub rain: bool,
    pub snow: bool,
    /// `[colors] selection`: colour of the selection corners (gold on snow).
    pub selection: [u8; 3],
    pub sheets: Vec<Sheet>,
    pairs: BTreeMap<(u16, u16), usize>,
    /// A composed tile depends on the cell code and on its position modulo
    /// every uniform atlas and the coast variant pattern (x & 1, y & 2).
    period: [usize; 2],
    prepared: BTreeMap<(u16, usize, usize), Tile>,
    animated: BTreeMap<(u16, usize, usize), Vec<Tile>>,
    /// The sea under the transitions with holes in its place.
    under: BTreeMap<(u16, usize, usize), Tile>,
    /// Minimap colours of `[minidatargb]`: the eight terrain types, trees
    /// and cliffs.
    mini: [Option<[u8; 3]>; 8],
    mini_tree: [u8; 3],
    mini_cliff: [u8; 3],
}
/// The biome named in a mission header (`grass`, `snow`, `desert`, …).
pub fn biome_of(header: &[u8]) -> Result<String> {
    Ok(legacy_text(
        header
            .get(0xd6..0x116)
            .ok_or_else(|| invalid("Missing map biome"))?
            .split(|b| *b == 0)
            .next()
            .unwrap_or_default(),
    )
    .trim()
    .to_ascii_lowercase())
}
fn lcm(a: usize, b: usize) -> usize {
    let (mut x, mut y) = (a, b);
    while y != 0 {
        (x, y) = (y, x % y);
    }
    a / x * b
}
/// The terrains the archives hold, by their folder in lower case.
pub fn biomes(assets: &GameAssets) -> Vec<String> {
    assets
        .names()
        .iter()
        .filter_map(|n| {
            n.strip_prefix("IMAGES/TERRAIN/")?
                .strip_suffix(".TERRAIN.INI")
        })
        .map(str::to_ascii_lowercase)
        .collect()
}
/// The name of a terrain of [`crate::assets::TERRAINS`], which are only in
/// English there; none for the original's own.
pub fn added_name(biome: &str) -> Option<&'static str> {
    let name = match biome {
        "autumn" => "Autunno",
        "bloodwater" => "Rive del male",
        "desert2" => "Valle desertica",
        "grass2" => "Prateria (nuova)",
        "plateau" => "Altopiano",
        "snow2" => "Inverno (nuovo)",
        "wasteland" => "Terre desolate",
        _ => return None,
    };
    Some(crate::lang::t(name))
}
/// The INI of a biome (`IMAGES/TERRAIN/<biome>.TERRAIN.INI`).
fn biome_ini(assets: &GameAssets, biome: &str) -> Result<Ini> {
    if biome.is_empty() || !biome.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(invalid("Invalid map biome"));
    }
    Ok(Ini::parse(
        &assets.get(&format!("IMAGES/TERRAIN/{biome}.TERRAIN.INI"))?,
    ))
}
/// The weather a biome allows (`[terrain] clouds`, `rain`, `snow`), which
/// the simulation needs without the terrain's pictures.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Climate {
    pub clouds: bool,
    pub rain: bool,
    pub snow: bool,
}
impl Climate {
    pub fn load(assets: &GameAssets, biome: &str) -> Result<Self> {
        Ok(Self::from_ini(&biome_ini(assets, biome)?))
    }
    fn from_ini(ini: &Ini) -> Self {
        Self {
            clouds: ini.get("terrain", "clouds") == Some("1"),
            rain: ini.get("terrain", "rain") == Some("1"),
            snow: ini.get("terrain", "snow") == Some("1"),
        }
    }
}
impl Terrain {
    pub fn from_header(assets: &GameAssets, header: &[u8]) -> Result<Self> {
        Self::load(assets, &biome_of(header)?)
    }
    pub fn load(assets: &GameAssets, biome: &str) -> Result<Self> {
        let ini = biome_ini(assets, biome)?;
        let dir = ini.get("terrain", "dir").unwrap_or(biome);
        let mut sheets = Vec::new();
        let mut pairs = BTreeMap::new();
        for (key, file) in ini.entries("terrainfiles") {
            if key.len() != 2 || !key.bytes().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let size = ini
                .get("terrainsize", key)
                .or_else(|| ini.get("terrainsize", file.trim_end_matches(".bmp")));
            let Some(size) = size else {
                continue;
            };
            let dims: Vec<usize> = size
                .split(',')
                .filter_map(|n| n.trim().parse().ok())
                .collect();
            if dims.len() < 2 || dims[0] == 0 || dims[1] == 0 {
                return Err(invalid("Invalid terrain atlas grid"));
            }
            let name = format!("IMAGES/TERRAIN/{dir}/{file}");
            let at = sheets
                .iter()
                .position(|s: &Sheet| {
                    s.name.eq_ignore_ascii_case(&name) && s.columns == dims[0] && s.rows == dims[1]
                })
                .unwrap_or(sheets.len());
            if at == sheets.len() {
                let source = Bitmap::decode(&assets.get(&name)?, false)?;
                let hd_source = crate::hd::terrain()
                    .then(|| crate::world::hd_picture(&name, source.width, source.height))
                    .flatten();
                let width = dims[0] as u32 * 32;
                let height = dims[1] as u32 * 32;
                let mut frames = Vec::new();
                // Native terrain animation advances vertical square pages;
                // coast masks advance horizontal pages (terrainsize's third field).
                let coast_frames = dims.get(2).copied().unwrap_or(0);
                let count = if key == "00" {
                    source.height / height
                } else {
                    coast_frames.max(1) as u32
                };
                // One page of `source`, at `s` times the original size.
                let page = |source: &Bitmap, s: u32, phase| -> Result<Bitmap> {
                    let (width, height, cell) = (width * s, height * s, 32 * s);
                    if coast_frames == 0 {
                        return source.crop(0, phase * height, width, height);
                    }
                    let mut image = Bitmap {
                        width,
                        height,
                        rgba: vec![0; (width * height * 4) as usize],
                    };
                    // Each variation contains all four wave frames, rather
                    // than the whole atlas repeating every two columns.
                    for col in 0..dims[0] as u32 {
                        let tile = source.crop((col * count + phase) * cell, 0, cell, height)?;
                        let row_len = (cell * 4) as usize;
                        for row in 0..height {
                            let dst = ((row * width + col * cell) * 4) as usize;
                            let src = row as usize * row_len;
                            image.rgba[dst..dst + row_len]
                                .copy_from_slice(&tile.rgba[src..src + row_len]);
                        }
                    }
                    Ok(image)
                };
                for phase in 1..count {
                    frames.push(page(&source, 1, phase)?);
                }
                let image = page(&source, 1, 0)?;
                let s = crate::world::HD_SCALE;
                let (hd, hd_frames) = match &hd_source {
                    Some(h) => (
                        page(h, s, 0).ok(),
                        (1..count)
                            .filter_map(|phase| page(h, s, phase).ok())
                            .collect(),
                    ),
                    None => (None, Vec::new()),
                };
                if image.width < dims[0] as u32 * 32 || image.height < dims[1] as u32 * 32 {
                    return Err(invalid(format!("Terrain atlas too small: {name}")));
                }
                sheets.push(Sheet {
                    name,
                    image,
                    columns: dims[0],
                    rows: dims[1],
                    frames,
                    hd,
                    hd_frames,
                    packed: None,
                    over: false,
                });
            }
            pairs.insert(
                (
                    (key.as_bytes()[0] - b'0') as u16,
                    (key.as_bytes()[1] - b'0') as u16,
                ),
                at,
            );
        }
        let mut period = [2, 4];
        for (&(a, b), &sheet) in &pairs {
            if a == b {
                let s: &Sheet = &sheets[sheet];
                period = [lcm(period[0], s.columns), lcm(period[1], s.rows)];
            }
        }
        if period[0] * period[1] > 4096 {
            return Err(invalid("Terrain atlas periods are too large"));
        }
        let rgb = |key: &str| match ini.numbers("minidatargb", key)[..] {
            [r, g, b, ..] => Some([r as u8, g as u8, b as u8]),
            _ => None,
        };
        let mini = std::array::from_fn(|i| rgb(&i.to_string()));
        let climate = Climate::from_ini(&ini);
        Ok(Self {
            biome: biome.into(),
            clouds: climate.clouds,
            rain: climate.rain,
            snow: climate.snow,
            selection: match ini.numbers("colors", "selection")[..] {
                [r, g, b] => [r as u8, g as u8, b as u8],
                _ => [255; 3],
            },
            sheets,
            pairs,
            period,
            prepared: BTreeMap::new(),
            animated: BTreeMap::new(),
            under: BTreeMap::new(),
            mini,
            mini_tree: rgb("tree").unwrap_or([11, 131, 11]),
            mini_cliff: rgb("cliff").unwrap_or([142, 107, 72]),
        })
    }
    fn key(&self, cell: u16, x: usize, y: usize) -> (u16, usize, usize) {
        (cell & 0x7ff, x % self.period[0], y % self.period[1])
    }
    pub fn tile(&self, cell: u16, x: usize, y: usize) -> Result<Tile> {
        if let Some(t) = self.prepared.get(&self.key(cell, x, y)) {
            return Ok(Tile {
                auxiliary: cell & 0xfc00,
                ..*t
            });
        }
        self.plain(cell, x, y)
    }
    /// The tile as the original's sheets have it, transitions with the
    /// marker colours of their masks.
    fn plain(&self, cell: u16, x: usize, y: usize) -> Result<Tile> {
        // Verified in Tzar 1.11 at 0x43fd43 and 0x476db0.
        let a = (cell >> 7) & 7;
        // Native renderer 0x4f1be6 paints terrain a beneath cliff overlays;
        // the other field is a cliff frame, not a second terrain type.
        let b = if cell & 0x400 != 0 {
            a
        } else {
            (cell >> 4) & 7
        };
        let shape = (cell & 15) as usize;
        let sheet = *self
            .pairs
            .get(&(a, b))
            .or_else(|| self.pairs.get(&(b, a)))
            .ok_or_else(|| invalid(format!("Missing terrain pair {a}{b} in {}", self.biome)))?;
        let s = &self.sheets[sheet];
        let (column, row) = if a == b {
            (x % s.columns, y % s.rows)
        } else {
            // Native renderer alternates coast variants at odd x / y bit 1.
            (
                usize::from(x & 1 != 0 && y & 2 != 0).min(s.columns - 1),
                shape,
            )
        };
        if row >= s.rows {
            return Err(invalid(format!("Invalid terrain transition {shape}")));
        }
        Ok(Tile {
            sheet,
            x: column as u32 * 32,
            y: row as u32 * 32,
            width: 32,
            height: 32,
            auxiliary: cell & 0xfc00,
        })
    }
    /// The mask of a transition and its two surfaces.
    fn parts(&self, cell: u16, x: usize, y: usize) -> Result<[Tile; 3]> {
        let a = (cell >> 7) & 7;
        let b = (cell >> 4) & 7;
        Ok([
            self.plain(cell, x, y)?,
            self.plain((a << 7) | (a << 4), x, y)?,
            self.plain((b << 7) | (b << 4), x, y)?,
        ])
    }
    /// Which of a transition's `parts` a pixel of its mask shows: the marker
    /// colours stand for the two surfaces.
    fn part(&self, mask: Tile, phase: usize, gx: u32, gy: u32) -> usize {
        match self.pixel(mask, phase, gx, gy)[..3] {
            [255, 0, 255] => 1,
            [0, 255, 0] => 2,
            _ => 0,
        }
    }
    fn pixel(&self, t: Tile, phase: usize, gx: u32, gy: u32) -> &[u8] {
        let sheet = &self.sheets[t.sheet];
        let s = match phase % (sheet.frames.len() + 1) {
            0 => &sheet.image,
            p => &sheet.frames[p - 1],
        };
        let at = (((t.y + gy) * s.width + t.x + gx) * 4) as usize;
        &s.rgba[at..at + 4]
    }
    /// Replace the RGB555 marker colors with the two surface textures, as in
    /// native routine 0x459de0. Prepared tiles are cached in compact GPU atlases.
    ///
    /// Where one surface is the sea, whose own cycle is not that of the
    /// waves on the coast, the tile keeps a hole in its place and the sea's
    /// tile is drawn under it: with the sea inside, each tile would need all
    /// the twenty meetings of the two cycles, and one for each place of the
    /// sea's pattern, which took hundreds of MB on maps with many coasts.
    pub fn prepare(&mut self, grid: &MapGrid) -> Result<()> {
        self.prepared.clear();
        self.animated.clear();
        self.under.clear();
        self.sheets.retain(|s| !s.name.starts_with("composite/"));
        let mut unique = BTreeMap::new();
        for (i, &cell) in grid.cells.iter().enumerate() {
            if cell & 0x400 == 0 && (cell >> 7) & 7 != (cell >> 4) & 7 {
                unique.insert(self.key(cell, i % grid.side, i / grid.side), ());
            }
        }
        // The HD pack's composites, when its atlases are loaded.
        let s = crate::world::HD_SCALE;
        let with_hd = self.sheets.iter().any(|sheet| sheet.hd.is_some());
        // Tiles with holes and whole ones go on pages of their own.
        #[derive(Default)]
        struct Pages {
            open: Option<(usize, usize)>,
        }
        let mut kinds = [Pages::default(), Pages::default()];
        let mut made: std::collections::HashMap<([(usize, u32, u32); 3], usize), Vec<Tile>> =
            Default::default();
        for &(cell, x, y) in unique.keys() {
            let parts = self.parts(cell, x, y)?;
            let lengths = parts.map(|t| self.sheets[t.sheet].frames.len() + 1);
            let whole = lengths.into_iter().fold(1, lcm);
            // The surface left out: the one that moves by itself.
            let sea = [1, 2].into_iter().find(|&k| {
                let other = 3 - k;
                lengths[k] > 1 && lengths[other] == 1 && lcm(lengths[0], lengths[other]) < whole
            });
            let count = sea.map_or(whole, |k| lcm(lengths[0], lengths[3 - k]));
            if count > 1024 {
                return Err(invalid("Terrain animation is too long"));
            }
            // Tiles made of the same parts are the same tile.
            let mut id = parts.map(|t| (t.sheet, t.x, t.y));
            if let Some(k) = sea {
                id[k] = (usize::MAX, 0, 0);
                self.under.insert((cell, x, y), parts[k]);
            }
            let tiles = match made.get(&(id, count)) {
                Some(tiles) => tiles.clone(),
                None => {
                    let over = sea.is_some();
                    let pages = &mut kinds[usize::from(over)];
                    let (page, slot) = match pages.open {
                        Some((page, slot)) if slot + count <= 1024 => (page, slot),
                        last => {
                            // The page just filled needs its pixels no more.
                            if let Some((full, _)) = last {
                                self.pack(full);
                            }
                            self.sheets.push(composite(self.sheets.len(), with_hd, over));
                            (self.sheets.len() - 1, 0)
                        }
                    };
                    let mut tiles = Vec::new();
                    for phase in 0..count {
                        let px = ((slot + phase) % 32) as u32 * 32;
                        let py = ((slot + phase) / 32) as u32 * 32;
                        let out = if with_hd {
                            self.compose_hd(&parts, sea, phase)
                        } else {
                            self.compose(&parts, sea, phase)
                        };
                        let sheet = &mut self.sheets[page];
                        let (to, k) = match &mut sheet.hd {
                            Some(hd) => (hd, s),
                            None => (&mut sheet.image, 1),
                        };
                        let row = (32 * k * 4) as usize;
                        for (i, line) in out.chunks_exact(row).enumerate() {
                            let at = (((py * k + i as u32) * to.width + px * k) * 4) as usize;
                            to.rgba[at..at + row].copy_from_slice(line);
                        }
                        tiles.push(Tile {
                            sheet: page,
                            x: px,
                            y: py,
                            width: 32,
                            height: 32,
                            auxiliary: 0,
                        });
                    }
                    kinds[usize::from(over)].open = Some((page, slot + count));
                    made.insert((id, count), tiles.clone());
                    tiles
                }
            };
            self.prepared.insert((cell, x, y), tiles[0]);
            if whole > 1 {
                self.animated.insert((cell, x, y), tiles);
            }
        }
        for pages in kinds {
            if let Some((page, _)) = pages.open {
                self.pack(page);
            }
        }
        Ok(())
    }
    /// Compresses the HD page of a sheet, where the graphics card can read it.
    fn pack(&mut self, sheet: usize) {
        let sheet = &mut self.sheets[sheet];
        if crate::bc7::readable()
            && let Some(blocks) = sheet.hd.as_ref().and_then(crate::bc7::Blocks::of)
        {
            sheet.packed = Some(blocks);
            sheet.hd = None;
        }
    }
    /// A tile of the original art, transparent where the surface `sea` goes.
    fn compose(&self, parts: &[Tile; 3], sea: Option<usize>, phase: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(32 * 32 * 4);
        for gy in 0..32 {
            for gx in 0..32 {
                let k = self.part(parts[0], phase, gx, gy);
                if Some(k) == sea {
                    out.extend([0; 4]);
                } else {
                    out.extend_from_slice(self.pixel(parts[k], phase, gx, gy));
                }
            }
        }
        out
    }
    /// The same tile at HD size: which surface shows where comes from the
    /// original mask (its marker colours are exact only there), the pixels
    /// from the HD atlases where there are some. The edge between two
    /// surfaces is drawn smooth, not in the original's squares.
    fn compose_hd(&self, parts: &[Tile; 3], sea: Option<usize>, phase: usize) -> Vec<u8> {
        let s = crate::world::HD_SCALE;
        let kinds: Vec<usize> = (0..32 * 32)
            .map(|i| self.part(parts[0], phase, i % 32, i / 32))
            .collect();
        let kind = |gx: i32, gy: i32| kinds[(gy.clamp(0, 31) * 32 + gx.clamp(0, 31)) as usize];
        let sources = parts.map(|t| {
            let sheet = &self.sheets[t.sheet];
            let (hd, original) = match phase % (sheet.frames.len() + 1) {
                0 => (sheet.hd.as_ref(), &sheet.image),
                p => (sheet.hd_frames.get(p - 1), &sheet.frames[p - 1]),
            };
            (t, hd.unwrap_or(original), if hd.is_some() { s } else { 1 })
        });
        let mut out = Vec::with_capacity((32 * s * 32 * s * 4) as usize);
        for hy in 0..32 * s {
            for hx in 0..32 * s {
                // The four original pixels around this one.
                let place = |h: u32| (h as f32 + 0.5) / s as f32 - 0.5;
                let (fx, fy) = (place(hx), place(hy));
                let (x0, y0) = (fx.floor(), fy.floor());
                let (tx, ty) = (fx - x0, fy - y0);
                let mut weights = [0f32; 3];
                for (dx, dy, w) in [
                    (0, 0, (1. - tx) * (1. - ty)),
                    (1, 0, tx * (1. - ty)),
                    (0, 1, (1. - tx) * ty),
                    (1, 1, tx * ty),
                ] {
                    weights[kind(x0 as i32 + dx, y0 as i32 + dy)] += w;
                }
                let mut alpha = 1.;
                if let Some(k) = sea {
                    alpha -= std::mem::take(&mut weights[k]);
                    // A hole keeps the colour of the land beside it, which
                    // the smooth drawing of its edge takes in.
                    if alpha <= 0. {
                        weights[3 - k] = 1.;
                    }
                }
                let sum: f32 = weights.iter().sum();
                let mut colour = [0f32; 3];
                for ((t, b, k), w) in sources.iter().zip(weights) {
                    if w == 0. {
                        continue;
                    }
                    let (px, py) = (t.x * k + hx * k / s, t.y * k + hy * k / s);
                    let at = ((py * b.width + px) * 4) as usize;
                    for (v, c) in colour.iter_mut().zip(&b.rgba[at..at + 3]) {
                        *v += w / sum * *c as f32;
                    }
                }
                out.extend(colour.map(|v| v.round() as u8));
                out.push((alpha.max(0.) * 255.).round() as u8);
            }
        }
        out
    }
    /// The sea's tile drawn under a coast's, which moves with its own sheet.
    pub fn under(&self, cell: u16, x: usize, y: usize) -> Option<Tile> {
        if cell & 0x400 != 0 {
            return None;
        }
        self.under.get(&self.key(cell, x, y)).copied()
    }
    /// How many turns of the water a transition with a hole goes through
    /// with the sea under it.
    pub fn cycle(&self, cell: u16, x: usize, y: usize) -> usize {
        let frames = |t: Tile| self.sheets[t.sheet].frames.len() + 1;
        let own = self.animated_tiles(cell, x, y).map_or(1, <[Tile]>::len);
        self.under(cell, x, y).map_or(own, |t| lcm(own, frames(t)))
    }
    pub fn animated_tiles(&self, cell: u16, x: usize, y: usize) -> Option<&[Tile]> {
        self.animated.get(&self.key(cell, x, y)).map(Vec::as_slice)
    }
    pub fn validate(&self, grid: &MapGrid) -> Result<usize> {
        let mut count = 0;
        for (i, &cell) in grid.cells.iter().enumerate() {
            let t = self.tile(cell, i % grid.side, i / grid.side)?;
            let s = &self.sheets[t.sheet];
            if t.x + 32 > s.image.width || t.y + 32 > s.image.height {
                return Err(invalid("Terrain tile outside atlas"));
            }
            count += 1;
        }
        Ok(count)
    }
    /// Leaves only what [`Terrain::minimap`] looks at.
    pub fn keep_colours(&mut self) {
        for s in &mut self.sheets {
            s.frames = Vec::new();
            (s.hd, s.hd_frames, s.packed) = (None, Vec::new(), None);
        }
    }
    /// One pixel per cell, coloured like the original minimap (0x476b60):
    /// trees and cliffs in their own colours, other cells the average of the
    /// `[minidatargb]` colours of their two terrain types.
    pub fn minimap(&self, grid: &MapGrid) -> Result<Bitmap> {
        let mut rgba = Vec::with_capacity(grid.cells.len() * 4);
        for (i, &cell) in grid.cells.iter().enumerate() {
            // Types without a listed colour use the middle of their tile.
            let colour = |kind: u16| -> Result<[u8; 3]> {
                if let Some(c) = self.mini[kind as usize] {
                    return Ok(c);
                }
                let (x, y) = (i % grid.side, i / grid.side);
                let mut t = self.plain(cell, x, y)?;
                if cell & 0x400 == 0 && (cell >> 7) & 7 != (cell >> 4) & 7 {
                    let parts = self.parts(cell, x, y)?;
                    t = parts[self.part(parts[0], 0, 16, 16)];
                }
                let p = self.pixel(t, 0, 16, 16);
                Ok([p[0], p[1], p[2]])
            };
            let c = if (cell >> 11) & 0x1f != 0 {
                self.mini_tree
            } else if cell & 0x400 != 0 {
                self.mini_cliff
            } else {
                let a = colour((cell >> 7) & 7)?;
                let b = colour((cell >> 4) & 7)?;
                [0, 1, 2].map(|k| ((a[k] as u16 + b[k] as u16) / 2) as u8)
            };
            rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
        Ok(Bitmap {
            width: grid.side as u32,
            height: grid.side as u32,
            rgba,
        })
    }
}
/// An empty page for composites. With an HD pack its larger page alone is
/// drawn, and the original's has only its size.
fn composite(i: usize, with_hd: bool, over: bool) -> Sheet {
    let page = |side: u32| Bitmap {
        width: side,
        height: side,
        rgba: vec![0; (side * side * 4) as usize],
    };
    Sheet {
        name: format!("composite/{i}"),
        image: if with_hd {
            Bitmap {
                width: 1024,
                height: 1024,
                rgba: Vec::new(),
            }
        } else {
            page(1024)
        },
        columns: 32,
        rows: 32,
        frames: Vec::new(),
        hd: with_hd.then(|| page(1024 * crate::world::HD_SCALE)),
        hd_frames: Vec::new(),
        packed: None,
        over,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transition_markers_choose_the_correct_surfaces_and_keep_details() {
        let solid = |color: [u8; 4]| Bitmap {
            width: 32,
            height: 32,
            rgba: color.repeat(32 * 32),
        };
        let mut mask = solid([255, 0, 255, 255]);
        for y in 0..32 {
            for x in 16..32 {
                mask.rgba[(y * 32 + x) * 4..(y * 32 + x) * 4 + 4]
                    .copy_from_slice(&[0, 255, 0, 255]);
            }
        }
        mask.rgba[..4].copy_from_slice(&[99, 57, 0, 255]);
        let mut t = Terrain {
            biome: "test".into(),
            clouds: false,
            rain: false,
            snow: false,
            selection: [255; 3],
            sheets: vec![
                Sheet {
                    name: "a".into(),
                    image: solid([100, 10, 20, 255]),
                    columns: 1,
                    rows: 1,
                    frames: Vec::new(),
                    hd: None,
                    hd_frames: Vec::new(),
                    packed: None,
                    over: false,
                },
                Sheet {
                    name: "b".into(),
                    image: solid([20, 10, 100, 255]),
                    columns: 1,
                    rows: 1,
                    frames: Vec::new(),
                    hd: None,
                    hd_frames: Vec::new(),
                    packed: None,
                    over: false,
                },
                Sheet {
                    name: "mask".into(),
                    image: mask,
                    columns: 1,
                    rows: 1,
                    frames: Vec::new(),
                    hd: None,
                    hd_frames: Vec::new(),
                    packed: None,
                    over: false,
                },
            ],
            pairs: BTreeMap::from([((1, 1), 0), ((2, 2), 1), ((1, 2), 2)]),
            period: [2, 4],
            prepared: BTreeMap::new(),
            animated: BTreeMap::new(),
            under: BTreeMap::new(),
            mini: [None; 8],
            mini_tree: [11, 131, 11],
            mini_cliff: [142, 107, 72],
        };
        let grid = MapGrid {
            name: "test".into(),
            side: 1,
            cells: vec![(1 << 7) | (2 << 4) | 0x800],
        };
        t.prepare(&grid).unwrap();
        let tile = t.tile(grid.cells[0], 0, 0).unwrap();
        let p = &t.sheets[tile.sheet].image;
        assert_eq!(&p.rgba[..4], &[99, 57, 0, 255]);
        assert_eq!(&p.rgba[4..8], &[100, 10, 20, 255]);
        assert_eq!(&p.rgba[16 * 4..17 * 4], &[20, 10, 100, 255]);
        assert_eq!(tile.auxiliary, 0x800);
        let len = t.sheets.len();
        t.prepare(&grid).unwrap();
        assert_eq!(len, t.sheets.len());
        let batches = crate::scene::batches(&grid, &t).unwrap();
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].positions.len(), 4);
        assert_eq!(batches[0].indices, [0, 1, 2, 0, 2, 3]);
    }

    /// The sea goes round in five turns and the waves on the coast in four.
    /// The coast with a hole over the sea of the moment has to show, at each
    /// of the twenty, what a single tile with both inside would.
    #[test]
    fn a_coast_over_the_sea_shows_every_meeting_of_their_cycles() {
        let noise = |seed: u32, w: u32, h: u32| Bitmap {
            width: w,
            height: h,
            rgba: (0..w * h)
                .flat_map(|i| {
                    let v = (i + seed * 7919).wrapping_mul(2654435761) >> 8;
                    [v as u8, (v >> 5) as u8, 77, 255]
                })
                .collect(),
        };
        let sheet = |name: &str, pages: Vec<Bitmap>, columns, rows| {
            let mut pages = pages.into_iter();
            Sheet {
                name: name.into(),
                image: pages.next().unwrap(),
                columns,
                rows,
                frames: pages.collect(),
                hd: None,
                hd_frames: Vec::new(),
                packed: None,
                over: false,
            }
        };
        // The wave reaches further at each turn; a line of foam is its own.
        let mask = |turn: u32| {
            let mut b = noise(turn, 64, 14 * 32);
            for (i, p) in b.rgba.chunks_exact_mut(4).enumerate() {
                let x = i as u32 % 32;
                match x.cmp(&(12 + turn)) {
                    std::cmp::Ordering::Less => p.copy_from_slice(&[255, 0, 255, 255]),
                    std::cmp::Ordering::Equal => {}
                    std::cmp::Ordering::Greater => p.copy_from_slice(&[0, 255, 0, 255]),
                }
            }
            b
        };
        let sheets = vec![
            sheet("sea", (0..5).map(|k| noise(k, 64, 64)).collect(), 2, 2),
            sheet("land", vec![noise(9, 64, 64)], 2, 2),
            sheet("coast", (0..4).map(mask).collect(), 2, 14),
        ];
        let mut t = Terrain {
            biome: "test".into(),
            clouds: false,
            rain: false,
            snow: false,
            selection: [255; 3],
            sheets,
            pairs: BTreeMap::from([((0, 0), 0), ((1, 1), 1), ((0, 1), 2)]),
            period: [2, 4],
            prepared: BTreeMap::new(),
            animated: BTreeMap::new(),
            under: BTreeMap::new(),
            mini: [None; 8],
            mini_tree: [11, 131, 11],
            mini_cliff: [142, 107, 72],
        };
        let grid = MapGrid {
            name: "test".into(),
            side: 4,
            cells: (0..16)
                .map(|i| if i % 2 == 0 { 1 << 4 } else { 1 << 7 } | (i % 14))
                .collect(),
        };
        t.prepare(&grid).unwrap();
        assert_eq!(t.sheets.iter().filter(|s| s.over).count(), 1);
        for (i, &cell) in grid.cells.iter().enumerate() {
            let (x, y) = (i % 4, i / 4);
            let over = t.animated_tiles(cell, x, y).unwrap();
            assert_eq!((over.len(), t.cycle(cell, x, y)), (4, 20));
            let under = t.under(cell, x, y).unwrap();
            let parts = t.parts(cell, x, y).unwrap();
            for turn in 0..20 {
                let whole = t.compose(&parts, None, turn);
                for (k, p) in whole.chunks_exact(4).enumerate() {
                    let (gx, gy) = (k as u32 % 32, k as u32 / 32);
                    let top = t.pixel(over[turn % 4], 0, gx, gy);
                    let shown = if top[3] == 0 {
                        t.pixel(under, turn, gx, gy)
                    } else {
                        top
                    };
                    assert_eq!(shown, p, "cell {i}, turn {turn}, pixel {gx},{gy}");
                }
            }
        }
        // The coasts in the mesh go through their four waves, one for each
        // of the twenty turns that has it, over a mesh of the sea.
        let batches = crate::scene::batches(&grid, &t).unwrap();
        assert_eq!(batches.iter().map(|b| b.animations.len()).sum::<usize>(), 16);
        assert_eq!(batches.iter().map(|b| b.positions.len() / 4).sum::<usize>(), 32);
        for tile in batches.iter().flat_map(|b| &b.animations) {
            assert_eq!(tile.cycle, 20);
            assert!((0..200).all(|tick| tile.frame(tick) < 4));
        }
    }
}
