//! Peasants who find work by themselves (rules 24): who built a storehouse, a
//! sawmill or a farm goes to work for it after ten seconds without an order,
//! who built anything looks for a task nearby after two minutes, and a
//! woodcutter whose tree is gone goes on to another one.
//!
//! Any order of the player ends the wait (`set_order`, stop), and nobody who
//! has something to do is touched. Every search is made once, or every ten
//! seconds while there is nothing to do nearby, never at each step.

use super::*;

/// Ten seconds on the player's watch: the game's clock runs at 4/5.
const STORE_TICKS: u64 = 8_000 / TICK_MS;
/// Two minutes on the player's watch.
const LOOK_TICKS: u64 = 96_000 / TICK_MS;
/// How often who found nothing looks again.
const AGAIN_TICKS: u64 = 8_000 / TICK_MS;
/// How far around the store, or around the peasant, it looks.
const NEAR_STORE: u32 = 20;
const NEAR: u32 = 30;
/// A task is taken up only with a store for it this near.
const HAUL: u32 = 30;
/// How many peasants go by themselves to one mine and to one tree.
const MINERS: usize = 12;
const CHOPPERS: usize = 2;
/// How many builders of a farm wait for one cow while there is no other.
const HERDERS: usize = 3;
/// How often who built a farm looks whether it has its first cow.
const COW_TICKS: u64 = 2_000 / TICK_MS;

/// The peasants at work at `j`, or on their way there.
fn hands(sim: &Simulation, j: usize) -> usize {
    (sim.gameplay.actors.iter())
        .filter(|a| a.intent == Some(Intent::Harvest(j)))
        .count()
}
/// Whether `j` is something to gather for a peasant of `owner`, with room for
/// one more.
fn task(sim: &Simulation, m: &MissionWorld, owner: u8, j: usize) -> bool {
    let x = &m.objects[j];
    if !alive(x) {
        return false;
    }
    match x.class {
        class::COW => {
            x.owner == owner
                && sim.objects[j].mana >= sim.objects[j].max_mana
                && !sim.gameplay.actors[j].doomed
                && hands(sim, j) == 0
        }
        class::RES_GOLD | class::RES_STONE => hands(sim, j) < MINERS,
        class::FIELD => {
            x.owner == owner && x.flags & FLAG_CONSTRUCTION == 0 && hands(sim, j) == 0
        }
        _ => false,
    }
}
/// The load that comes out of a task, for [`store_accepts`].
fn load(class: usize) -> [u32; 4] {
    match class {
        class::RES_GOLD => [1, 0, 0, 0],
        class::RES_STONE => [0, 1, 0, 0],
        class::COW | class::FIELD => [0, 0, 1, 0],
        _ => [0, 0, 0, 1],
    }
}
/// A completed store of the kingdom takes `load` near the cell.
fn hauled(m: &MissionWorld, lib: &ObjectLibrary, owner: u8, p: [u16; 2], load: [u32; 4]) -> bool {
    m.objects.iter().any(|s| {
        s.owner == owner
            && alive(s)
            && s.flags & FLAG_CONSTRUCTION == 0
            && store_accepts(s, load, false)
            && distance_to_area(p, [s.x, s.y], footprint(lib, s)) <= HAUL
    })
}
fn gather(sim: &mut Simulation, i: usize, work: Intent) {
    let a = &mut sim.gameplay.actors[i];
    a.settle = None;
    a.work_target = None;
    a.work_cell = None;
    a.intent = Some(work);
    halt(a);
}
/// The nearest of the tasks `found` the peasant can walk to.
fn first_open(
    sim: &mut Simulation,
    m: &MissionWorld,
    g: &MapGrid,
    lib: &ObjectLibrary,
    i: usize,
    mut found: Vec<(u32, usize)>,
) -> Option<(u32, usize)> {
    found.sort_unstable();
    found.into_iter().find(|&(_, j)| {
        let rect = movement::footprint_rect(lib, &m.objects[j]);
        movement::opens(sim, m, g, lib, i, rect, 1)
    })
}
/// The work of the store the peasant built: a mine for a storehouse, a tree
/// for a sawmill, a cow or a field for a farm.
fn for_store(
    sim: &mut Simulation,
    m: &MissionWorld,
    g: &MapGrid,
    lib: &ObjectLibrary,
    i: usize,
    store: usize,
) -> Option<Intent> {
    let s = m.objects.get(store)?;
    let owner = m.objects[i].owner;
    if !alive(s) || s.owner != owner || s.flags & FLAG_CONSTRUCTION != 0 {
        return None;
    }
    let kinds: &[usize] = match s.class_name() {
        "storage" => &[class::RES_GOLD, class::RES_STONE],
        "farm" => &[class::COW, class::FIELD],
        "lumber" => {
            return tree(sim, m, g, lib, i, NEAR as i32, true).map(|(p, _)| Intent::Chop(p));
        }
        _ => return None,
    };
    let found = (0..m.objects.len())
        .filter(|&j| kinds.contains(&m.objects[j].class))
        .map(|j| (distance(lib, s, &m.objects[j]), j))
        .filter(|&(d, _)| d <= NEAR_STORE)
        .filter_map(|(d, j)| {
            let x = &m.objects[j];
            if x.class != class::COW {
                return task(sim, m, owner, j).then_some((d, j));
            }
            // A cow that is still fattening is waited for, and one with a
            // peasant comes after all the free ones.
            let near = hands(sim, j);
            (alive(x) && x.owner == owner && !sim.gameplay.actors[j].doomed && near < HERDERS)
                .then_some((d + near as u32 * 1000, j))
        })
        .collect();
    first_open(sim, m, g, lib, i, found).map(|(_, j)| Intent::Harvest(j))
}
/// Any task near the peasant: the nearest cow, mine, field or tree it can
/// walk to, with a store for what it gives.
fn anything(
    sim: &mut Simulation,
    m: &MissionWorld,
    g: &MapGrid,
    lib: &ObjectLibrary,
    i: usize,
) -> Option<Intent> {
    let o = &m.objects[i];
    let found = (0..m.objects.len())
        .filter(|&j| {
            let x = &m.objects[j];
            matches!(
                x.class,
                class::COW | class::RES_GOLD | class::RES_STONE | class::FIELD
            )
        })
        .map(|j| (distance(lib, o, &m.objects[j]), j))
        .filter(|&(d, j)| {
            let x = &m.objects[j];
            d <= NEAR
                && task(sim, m, o.owner, j)
                && hauled(m, lib, o.owner, [x.x, x.y], load(x.class))
        })
        .collect();
    let near = first_open(sim, m, g, lib, i, found);
    let wood = tree(sim, m, g, lib, i, NEAR as i32, true)
        .filter(|&(p, _)| hauled(m, lib, o.owner, p, load(0)));
    match (near, wood) {
        (Some((d, j)), Some((_, w))) if d <= w => Some(Intent::Harvest(j)),
        (_, Some((p, _))) => Some(Intent::Chop(p)),
        (Some((_, j)), None) => Some(Intent::Harvest(j)),
        (None, None) => None,
    }
}
/// The tree nearest to the peasant on foot within `reach` cells, and how far
/// it is. With `spread`, a tree that already has its woodcutters is left
/// alone. Units in the way do not count: they move.
pub(super) fn tree(
    sim: &Simulation,
    m: &MissionWorld,
    g: &MapGrid,
    lib: &ObjectLibrary,
    i: usize,
    reach: i32,
    spread: bool,
) -> Option<([u16; 2], u32)> {
    let o = &m.objects[i];
    let side = g.side as i32;
    let (ox, oy) = (o.x as i32, o.y as i32);
    let standing = (m.objects.iter().enumerate()).filter(|(_, x)| !mobile(x));
    let blocked = occupied_by(g, m, lib, standing, Some(i), false);
    let bridges = bridge_cells(g, m, lib);
    let mut taken: BTreeMap<[u16; 2], usize> = BTreeMap::new();
    if spread {
        for (w, a) in sim.gameplay.actors.iter().enumerate() {
            if let Some(Intent::Chop(p)) = a.intent
                && w != i
            {
                *taken.entry(p).or_default() += 1;
            }
        }
    }
    let wide = (2 * reach + 1) as usize;
    let mut seen = vec![false; wide * wide];
    let mut queue = VecDeque::from([(ox, oy, 0u32)]);
    seen[reach as usize * wide + reach as usize] = true;
    while let Some((x, y, d)) = queue.pop_front() {
        for (dx, dy) in [
            (-1, -1),
            (0, -1),
            (1, -1),
            (-1, 0),
            (1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ] {
            let (nx, ny) = (x + dx, y + dy);
            let (rx, ry) = (nx - ox + reach, ny - oy + reach);
            if nx < 0
                || ny < 0
                || nx >= side
                || ny >= side
                || rx < 0
                || ry < 0
                || rx > 2 * reach
                || ry > 2 * reach
            {
                continue;
            }
            let s = &mut seen[ry as usize * wide + rx as usize];
            if std::mem::replace(s, true) {
                continue;
            }
            let q = [nx as u16, ny as u16];
            if tree_at(g, lib, q) {
                if taken.get(&q).is_none_or(|&n| n < CHOPPERS) {
                    return Some((q, d + 1));
                }
                continue;
            }
            let k = ny as usize * g.side + nx as usize;
            if !blocked[k] && (terrain_free(g, lib, o, q, false) || bridges[k]) {
                queue.push_back((nx, ny, d + 1));
            }
        }
    }
    None
}
/// One step of the peasants who built something and got no order since.
pub(super) fn look(sim: &mut Simulation, m: &MissionWorld, g: &MapGrid, lib: &ObjectLibrary) {
    for i in 0..sim.gameplay.actors.len().min(m.objects.len()) {
        let Some((store, since)) = sim.gameplay.actors[i].settle else {
            continue;
        };
        let o = &m.objects[i];
        if !alive(o) || o.class != class::PEON || ai_managed(sim, m, i) {
            sim.gameplay.actors[i].settle = None;
            continue;
        }
        let a = &mut sim.gameplay.actors[i];
        match a.intent {
            None => {}
            // The other sites it goes on to, and what it does by itself when
            // it is attacked: the wait starts again afterwards.
            Some(Intent::Build(_)) => {
                a.settle = Some((store, None));
                continue;
            }
            Some(_) if a.automatic => {
                a.settle = Some((store, None));
                continue;
            }
            Some(_) => {
                a.settle = None;
                continue;
            }
        }
        if o.flags & FLAG_HELD != 0 || carried(o) {
            a.settle = Some((store, None));
            continue;
        }
        let since = since.unwrap_or(sim.ticks);
        a.settle = Some((store, Some(since)));
        let waited = sim.ticks - since;
        // The first cow of a new farm may still be on its way.
        let farm = || m.objects.get(store).is_some_and(|s| s.class == class::FARM);
        let work = if waited == STORE_TICKS
            || (STORE_TICKS..LOOK_TICKS).contains(&waited)
                && (waited - STORE_TICKS) % COW_TICKS == 0
                && farm()
        {
            for_store(sim, m, g, lib, i, store)
        } else if waited >= LOOK_TICKS && (waited - LOOK_TICKS) % AGAIN_TICKS == 0 {
            anything(sim, m, g, lib, i)
        } else {
            None
        };
        if let Some(work) = work {
            gather(sim, i, work);
        }
    }
}
