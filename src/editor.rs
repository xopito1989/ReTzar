//! The map editor's work on a map, apart from the window: the terrain
//! painted corner by corner as the original's maps keep it, the trees of
//! the cells, and the `.wmp` file written back.
//!
//! A cell's code (`<map>.tiles`) holds two terrain types and which of its
//! four corners has the second (`random_map`'s encoding, 0x4b2760); trees
//! (bits 11–15) and cliffs (bit 10) sit on top. The editor paints the
//! corners, so neighbouring cells always agree, and puts between two
//! terrains that have no transition of their own a third one that has
//! both: as the biome's `[terrainfiles]` pairs allow.
pub mod props;

use crate::{
    Result,
    assets::{GameAssets, Ini},
    hpfs, invalid,
    map::MapGrid,
    world::{MissionWorld, class},
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Cell bit of a cliff piece: its corners keep their terrain.
const CLIFF: u16 = 0x400;
/// The tree field of a cell.
const TREE: u16 = 0xf800;
/// The cell code of each corner mask (`random_map::SHAPES`).
const SHAPES: [u16; 16] = [15, 6, 10, 2, 12, 4, 8, 0, 13, 5, 9, 1, 11, 3, 7, 15];

/// What a biome lets the editor paint, from its `TERRAIN.INI`.
#[derive(Clone, Debug, Default)]
pub struct Palette {
    pub biome: String,
    /// The terrain types and their names (`[terrainname]`), water first.
    pub kinds: Vec<(u8, String)>,
    /// Types below this one are water (`[terrain] water`).
    pub water: u8,
    /// The type a new map is filled with (`[terrain] start`, first land one).
    pub start: u8,
    pairs: BTreeSet<(u8, u8)>,
    /// Tree records allowed on each type, without the felled trunks.
    trees: [Vec<u16>; 8],
}
impl Palette {
    pub fn load(assets: &GameAssets, biome: &str) -> Result<Self> {
        if biome.is_empty() || !biome.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(invalid("Invalid map biome"));
        }
        let ini = Ini::parse(&assets.get(&format!("IMAGES/TERRAIN/{biome}.TERRAIN.INI"))?);
        Ok(Self::from_ini(biome, &ini))
    }
    pub fn from_ini(biome: &str, ini: &Ini) -> Self {
        let mut pairs = BTreeSet::new();
        for (key, _) in ini.entries("terrainfiles") {
            let b = key.as_bytes();
            if b.len() == 2 && b.iter().all(|c| (b'0'..=b'7').contains(c)) {
                let (x, y) = (b[0] - b'0', b[1] - b'0');
                pairs.insert((x.min(y), x.max(y)));
            }
        }
        let mut kinds: Vec<(u8, String)> = ini
            .entries("terrainname")
            .iter()
            .filter_map(|(k, name)| {
                let k = k.trim().parse::<u8>().ok().filter(|&k| k < 8)?;
                pairs
                    .contains(&(k, k))
                    .then(|| (k, crate::assets::legacy_text(name.trim().as_bytes())))
            })
            .collect();
        kinds.sort_by_key(|k| k.0);
        kinds.dedup_by_key(|k| k.0);
        let water = ini
            .get("terrain", "water")
            .and_then(|v| v.trim().parse::<u8>().ok())
            .unwrap_or(1);
        // The land type that borders most others, as grass does.
        let start = kinds
            .iter()
            .map(|k| k.0)
            .filter(|&k| k >= water)
            .max_by_key(|&k| {
                let pair = |o: u8| pairs.contains(&(k.min(o), k.max(o)));
                let land = (water..8).filter(|&o| pair(o)).count();
                (land, !(0..water).any(pair), std::cmp::Reverse(k))
            })
            .unwrap_or(water);
        // `[treename]` counts the images of each tree, in order; the
        // first are the felled trunks.
        let mut first = BTreeMap::new();
        let mut next = 0u16;
        for (i, (name, count)) in ini.entries("treename").iter().enumerate() {
            let count = count.trim().parse::<u16>().unwrap_or(0);
            if i > 0 {
                first.insert(name.to_ascii_lowercase(), (next, count));
            }
            next += count;
        }
        let mut trees: [Vec<u16>; 8] = Default::default();
        for (name, terrains) in ini.entries("treeterrain") {
            let Some(&(start, count)) = first.get(&name.to_ascii_lowercase()) else {
                continue;
            };
            for t in terrains
                .split(',')
                .filter_map(|t| t.trim().parse::<usize>().ok())
            {
                if let Some(list) = trees.get_mut(t) {
                    // The field is 5 bits and 1-based: records 0–30.
                    list.extend((start..start + count).filter(|&r| r < 31));
                }
            }
        }
        for list in &mut trees {
            list.sort_unstable();
            list.dedup();
        }
        Self {
            biome: biome.to_owned(),
            kinds,
            water,
            start,
            pairs,
            trees,
        }
    }
    /// Two types can share a cell.
    pub fn pair(&self, a: u8, b: u8) -> bool {
        self.pairs.contains(&(a.min(b), a.max(b)))
    }
    fn valid(&self, t: [u8; 4]) -> bool {
        let mut d: Vec<u8> = t.to_vec();
        d.sort_unstable();
        d.dedup();
        match d[..] {
            [_] => true,
            [a, b] => self.pair(a, b),
            _ => false,
        }
    }
    /// A type that can stand between `a` and `b`: one that pairs with both,
    /// land rather than water.
    fn bridge(&self, a: u8, b: u8) -> Option<u8> {
        if self.pair(a, b) {
            return Some(b);
        }
        let mut c: Vec<u8> = self
            .kinds
            .iter()
            .map(|k| k.0)
            .filter(|&m| m != a && m != b && self.pair(a, m) && self.pair(m, b))
            .collect();
        c.sort_by_key(|&m| (m < self.water, m != self.start, m));
        c.first().copied()
    }
}

/// The terrain types at a cell's corners (top-left, top-right,
/// bottom-right, bottom-left); a cliff's cell has its own type at all four.
pub fn corners(cell: u16) -> [u8; 4] {
    let a = ((cell >> 7) & 7) as u8;
    let b = ((cell >> 4) & 7) as u8;
    if cell & CLIFF != 0 || a == b {
        return [a; 4];
    }
    let shape = cell & 15;
    let mask = SHAPES[1..15]
        .iter()
        .position(|&s| s == shape)
        .map_or(15, |i| i + 1);
    std::array::from_fn(|i| if mask & (1 << (3 - i)) != 0 { b } else { a })
}
/// A cell's code for its corners (`random_map::encode`); `None` when they
/// hold more than two types.
pub fn encode(t: [u8; 4]) -> Option<u16> {
    let a = *t.iter().min()? as u16;
    let b = *t.iter().max()? as u16;
    if t.iter().any(|&v| v as u16 != a && v as u16 != b) {
        return None;
    }
    if a == b {
        return Some((a << 7) | (b << 4) | SHAPES[15]);
    }
    let mask = t.iter().enumerate().fold(0, |m, (i, &v)| {
        m | ((usize::from(v as u16 == b)) << (3 - i))
    });
    Some((a << 7) | (b << 4) | SHAPES[mask])
}

/// The terrain of a map's corners, `(side + 1)²` of them, and those the
/// editor leaves alone (corners of a cliff).
pub struct Corners {
    pub side: usize,
    pub kinds: Vec<u8>,
    pub fixed: Vec<bool>,
}
impl Corners {
    pub fn of(grid: &MapGrid) -> Self {
        let side = grid.side;
        let n = side + 1;
        let mut kinds = vec![0; n * n];
        let mut fixed = vec![false; n * n];
        for y in 0..side {
            for x in 0..side {
                let cell = grid.cells[y * side + x];
                let t = corners(cell);
                for (k, (dx, dy)) in [(0, 0), (1, 0), (1, 1), (0, 1)].into_iter().enumerate() {
                    let v = (y + dy) * n + x + dx;
                    kinds[v] = t[k];
                    fixed[v] |= cell & CLIFF != 0;
                }
            }
        }
        Self { side, kinds, fixed }
    }
    fn cell_corners(&self, c: usize) -> [usize; 4] {
        let n = self.side + 1;
        let (x, y) = (c % self.side, c / self.side);
        [
            y * n + x,
            y * n + x + 1,
            (y + 1) * n + x + 1,
            (y + 1) * n + x,
        ]
    }
    fn cells_of(&self, v: usize) -> impl Iterator<Item = usize> + '_ {
        let n = self.side + 1;
        let (x, y) = ((v % n) as i64, (v / n) as i64);
        [(-1, -1), (0, -1), (-1, 0), (0, 0)]
            .into_iter()
            .map(move |(dx, dy)| (x + dx, y + dy))
            .filter(|&(cx, cy)| {
                cx >= 0 && cy >= 0 && (cx as usize) < self.side && (cy as usize) < self.side
            })
            .map(|(cx, cy)| cy as usize * self.side + cx as usize)
    }
}

/// Paint `kind` on the corners within `radius` cells of `center` (in
/// cells, corners at whole numbers), then mend the cells around so that
/// each holds at most two types that have a transition. The codes of the
/// changed cells are written in `grid`; a cell whose terrain changed loses
/// its tree where it is now water. Returns the changed cells.
pub fn paint(
    grid: &mut MapGrid,
    palette: &Palette,
    center: [f32; 2],
    radius: f32,
    kind: u8,
) -> Vec<usize> {
    if !palette.pair(kind, kind) {
        return Vec::new();
    }
    let mut corners = Corners::of(grid);
    let n = grid.side + 1;
    let r = radius.max(0.5);
    let mut generation: BTreeMap<usize, u32> = BTreeMap::new();
    let mut queue = VecDeque::new();
    let (x0, x1) = (
        (center[0] - r).floor().max(0.) as usize,
        ((center[0] + r).ceil() as usize).min(n - 1),
    );
    let (y0, y1) = (
        (center[1] - r).floor().max(0.) as usize,
        ((center[1] + r).ceil() as usize).min(n - 1),
    );
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (dx, dy) = (x as f32 - center[0], y as f32 - center[1]);
            let v = y * n + x;
            if dx * dx + dy * dy > r * r || corners.fixed[v] {
                continue;
            }
            corners.kinds[v] = kind;
            generation.insert(v, 1);
            queue.extend(corners.cells_of(v));
        }
    }
    let mut touched: BTreeSet<usize> = queue.iter().copied().collect();
    let mut steps = 0;
    while let Some(c) = queue.pop_front() {
        steps += 1;
        if steps > 4_000_000 {
            break;
        }
        let k = corners.cell_corners(c);
        let t = k.map(|v| corners.kinds[v]);
        if palette.valid(t) {
            continue;
        }
        // The corners already settled give the cell its types; the
        // outermost of them leads.
        let settled: Vec<usize> = (0..4)
            .filter(|&i| generation.contains_key(&k[i]) || corners.fixed[k[i]])
            .collect();
        let Some(&lead) = settled
            .iter()
            .max_by_key(|&&i| generation.get(&k[i]).copied().unwrap_or(0))
        else {
            continue;
        };
        let reference = t[lead];
        let g = generation.get(&k[lead]).copied().unwrap_or(0) + 1;
        let mut kinds_settled: Vec<u8> = settled.iter().map(|&i| t[i]).collect();
        kinds_settled.sort_unstable();
        kinds_settled.dedup();
        let mut next = t;
        let free: Vec<usize> = (0..4).filter(|i| !settled.contains(i)).collect();
        if kinds_settled.len() >= 2 {
            for &i in &free {
                if !kinds_settled.contains(&t[i]) {
                    next[i] = reference;
                }
            }
        } else {
            for &i in &free {
                if t[i] != reference {
                    next[i] = palette.bridge(reference, t[i]).unwrap_or(reference);
                }
            }
            // Still three types: the free corners take one of them.
            if !palette.valid(next) {
                let other = free
                    .iter()
                    .map(|&i| next[i])
                    .find(|&v| v != reference && palette.pair(reference, v));
                for &i in &free {
                    if next[i] != reference {
                        next[i] = other.unwrap_or(reference);
                    }
                }
            }
        }
        for &i in &free {
            if next[i] != t[i] {
                corners.kinds[k[i]] = next[i];
                generation.insert(k[i], g);
                for cell in corners.cells_of(k[i]) {
                    touched.insert(cell);
                    queue.push_back(cell);
                }
            }
        }
    }
    settle(&mut corners, palette, &mut touched, &generation);
    let mut changed = Vec::new();
    for c in touched {
        let old = grid.cells[c];
        if old & CLIFF != 0 {
            continue;
        }
        let t = corners.cell_corners(c).map(|v| corners.kinds[v]);
        let Some(code) = encode(t).filter(|_| palette.valid(t)) else {
            continue;
        };
        let mut cell = (old & !0x7ff & !CLIFF) | code;
        if t.iter().any(|&v| v < palette.water) {
            cell &= !TREE;
        }
        if cell != old {
            grid.cells[c] = cell;
            changed.push(c);
        }
    }
    changed
}

/// Where three types still meet in a cell of `touched`, or two that have no
/// transition, one of its corners takes the type that leaves the fewest such
/// cells around it. The corners just painted (generation 1) change last.
fn settle(
    corners: &mut Corners,
    palette: &Palette,
    touched: &mut BTreeSet<usize>,
    generation: &BTreeMap<usize, u32>,
) {
    let bad = |corners: &Corners, v: usize| {
        corners
            .cells_of(v)
            .filter(|&c| !palette.valid(corners.cell_corners(c).map(|v| corners.kinds[v])))
            .count()
    };
    // Few rounds are enough; the limit only keeps an odd palette from
    // going on forever.
    for _ in 0..200 {
        let mut mended = false;
        for c in touched.clone() {
            let k = corners.cell_corners(c);
            if palette.valid(k.map(|v| corners.kinds[v])) {
                continue;
            }
            let mut best = None;
            for v in k.into_iter().filter(|&v| !corners.fixed[v]) {
                let (old, now) = (corners.kinds[v], bad(corners, v));
                for &(kind, _) in &palette.kinds {
                    corners.kinds[v] = kind;
                    let left = bad(corners, v);
                    let painted = generation.get(&v) == Some(&1);
                    let key = (painted, left, v, kind);
                    if left < now && best.is_none_or(|b| key < b) {
                        best = Some(key);
                    }
                }
                corners.kinds[v] = old;
            }
            mended = true;
            if let Some((_, _, v, kind)) = best {
                corners.kinds[v] = kind;
                touched.extend(corners.cells_of(v));
                continue;
            }
            // No single corner helps: the whole cell takes the type that
            // goes with most of its own.
            let own = k.map(|v| corners.kinds[v]);
            let friends = |m: u8| own.iter().filter(|&&o| palette.pair(m, o)).count();
            let kinds = palette.kinds.iter().map(|&(m, _)| m);
            let Some(kind) = kinds.max_by_key(|&m| (friends(m), m == palette.start)) else {
                return;
            };
            for v in k.into_iter().filter(|&v| !corners.fixed[v]) {
                corners.kinds[v] = kind;
                touched.extend(corners.cells_of(v));
            }
        }
        if !mended {
            return;
        }
    }
}

/// A tree on a cell, or none: only on land, without a cliff. `pick` chooses
/// among the images the cell's terrain allows. Returns whether the cell
/// changed.
pub fn set_tree(grid: &mut MapGrid, palette: &Palette, cell: usize, on: bool, pick: u64) -> bool {
    let Some(&old) = grid.cells.get(cell) else {
        return false;
    };
    let new = if on {
        let t = corners(old);
        if old & (CLIFF | TREE) != 0 || t.iter().any(|&v| v < palette.water) {
            return false;
        }
        // The terrain with more tree images chooses (`tree_terrain`).
        let choices = t
            .iter()
            .map(|&v| &palette.trees[v as usize])
            .max_by_key(|l| l.len())
            .unwrap();
        let Some(&record) = choices.get((pick % choices.len().max(1) as u64) as usize) else {
            return false;
        };
        old | ((record + 1) << 11)
    } else {
        old & !TREE
    };
    if new == old {
        return false;
    }
    grid.cells[cell] = new;
    true
}

/// A map of one terrain, `side` cells a side.
pub fn blank(side: usize, kind: u8, name: &str) -> MapGrid {
    let k = kind as u16 & 7;
    MapGrid {
        name: name.to_owned(),
        side,
        cells: vec![(k << 7) | (k << 4) | SHAPES[15]; side * side],
    }
}

/// The record length of each class in the original maps; others keep 56.
fn record_length(class: usize) -> usize {
    match class {
        class::WALL_STONE | class::WALL_WOOD | class::BRIDGE => 58,
        class::GATE_WOOD | class::GATE_STONE => 58,
        class::RES_GOLD | class::RES_STONE => 72,
        class::RESITEM => 100,
        class::ITEM_PLUSPLUS | class::ITEM_HEALTH => 106,
        class::RUIN => 88,
        class::ITEM_SCROLL => 1318,
        class::ITEM_MAGIC => 112,
        class::GROUND_OBJECT | class::GROUND_PATCH => 116,
        class::FISHPATCH => 60,
        _ => 56,
    }
}
/// The object group and number of a class in `<map>.objects`, as the
/// importer reads them back (`MissionWorld::read_original`).
fn class_code(class: usize) -> u32 {
    let (group, base) = match class {
        1..=2 => (2, 1),
        3..=38 => (3, 3),
        39..=43 => (4, 39),
        44..=73 => (5, 44),
        74.. => (6, 74),
        _ => (1, 0),
    };
    (group << 16) | (class - base) as u32
}
/// Classes that are not the map's: the game's own markers, orders and
/// passing effects, which a map does not keep.
fn kept(class: usize) -> bool {
    let name = crate::world::CLASSES.get(class).copied().unwrap_or("");
    class != 0
        && !name.starts_with("command_")
        && ![
            class::CURSOR,
            class::FOG_REVEALER,
            class::DEBRIS,
            class::SOUND_OBJECT,
            class::TREESELECTION,
            class::ENEMY_GROUND,
        ]
        .contains(&class)
        && ![
            "cloud",
            "explosion",
            "cannon",
            "fire_rain",
            "lightning",
            "magic",
            "bolt",
            "flame_bolt",
            "freeze_bolt",
            "whirlpool",
            "flame_ball",
            "rocket_arrow",
            "rally_flag",
        ]
        .contains(&name)
}

/// A map to write: its file name (without `.wmp`), the texts of the map
/// list and what the editor holds.
pub struct MapFile<'a> {
    pub stem: &'a str,
    pub title: &'a str,
    pub description: &'a str,
    pub biome: &'a str,
    pub grid: &'a MapGrid,
    pub mission: &'a MissionWorld,
    /// Objects taken away in the editor.
    pub deleted: &'a BTreeSet<usize>,
    /// The entries of the map it was opened from, kept unless rewritten:
    /// scripts, conversations, rules.
    pub source: Option<&'a BTreeMap<String, std::sync::Arc<Vec<u8>>>>,
    /// The rules were changed in the editor: written even when none is left.
    pub script_edited: bool,
}

/// A file name for a map's title: letters, digits, spaces, `-` and `_`.
pub fn stem_for(title: &str) -> String {
    let s: String = title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let s = s.trim().chars().take(40).collect::<String>();
    if s.is_empty() { "mapa".into() } else { s }
}

/// Text in the maps' 8-bit code page; other characters become `?`.
fn legacy(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| {
            let n = c as u32;
            if n < 0x100 { n as u8 } else { b'?' }
        })
        .collect()
}
fn put_text(out: &mut [u8], at: usize, len: usize, text: &str) {
    out[at..at + len].fill(0);
    let b = legacy(text);
    let n = b.len().min(len - 1);
    out[at..at + n].copy_from_slice(&b[..n]);
}

/// The `.wmp` of a map: an HPFS container with the map's entries in a
/// `MAPS` folder, readable by this game's map list and loader.
pub fn write(m: &MapFile) -> Result<Vec<u8>> {
    let side = m.grid.side;
    if m.grid.cells.len() != side * side {
        return Err(invalid("map dimensions do not match terrain cell count"));
    }
    let stem = m.stem;
    let base = format!("MAPS/{stem}");
    // The objects the map keeps, in their order.
    let mut objects = Vec::new();
    let mut count = 0u32;
    let mut last_id = 0u16;
    for (i, o) in m.mission.objects.iter().enumerate() {
        if m.deleted.contains(&i) || !kept(o.class) || o.class >= crate::world::CLASSES.len() {
            continue;
        }
        let len = record_length(o.class);
        let mut data = o.data.clone();
        data.resize(len.max(56), 0);
        data.truncate(len);
        data[2..4].copy_from_slice(&(class::stored_base(o.class) as u16).to_le_bytes());
        data[8..10].copy_from_slice(&o.x.to_le_bytes());
        data[10..12].copy_from_slice(&o.y.to_le_bytes());
        data[12] = if o.owner == 0 { 0xff } else { o.owner };
        data[13] = o.civilization;
        data[14..16].copy_from_slice(&o.id.to_le_bytes());
        // A unit's direction, which the editor turns.
        if class::is_unit(o.class) {
            data[16..18].copy_from_slice(&o.variant.to_le_bytes());
        }
        let word0 = u16::from_le_bytes([data[0], data[1]]) as usize;
        if word0 < 56 || word0 > len {
            data[0..2].copy_from_slice(&56u16.to_le_bytes());
        }
        objects.push(0u8);
        objects.extend_from_slice(&class_code(o.class).to_le_bytes());
        objects.extend_from_slice(&(len as u32).to_le_bytes());
        objects.extend_from_slice(&data);
        count += 1;
        last_id = last_id.max(o.id);
    }
    let mut tiles = Vec::with_capacity(side * side * 2);
    for c in &m.grid.cells {
        tiles.extend_from_slice(&c.to_le_bytes());
    }
    // The entries kept from the map it came from, under the new name.
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut header = vec![0u8; 1570];
    if let Some(source) = m.source {
        let old = source
            .keys()
            .find(|k| k.to_ascii_lowercase().ends_with(".header"))
            .map(|k| k[..k.len() - ".header".len()].to_ascii_lowercase());
        for (name, data) in source {
            let lower = name.to_ascii_lowercase();
            let renamed = match &old {
                Some(o) if lower.starts_with(&format!("{o}.")) => {
                    format!("{base}{}", &name[o.len()..])
                }
                _ => name.clone(),
            };
            if lower.ends_with(".header") && data.len() >= header.len() {
                header = data.to_vec();
            }
            files.insert(renamed, data.to_vec());
        }
    } else {
        // A new map: the fields the original's maps carry by default.
        header[0x1b] = 0x20;
        header[0x50] = 1;
        header[0x51] = 8;
        header[0x11a] = 0x13;
        header[0x122] = 2;
        header[0x128..0x12a].copy_from_slice(&200u16.to_le_bytes());
        header[0x12a..0x12c].copy_from_slice(&30u16.to_le_bytes());
        header[0x12e..0x130].copy_from_slice(&100u16.to_le_bytes());
        header[0x132] = 7;
        header[0x13a] = 1;
        files.insert(
            format!("{base}.conv"),
            crate::dialogue::write(&m.mission.conversations),
        );
        files.insert(
            format!("{}.defeat.messages", base.to_ascii_lowercase()),
            [vec![0, 1].repeat(8), vec![0; 10]].concat(),
        );
        files.insert(
            "MAPS/midis.ini".into(),
            b"[MUSIC]\r\nSONGSNUMBER=0\r\n".to_vec(),
        );
        for suffix in [
            "forbidden.buildings",
            "forbidden.units",
            "forbidden.researches",
            "forbidden.upgrades",
            "initial.researches",
        ] {
            files.insert(format!("{base}.{suffix}"), vec![0; 8]);
        }
    }
    files.insert(
        "MAPS/maps.ini".into(),
        [b"[MAPS]\r\n".to_vec(), legacy(stem), b"=\r\n".to_vec()].concat(),
    );
    // The header: the size, the objects, the players, the texts.
    header[..4].copy_from_slice(b"2mzt");
    header[6..8].copy_from_slice(&(side as u16).to_le_bytes());
    header[8..12].copy_from_slice(&count.to_le_bytes());
    let kingdoms = m
        .mission
        .kingdoms
        .iter()
        .filter(|k| k.active)
        .count()
        .clamp(1, 8) as u8;
    if m.source.is_none() || header[0x4d] == 0 {
        header[0x4c] = kingdoms.min(2);
        header[0x4d] = kingdoms;
    }
    header[0x4d] = header[0x4d].clamp(header[0x4c].max(1), 8);
    put_text(&mut header, 0x56, 0x40, m.title);
    put_text(&mut header, 0xd6, 0x40, m.biome);
    header[0x51a..0x51e].copy_from_slice(&10u32.to_le_bytes());
    put_text(&mut header, 0x51e, 0x100, &format!("MAPS\\{stem}"));
    // The rules, actions and events: written again unless the map came
    // with scripts this game could not read (then kept as they were).
    let script = &m.mission.script;
    let empty = script.events.is_empty() && script.actions.is_empty() && script.rules.is_empty();
    if m.script_edited || !(empty && m.source.is_some()) {
        let w = script.write();
        files.retain(|k, _| {
            let k = k.to_ascii_lowercase();
            !(k.ends_with(".events") || k.ends_with(".actions") || k.ends_with(".rules"))
        });
        files.insert(format!("{base}.events"), w.events);
        files.insert(format!("{base}.actions"), w.actions);
        files.insert(format!("{base}.rules"), w.rules);
        for (i, c) in w.counts.iter().enumerate() {
            header[12 + 2 * i..14 + 2 * i].copy_from_slice(&c.to_le_bytes());
        }
    }
    let tail = header.len() - 4;
    header[tail..].copy_from_slice(&(last_id as u32 + 1).to_le_bytes());
    files.insert(format!("{base}.header"), header);
    files.insert(format!("{base}.tiles"), tiles);
    files.insert(format!("{base}.objects"), objects);
    files.insert(
        format!("{base}.description"),
        legacy(&m.description.replace("\r\n", "\n").replace('\n', "\r\n")),
    );
    files.insert(format!("{base}.kingdominfo"), kingdom_info(m.mission));
    if m.mission.diplomacy.len() == 64 {
        files.insert(
            format!("{base}.diplomacy"),
            m.mission
                .diplomacy
                .iter()
                .flat_map(|w| w.to_le_bytes())
                .collect(),
        );
    }
    // Hero names and portraits of the objects that have them.
    let ext: Vec<u8> = m
        .mission
        .objects
        .iter()
        .enumerate()
        .filter(|(i, o)| {
            !m.deleted.contains(i)
                && kept(o.class)
                && !(o.name.is_empty() && o.portrait.is_empty() && o.portrait_large.is_empty())
        })
        .flat_map(|(_, o)| {
            let mut r = vec![0u8; 258];
            r[0..2].copy_from_slice(&o.id.to_le_bytes());
            put_text(&mut r, 2, 32, &o.name);
            put_text(&mut r, 34, 32, &o.subtitle);
            put_text(&mut r, 66, 64, &o.portrait);
            put_text(&mut r, 130, 64, &o.portrait_large);
            r
        })
        .collect();
    if ext.is_empty() {
        files.retain(|k, _| !k.to_ascii_lowercase().ends_with(".objext"));
    } else {
        files.insert(format!("{base}.objext"), ext);
    }
    hpfs::write(&files.into_iter().collect::<Vec<_>>())
}

/// `<map>.kingdominfo`: eight records of 152 bytes, the kingdoms the map
/// has and inactive ones after them.
fn kingdom_info(mission: &MissionWorld) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 * 152);
    for i in 0..8 {
        let mut r = vec![0u8; 152];
        match mission.kingdoms.get(i) {
            Some(k) => {
                put_text(&mut r, 0, 32, &k.name);
                put_text(&mut r, 32, 32, &k.leader);
                r[64] = k.active as u8;
                r[66] = if (1..=8).contains(&k.color) {
                    k.color
                } else {
                    i as u8 + 1
                };
                r[67] = k.team;
                for (j, v) in k.resources.iter().enumerate() {
                    r[68 + 4 * j..72 + 4 * j].copy_from_slice(&v.to_le_bytes());
                }
                r[88] = k.civilization.clamp(1, 3);
                put_text(
                    &mut r,
                    89,
                    32,
                    if k.ai_script.is_empty() {
                        "random.ais"
                    } else {
                        &k.ai_script
                    },
                );
                r[121] = if k.ai_mode == 0 { 3 } else { k.ai_mode };
                r[122] = k.computer as u8;
            }
            None => {
                put_text(&mut r, 0, 32, &format!("Reino {}", i + 1));
                r[66] = i as u8 + 1;
                r[67] = i as u8 + 1;
                for j in 0..4 {
                    r[68 + 4 * j..72 + 4 * j].copy_from_slice(&2000u32.to_le_bytes());
                }
                r[88] = 1;
                put_text(&mut r, 89, 32, "random.ais");
                r[121] = 3;
            }
        }
        // The starting place: where the kingdom's castle stands, or none.
        let start = mission.starting_positions.get(i).copied().flatten();
        let start = start.map_or([0xffff, 0xffff], |s| s);
        r[84..86].copy_from_slice(&start[0].to_le_bytes());
        r[86..88].copy_from_slice(&start[1].to_le_bytes());
        out.extend_from_slice(&r);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palette() -> Palette {
        let ini = Ini::parse(
            b"[terrain]\nwater = 1\nstart = 0,1,2,4\n[terrainname]\n0 = Mar\n1 = Desierto\n\
              2 = Hierba\n4 = Rocas\n5 = Hierba 3\n6 = Rocas 2\n[terrainfiles]\n00 = a\n01 = a\n\
              04 = a\n11 = a\n22 = a\n44 = a\n55 = a\n66 = a\n12 = a\n14 = a\n15 = a\n16 = a\n\
              24 = a\n25 = a\n26 = a\n45 = a\n46 = a\n\
              [treename]\nTronco = 3\nArbusto = 2\nPino = 5\n[treeterrain]\nPino = 1,2\n",
        );
        Palette::from_ini("grass", &ini)
    }

    #[test]
    fn corners_and_codes_agree() {
        for a in 0..8u8 {
            for b in 0..8u8 {
                for mask in 0..16 {
                    let t: [u8; 4] =
                        std::array::from_fn(|i| if mask & (1 << (3 - i)) != 0 { b } else { a });
                    let code = encode(t).unwrap();
                    assert_eq!(corners(code), t, "{t:?}");
                }
            }
        }
        assert!(encode([1, 2, 3, 1]).is_none());
    }

    #[test]
    fn painting_keeps_every_cell_drawable() {
        let p = palette();
        assert_eq!(p.start, 2);
        let mut grid = blank(32, 2, "MAPS/t");
        // Water on grass needs desert or rocks between.
        let changed = paint(&mut grid, &p, [16., 16.], 3., 0);
        assert!(!changed.is_empty());
        let corners = Corners::of(&grid);
        assert_eq!(corners.kinds[16 * 33 + 16], 0);
        for c in &grid.cells {
            assert!(p.valid(super::corners(*c)), "{c:#x}");
        }
        // Grass 3 and rocks 2 have no transition: one goes between.
        paint(&mut grid, &p, [5., 5.], 1., 5);
        paint(&mut grid, &p, [7., 5.], 1., 6);
        for c in &grid.cells {
            assert!(p.valid(super::corners(*c)), "{c:#x}");
        }
        // Strokes over strokes: neighbours still agree on their corners.
        for i in 0..40u32 {
            let at = [(i * 7 % 30) as f32, (i * 11 % 28) as f32];
            paint(
                &mut grid,
                &p,
                at,
                1. + (i % 3) as f32,
                [5, 6, 2, 1][i as usize % 4],
            );
        }
        let agreed = Corners::of(&grid);
        for c in 0..grid.cells.len() {
            let seen = agreed.cell_corners(c).map(|v| agreed.kinds[v]);
            assert_eq!(super::corners(grid.cells[c]), seen, "{c}");
        }
        let mut grid = blank(32, 2, "MAPS/t");
        paint(&mut grid, &p, [16., 16.], 3., 0);
        // Trees only on land.
        let land = 2 * 32 + 2;
        assert!(set_tree(&mut grid, &p, land, true, 3));
        assert_eq!(grid.cells[land] >> 11, 5 + 3 + 1);
        assert!(!set_tree(&mut grid, &p, 16 * 32 + 16, true, 0));
        assert!(set_tree(&mut grid, &p, land, false, 0));
    }

    #[test]
    fn written_maps_open_again() {
        let mut grid = blank(64, 2, "MAPS/x");
        paint(&mut grid, &palette(), [20., 20.], 4., 0);
        let mut mission = MissionWorld::default();
        mission.kingdoms = (1..=2)
            .map(|i| crate::world::Kingdom {
                name: format!("Reino {i}"),
                active: true,
                color: i,
                team: i,
                civilization: 1,
                resources: [500; 4],
                ..Default::default()
            })
            .collect();
        for (k, at, id) in [(class::PEON, [5, 5], 1), (class::RES_GOLD, [10, 12], 2)] {
            mission.objects.push(crate::world::MapObject {
                id,
                class: k,
                owner: 1,
                civilization: 1,
                x: at[0],
                y: at[1],
                data: vec![0; 56],
                ..Default::default()
            });
        }
        let bytes = write(&MapFile {
            stem: "Mi mapa",
            title: "Mi mapa",
            description: "Un mapa\nnuevo",
            biome: "grass",
            grid: &grid,
            mission: &mission,
            deleted: &BTreeSet::new(),
            source: None,
            script_edited: false,
        })
        .unwrap();
        let c = hpfs::Container::from_bytes(bytes).unwrap();
        let read = MapGrid::read(&c, "MAPS/Mi mapa.header").unwrap();
        assert_eq!(read.cells, grid.cells);
        let back = MissionWorld::read_original(&c, &read).unwrap();
        assert_eq!(back.objects.len(), 2);
        assert_eq!(back.objects[1].class, class::RES_GOLD);
        assert_eq!([back.objects[1].x, back.objects[1].y], [10, 12]);
        assert_eq!(back.kingdoms.len(), 8);
        assert!(back.kingdoms[1].active && !back.kingdoms[2].active);
        assert_eq!(back.kingdoms[0].resources, [500; 4]);
        let header = c.get("MAPS/Mi mapa.header").unwrap();
        assert_eq!(&header[0x4c..0x4e], &[2, 2]);
        assert_eq!(crate::terrain::biome_of(&header).unwrap(), "grass");
    }
}
