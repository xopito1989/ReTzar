//! Inspection selection, matching Tzar.exe 1.11's 0x453200–0x45387f.
//! Allies that share their units (diplomacy bit 4) are controlled like own units.
use crate::map::MapGrid;
use crate::world::{Layer, MapObject, MissionWorld, ObjectLibrary, ObjectVisual, class};

/// How many objects a selection or a group holds. The original stops at 50
/// (0x453254); this version takes five times as many.
pub const MAX_SELECTED: usize = 250;

pub fn own_unit(o: &MapObject, mission: &MissionWorld) -> bool {
    o.selectable() && mission.commands(o) && unit(o)
}

/// Native controllability (0x2a0, 0x506c30): owned objects and those of
/// allies sharing their control, units and buildings alike. Groups, orders
/// and the production panel use it.
pub fn controllable(o: &MapObject, mission: &MissionWorld) -> bool {
    o.selectable() && mission.commands(o) && (unit(o) || o.building())
}
/// 0x453200: only controlled units share a selection; a building, an enemy
/// or a neutral object is always alone.
pub fn mixable(o: &MapObject, mission: &MissionWorld) -> bool {
    o.selectable() && mission.controls(o.owner) && unit(o)
}
/// Whether two objects may share a selection: controlled units, as in the
/// original, and, in this version, controlled buildings of one kind, so that
/// they train and set their rally point together.
pub fn together(a: &MapObject, b: &MapObject, mission: &MissionWorld) -> bool {
    (mixable(a, mission) && mixable(b, mission))
        || (a.building()
            && b.building()
            && a.class == b.class
            && controllable(a, mission)
            && controllable(b, mission))
}

pub fn unit(o: &MapObject) -> bool {
    (class::PEON..=class::MESSIAH).contains(&o.class)
        || [class::COW, class::FISHING_BOAT].contains(&o.class)
}
/// Combat units (flag 0x10000): every unit but peasants, traders, carpets,
/// cows, birds, eagles and fishing boats.
pub fn combat(o: &MapObject) -> bool {
    unit(o)
        && ![
            class::PEON,
            2,
            22,
            class::COW,
            class::BIRD,
            class::EAGLE,
            class::FISHING_BOAT,
        ]
        .contains(&o.class)
}

/// 0x453240, the only way into the selection: an object already selected
/// stays, at most [`MAX_SELECTED`], and a new object that cannot share the selection with
/// the first ([`together`]) clears it first.
pub fn add(selected: &mut Vec<usize>, candidates: &[usize], mission: &MissionWorld) {
    for &i in candidates {
        let Some(o) = mission.objects.get(i).filter(|o| o.selectable()) else {
            continue;
        };
        if selected.contains(&i) {
            continue;
        }
        if selected.first().is_some_and(|&v| {
            mission
                .objects
                .get(v)
                .is_none_or(|first| !together(first, o, mission))
        }) {
            selected.clear();
        }
        if selected.len() < MAX_SELECTED {
            selected.push(i);
        }
    }
}

/// A click (0x4533b0): without Shift the object alone, with Shift it is
/// taken out if selected, otherwise added (0x453320).
pub fn apply(selected: &mut Vec<usize>, candidates: &[usize], shift: bool, mission: &MissionWorld) {
    if !shift {
        selected.clear();
    }
    for &i in candidates {
        if shift && let Some(at) = selected.iter().position(|&v| v == i) {
            selected.remove(at);
            continue;
        }
        add(selected, &[i], mission);
    }
}

/// What a click on the map takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Object(usize),
    /// The cell of a standing tree, selected through a `treeselection`
    /// object (0x453440).
    Tree(usize),
}
/// The original's distance from a click to a unit, under which the unit is
/// taken (0x44ea10).
pub const CLICK_REACH: i32 = 30;

/// A click at the world point `p` (scene pixels, y upwards), as 0x4f4f14
/// and 0x4533b0 take it. Nothing on a cell with a corner out of view; then
/// the unit whose picture has its middle nearest the click, under
/// [`CLICK_REACH`] pixels each way (0x44e900: units on the cells round the
/// clicked one, seen by the player); else an object on the clicked cell
/// (0x44e400 with 0x44ea20: a unit on it, or a building or a mine over it
/// where its mask takes the cell); else a standing tree.
pub fn click(
    mission: &MissionWorld,
    lib: &ObjectLibrary,
    grid: &MapGrid,
    visuals: &[ObjectVisual],
    p: [f32; 2],
) -> Option<Pick> {
    let [px, py] = [p[0].floor() as i32, (-p[1]).floor() as i32];
    let side = grid.side as i32;
    let [cx, cy] = [px.div_euclid(32), py.div_euclid(32)];
    if !(0..side).contains(&cx) || !(0..side).contains(&cy) {
        return None;
    }
    let sim = mission.simulation.as_ref();
    let lit = sim.is_none_or(|s| {
        ([[0, 0], [1, 0], [0, 1], [1, 1]].iter())
            .all(|d| s.fog.vertex(cx as usize + d[0], cy as usize + d[1]).1)
    });
    // In the fog only the fish patches are taken, which are drawn there too.
    let seen = |o: &MapObject| {
        o.selectable()
            && (lit || o.class == class::FISHPATCH)
            && sim.is_none_or(|s| s.at_hand(o))
    };
    if let Some(i) = pointed(mission, lib, visuals, p, |_, o| seen(o)) {
        return Some(Pick::Object(i));
    }
    if !lit {
        return None;
    }
    // In this version a tree is taken by its crown too, as by a right click.
    pointed_tree(lib, grid, p).map(|[x, y]| Pick::Tree(y as usize * grid.side + x as usize))
}
/// The object at the world point `p` as the original finds it for a click
/// and for the target of a right click or an order (0x4e4280 and 0x4533b0
/// call the same two searches): the unit among those `seen` whose picture
/// has its middle nearest the point, under [`CLICK_REACH`] pixels each way
/// (0x44e900, units of the cells round the point's); else the newest object
/// on the point's cell, a unit standing on it or a building or a mine whose
/// mask takes it (0x44e400). Never by where pictures overlap: a unit on a
/// bridge is found before the bridge.
pub fn pointed(
    mission: &MissionWorld,
    lib: &ObjectLibrary,
    visuals: &[ObjectVisual],
    p: [f32; 2],
    seen: impl Fn(usize, &MapObject) -> bool,
) -> Option<usize> {
    let [px, py] = [p[0].floor() as i32, (-p[1]).floor() as i32];
    let [cx, cy] = [px.div_euclid(32), py.div_euclid(32)];
    if cx < 0 || cy < 0 {
        return None;
    }
    // The first picture of each object drawn as a body.
    let mut drawn = std::collections::BTreeMap::new();
    for v in visuals.iter().filter(|v| v.layer == Layer::Body) {
        if mission
            .objects
            .get(v.object)
            .is_some_and(|o| seen(v.object, o))
        {
            drawn.entry(v.object).or_insert(v);
        }
    }
    // The cells are walked by column, the newest object of a cell first.
    let mut near: Vec<(usize, &MapObject, &ObjectVisual)> = drawn
        .iter()
        .map(|(&i, &v)| (i, &mission.objects[i], v))
        .filter(|(_, o, _)| unit(o) && (o.x as i32 - cx).abs() <= 1 && (o.y as i32 - cy).abs() <= 1)
        .collect();
    near.sort_by_key(|&(i, o, _)| (o.x, o.y, std::cmp::Reverse(i)));
    let mut best: Option<(i32, usize)> = None;
    for (i, _, v) in near {
        // 0x44e9a5: the middle of the picture's box, by whole pixels.
        let [x, w, h] = [v.bounds[0], v.bounds[2], v.bounds[3]].map(|n| n.round() as i32);
        let top = -(v.bounds[1] + v.bounds[3]).round() as i32;
        let gap = (x + w / 2 - px).abs().max((top + h / 2 - py).abs());
        if best.is_none_or(|(b, _)| gap < b) {
            best = Some((gap, i));
        }
    }
    if let Some((gap, i)) = best
        && gap < CLICK_REACH
    {
        return Some(i);
    }
    let [ux, uy] = [cx as usize, cy as usize];
    let standing = drawn.keys().rev().copied().find(|&i| {
        let o = &mission.objects[i];
        if unit(o) {
            return (o.x as usize, o.y as usize) == (ux, uy);
        }
        let [w, h] = lib.cell_footprint(o);
        let [ox, oy] = [o.x as usize, o.y as usize];
        // The banner of a crusade is taken by its cloth too, two cells above
        // its foot.
        if o.class == class::CRUSADEANCHOR {
            return ox == ux && (oy.saturating_sub(2)..=oy).contains(&uy);
        }
        (ox..ox + w).contains(&ux)
            && (oy..oy + h).contains(&uy)
            && !lib.free_drawn_cell(o, ux - ox, uy - oy)
    });
    // A fish patch is taken by its whole picture, not by the one cell of its
    // record alone: what jumps there is drawn over the cells round it.
    standing.or_else(|| {
        drawn.iter().rev().find_map(|(&i, v)| {
            (mission.objects[i].class == class::FISHPATCH && covers(v, p)).then_some(i)
        })
    })
}
/// Whether the picture's box holds the world point `p`.
fn covers(v: &ObjectVisual, p: [f32; 2]) -> bool {
    let [x, y, w, h] = v.bounds;
    (x..x + w).contains(&p[0]) && (y..y + h).contains(&p[1])
}
/// The cell of the tree at the world point `p`: of the pictures drawn there
/// the one in front, by its own pixels. Where none is, the tree whose crown
/// covers the point's cell, as the original (0x504151).
pub fn pointed_tree(lib: &ObjectLibrary, grid: &MapGrid, p: [f32; 2]) -> Option<[u16; 2]> {
    let p = [p[0].floor() as i32, (-p[1]).floor() as i32];
    let cell = tree_cell(grid, p)?;
    covering_tree(lib, grid, p).or_else(|| crate::gameplay::clicked_tree(grid, lib, cell))
}
/// How far from the picture of a tree, in points of the screen, a peasant's
/// click still takes it; never more than [`TREE_REACH_MAX`] on the map.
const TREE_REACH: f32 = 9.;
const TREE_REACH_MAX: f32 = 24.;
/// The tree for a peasant to fell at the world point `p`, `scale` being what
/// a point of the screen measures there: the one whose picture is under the
/// pointer, else the one whose picture is nearest, a few points away at the
/// most (between the leaves, beside the thin trunk), else as the original.
pub fn felled_tree(
    lib: &ObjectLibrary,
    grid: &MapGrid,
    p: [f32; 2],
    scale: f32,
) -> Option<[u16; 2]> {
    let [px, py] = [p[0].floor() as i32, (-p[1]).floor() as i32];
    let cell = tree_cell(grid, [px, py])?;
    let reach = (TREE_REACH * scale).clamp(TREE_REACH, TREE_REACH_MAX) as i32;
    // The nearest points first; of those as near, the lower tree.
    let mut near: Vec<[i32; 2]> = (-reach..=reach)
        .flat_map(|y| (-reach..=reach).map(move |x| [x, y]))
        .filter(|[x, y]| x * x + y * y <= reach * reach)
        .collect();
    near.sort_by_key(|&[x, y]| (x * x + y * y, -y, x));
    near.into_iter()
        .find_map(|[x, y]| covering_tree(lib, grid, [px + x, py + y]))
        .or_else(|| crate::gameplay::clicked_tree(grid, lib, cell))
}
/// The cell of a point of the map, y down.
fn tree_cell(grid: &MapGrid, p: [i32; 2]) -> Option<[u16; 2]> {
    let c = p.map(|n| n.div_euclid(32));
    c.iter()
        .all(|n| (0..grid.side as i32).contains(n))
        .then(|| c.map(|n| n as u16))
}
/// Of the trees drawn at a point the one in front.
fn covering_tree(lib: &ObjectLibrary, grid: &MapGrid, [px, py]: [i32; 2]) -> Option<[u16; 2]> {
    let side = grid.side as i32;
    let trees = &lib.trees;
    let [ax, ay] = trees.anchor;
    let [w, h] = trees.size;
    // The cells whose picture may reach the point, the nearest rows first.
    let columns = (px + ax - w + 1).div_euclid(32)..=(px + ax).div_euclid(32);
    let rows = (py + ay - h + 1).div_euclid(32)..=(py + ay).div_euclid(32);
    for y in rows.rev() {
        let hit = columns
            .clone()
            .filter(|&x| (0..side).contains(&x) && (0..side).contains(&y))
            .filter(|&x| crate::gameplay::tree_at(grid, lib, [x as u16, y as u16]))
            .filter(|&x| {
                let value = (grid.cells[(y * side + x) as usize] >> 11) as usize & 31;
                trees.opaque(value, [px - (x * 32 - ax), py - (y * 32 - ay)])
            })
            .min_by_key(|&x| (px - (x * 32 + 16)).abs());
        if let Some(x) = hit {
            return Some([x as u16, y as u16]);
        }
    }
    None
}
/// The wood a chosen tree shows (0x437bc0): ten for each load left, of 100.
pub fn tree_wood(sim: &crate::simulation::Simulation, cell: usize) -> u32 {
    sim.gameplay.trees.get(&cell).copied().unwrap_or(100)
}
/// A standing tree on the cell: an image above the trunks (a felled one has
/// none in this version).
pub fn standing_tree(lib: &ObjectLibrary, grid: &MapGrid, cell: usize) -> bool {
    grid.cells
        .get(cell)
        .is_some_and(|&c| ((c >> 11) & 31) as u8 > lib.trunks)
}

/// An object belongs to one numbered group, as the original's byte +0x56.
pub fn assign_group(
    groups: &mut [Vec<usize>; 9],
    group: usize,
    selected: &[usize],
    mission: &MissionWorld,
) {
    remove_from_groups(groups, selected);
    groups[group] = selected
        .iter()
        .copied()
        .filter(|&i| {
            mission
                .objects
                .get(i)
                .is_some_and(|o| o.selectable() && mission.controls(o.owner))
        })
        .take(MAX_SELECTED)
        .collect();
}

pub fn remove_from_groups(groups: &mut [Vec<usize>; 9], selected: &[usize]) {
    for group in groups {
        group.retain(|i| !selected.contains(i));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{assets::GameAssets, game, menu::Selection as Map, world::ObjectLibrary};

    /// Beside a tree, between its leaves and under its trunk a peasant's click
    /// takes it, the nearest of several and never one far away; its picture
    /// alone decides where it is exact.
    #[test]
    #[ignore = "Requires the game data (TZAR_DATA_ROOT: the installation or ReTzar.dat)"]
    fn a_peasants_click_takes_the_nearest_tree() {
        let assets = GameAssets::open(crate::vfs::test_root()).unwrap();
        let map = Map::Random { side: 96, seed: 7 };
        let mut grid = game::open(&assets, &map, None, None).unwrap().grid;
        let lib = ObjectLibrary::load(&assets, &crate::terrain::biomes(&assets)[0]).unwrap();
        let [w, h] = lib.trees.size;
        let [ax, ay] = lib.trees.anchor;
        let value = lib.trunks as usize + 1;
        let cells = [[40u16, 40u16], [42, 40], [41, 42]];
        grid.cells.iter_mut().for_each(|c| *c &= !(31 << 11));
        for [x, y] in cells {
            grid.cells[y as usize * grid.side + x as usize] |= (value as u16) << 11;
        }
        // How far the picture of each tree is from a point.
        let gap = |c: [u16; 2], p: [i32; 2]| {
            let from = [c[0] as i32 * 32 - ax, c[1] as i32 * 32 - ay];
            (0..h)
                .flat_map(|y| (0..w).map(move |x| [x, y]))
                .filter(|&q| lib.trees.opaque(value, q))
                .map(|q| (from[0] + q[0] - p[0]).pow(2) + (from[1] + q[1] - p[1]).pow(2))
                .min()
                .unwrap()
        };
        let (mut exact, mut beside, mut none) = (0, 0, 0);
        for y in (38 * 32 - 100..44 * 32).step_by(7) {
            for x in (38 * 32..45 * 32).step_by(7) {
                let p = [x as f32, -y as f32];
                let chosen = felled_tree(&lib, &grid, p, 1.);
                let gaps = cells.map(|c| gap(c, [x, y]));
                let least = *gaps.iter().min().unwrap();
                if let Some(c) = covering_tree(&lib, &grid, [x, y]) {
                    assert_eq!(chosen, Some(c));
                    assert_eq!(least, 0);
                    exact += 1;
                } else if least <= 81 {
                    let c = chosen.expect("a tree at hand");
                    let k = cells.iter().position(|&q| q == c).unwrap();
                    assert_eq!(gaps[k], least, "the nearest at {x},{y}");
                    beside += 1;
                } else {
                    // As the original, by the cell alone.
                    let cell = [x / 32, y / 32].map(|n| n as u16);
                    assert_eq!(chosen, crate::gameplay::clicked_tree(&grid, &lib, cell));
                    none += usize::from(chosen.is_none());
                }
                // Seen from afar the reach grows on the map, not without end.
                if least > 24 * 24 {
                    let far = felled_tree(&lib, &grid, p, 8.);
                    assert_eq!(far, chosen, "{x},{y}");
                }
            }
        }
        assert!(exact > 50 && beside > 50 && none > 50, "{exact} {beside} {none}");
    }
    /// Any part of the picture of any tree of any land chooses it, and only
    /// what a peasant can fell is chosen.
    #[test]
    #[ignore = "Requires the game data (TZAR_DATA_ROOT: the installation or ReTzar.dat)"]
    fn every_tree_is_chosen_by_its_own_picture() {
        let assets = GameAssets::open(crate::vfs::test_root()).unwrap();
        let map = Map::Random { side: 96, seed: 7 };
        let mut grid = game::open(&assets, &map, None, None).unwrap().grid;
        for biome in &crate::terrain::biomes(&assets) {
            let lib = ObjectLibrary::load(&assets, biome).unwrap();
            let [w, h] = lib.trees.size;
            let [ax, ay] = lib.trees.anchor;
            for value in 1..=31usize {
                grid.cells.iter_mut().for_each(|c| *c &= !(31 << 11));
                let cell = [40u16, 40];
                grid.cells[40 * grid.side + 40] |= (value as u16) << 11;
                let stands = crate::gameplay::tree_at(&grid, &lib, cell);
                let mut seen = 0;
                for y in (0..h).step_by(3) {
                    for x in (0..w).step_by(3) {
                        if !lib.trees.opaque(value, [x, y]) {
                            continue;
                        }
                        seen += 1;
                        let p = [40 * 32 - ax + x, 40 * 32 - ay + y].map(|n| n as f32);
                        let chosen = pointed_tree(&lib, &grid, [p[0], -p[1]]);
                        assert_eq!(chosen, stands.then_some(cell), "{biome} {value} {x},{y}");
                    }
                }
                assert!(seen > 0 || !stands, "{biome} {value}");
            }
        }
    }
}
