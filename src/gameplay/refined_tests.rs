//! What the rules of protocol 17 bring: the hunt of a kind with Alt, the
//! sites that light their own cells, the end that stops the game, the
//! explorers that sweep round their point and the cowherds that stay by
//! their cow. Each on the original data, and each against the old rules.

use super::fix_tests::Table;
use super::tests::ticks;
use super::*;
use crate::world::CLASSES;

fn class_of(name: &str) -> usize {
    CLASSES.iter().position(|&s| s == name).unwrap()
}
impl Table {
    fn hunt(&mut self, band: &[usize], j: usize) {
        let cell = [self.m.objects[j].x, self.m.objects[j].y];
        self.order(&Request {
            order: "context".into(),
            selected: band.to_vec(),
            cell: Some(cell),
            target: Some(j),
            alt: true,
            ..Default::default()
        })
        .unwrap();
    }
    /// Own units that outlive the test.
    fn band(&mut self, name: &str, cells: &[[u16; 2]]) -> Vec<usize> {
        (cells.iter())
            .map(|&cell| {
                let i = self.put(class_of(name), 1, 1, cell);
                self.m.objects[i].max_health = 9000;
                self.m.objects[i].health = 9000;
                i
            })
            .collect()
    }
    fn prey(&self, i: usize) -> Option<usize> {
        match self.intent(i) {
            Some(&Intent::Attack(j)) => Some(j),
            _ => None,
        }
    }
    /// An enemy that stands where it is put.
    fn dummy(&mut self, name: &str, cell: [u16; 2], health: u16) -> usize {
        let i = self.put(class_of(name), 2, 1, cell);
        self.m.objects[i].max_health = health as _;
        self.m.objects[i].health = health as _;
        self.sim.gameplay.actors[i].stance = 2;
        i
    }
    fn standing(&self, i: usize) -> bool {
        alive(&self.m.objects[i]) && self.m.objects[i].flags & FLAG_DYING == 0
    }
    fn hide_all(&mut self) {
        self.m.game_rules.no_fog = false;
        self.sim.fog = crate::simulation::Fog::new(self.g.side);
        self.sim.refresh_visibility(&self.m, None);
    }
    /// The cells `kingdom` cannot see any of, at most `r` from `p`.
    fn unknown_round(&self, p: [u16; 2], r: i32) -> usize {
        let side = self.g.side as i32;
        let mut n = 0;
        for y in (p[1] as i32 - r).max(0)..=(p[1] as i32 + r).min(side - 1) {
            for x in (p[0] as i32 - r).max(0)..=(p[0] as i32 + r).min(side - 1) {
                n += unknown_cell(&self.sim.fog, [x, y]) as usize;
            }
        }
        n
    }
    fn explore(&mut self, units: &[usize], cell: [u16; 2]) {
        self.order(&Request {
            order: "explore".into(),
            selected: units.to_vec(),
            cell: Some(cell),
            ..Default::default()
        })
        .unwrap();
    }
}

/// Archers, infantry, cavalry and all of them together, against archers
/// behind a line of nearer footmen: every one goes for the archers, whatever
/// it is itself, each for the one nearest to it.
#[test]
#[ignore = "Requires the installed original game archives"]
fn every_unit_hunts_the_kind_it_was_shown_and_then_whoever_is_nearest() {
    for band in [
        ["archer"; 4],
        ["footman"; 4],
        ["knight"; 4],
        ["archer", "footman", "knight", "pikeman"],
        ["mage", "monk", "enichar", "horse_archer"],
    ] {
        let mut t = Table::new(1);
        let own: Vec<usize> = (0..4)
            .map(|k| {
                // Each from a civilization that has it.
                let civ = match band[k] {
                    "monk" => 3,
                    "enichar" | "horse_archer" => 2,
                    _ => 1,
                };
                t.put(class_of(band[k]), 1, civ, [20, 22 + 6 * k as u16])
            })
            .collect();
        // A priest that shoots only strikes what leaves no body (0x4ea5a0),
        // with Alt too: the others go without it.
        let priest = t.put(class_of("priest"), 1, 1, [16, 30]);
        for &i in &own {
            t.m.objects[i].max_health = 9000;
            t.m.objects[i].health = 9000;
        }
        let near: Vec<usize> = (0..4)
            .map(|k| t.dummy("footman", [26, 24 + 6 * k], 60))
            .collect();
        let archers: Vec<usize> = (0..4)
            .map(|k| t.dummy("archer", [36, 22 + 6 * k], 60))
            .collect();
        let peon = t.dummy("peon", [44, 30], 40);
        assert!(!combat::can_attack(&t.sim, &t.m, &t.lib, &t.c, priest, archers[1], true));
        t.hunt(&[&own[..], &[priest]].concat(), archers[1]);
        assert_eq!(t.prey(priest), None);
        // The one shown is only an example of what to go for.
        for (k, &i) in own.iter().enumerate() {
            assert_eq!(t.prey(i), Some(archers[k]), "{band:?} {k}");
        }
        // No footman and no peasant falls while an archer stands.
        let mut turned = false;
        for _ in 0..12_000 {
            t.ticks(1);
            let archer = archers.iter().any(|&j| t.standing(j));
            if archer {
                for &i in &own {
                    if let Some(j) = t.prey(i) {
                        assert!(
                            t.m.objects[j].class == class_of("archer") || !t.standing(j),
                            "{band:?}: after {j}"
                        );
                    }
                }
                assert!(near.iter().all(|&j| t.standing(j)), "{band:?}");
            } else {
                turned = true;
            }
            if near.iter().chain([&peon]).all(|&j| !t.standing(j)) {
                break;
            }
        }
        assert!(turned, "{band:?}: the archers still stand");
        assert!(
            near.iter().chain([&peon]).all(|&j| !t.standing(j)),
            "{band:?}: somebody was left"
        );
        // Nobody left: a unit stops, or turns to a building in its sight as
        // after any other attack.
        t.ticks(200);
        for &i in &own {
            let left = t.prey(i).map(|j| CLASSES[t.m.objects[j].class]);
            let building = t.prey(i).is_some_and(|j| t.m.objects[j].building());
            assert!(
                building || t.intent(i).is_none(),
                "{band:?}: {left:?} {:?}",
                t.intent(i)
            );
        }
    }
}

/// The one clicked dies or is gone before anybody gets to it, or is where
/// nobody can go: another of the kind, and with none the nearest unit.
#[test]
#[ignore = "Requires the installed original game archives"]
fn a_hunt_goes_on_without_the_one_that_was_clicked() {
    // Dead by another hand on the way.
    let mut t = Table::new(1);
    let own = t.band("footman", &[[20, 28], [20, 30], [20, 32]]);
    let first = t.dummy("archer", [32, 30], 5000);
    let other = t.dummy("archer", [44, 30], 5000);
    let close = t.dummy("footman", [26, 34], 5000);
    t.hunt(&own, first);
    t.ticks(40);
    assert!(own.iter().all(|&i| t.prey(i) == Some(first)));
    kill(&mut t.sim, &mut t.m, &t.g, &t.lib, first);
    t.ticks(40);
    assert!(own.iter().all(|&i| t.prey(i) == Some(other)), "{own:?}");
    // The last of the kind is gone in the middle of the fight.
    t.ticks(1200);
    assert!(t.m.objects[other].health < 5000);
    t.m.objects[other].flags |= FLAG_INACTIVE;
    t.ticks(40);
    assert!(own.iter().all(|&i| t.prey(i) == Some(close)), "{own:?}");

    // Shut in by water: footmen cannot get there, and do not stand and wait.
    let mut t = Table::new(1);
    for y in 26..=34 {
        for x in 36..=44 {
            if !(39..=41).contains(&x) || !(29..=31).contains(&y) {
                t.g.cells[y * 64 + x] = 0;
            }
        }
    }
    movement::refresh(&mut t.sim, &t.m, &t.g, &t.lib);
    let own = t.band("footman", &[[28, 30]])[0];
    let island = t.dummy("archer", [40, 30], 60);
    let land = t.dummy("archer", [28, 50], 60);
    let foe = t.dummy("footman", [24, 44], 60);
    t.hunt(&[own], island);
    t.ticks(2400);
    assert!(!t.standing(land) && !t.standing(foe), "{:?}", t.intent(own));
    assert!(t.standing(island));
}

/// Without Alt nothing of the hunt happens, and any later order ends it.
#[test]
#[ignore = "Requires the installed original game archives"]
fn only_alt_hunts_and_another_order_ends_it() {
    let mut t = Table::new(1);
    let own = t.band("footman", &[[20, 30]])[0];
    let near = t.dummy("archer", [28, 30], 5000);
    let far = t.dummy("archer", [36, 30], 5000);
    t.click_on(&[own], far);
    let a = &t.sim.gameplay.actors[own];
    assert_eq!((a.hunting, a.attack_type), (false, None));
    assert_eq!(t.prey(own), Some(far));
    t.hunt(&[own], far);
    assert_eq!(t.prey(own), Some(near));
    assert!(t.sim.gameplay.actors[own].hunting);
    t.click(&[own], None, [10, 40]);
    assert!(!t.sim.gameplay.actors[own].hunting);
    t.sim.gameplay.actors[own].stance = 2;
    t.ticks(1200);
    assert_eq!((t.at(own), t.intent(own)), ([10, 40], None));
    // One far beyond what a hunt looks at is still the kind to go for.
    let away = t.dummy("pikeman", [60, 60], 5000);
    t.hunt(&[own], away);
    assert_eq!(t.prey(own), Some(away));
    // A game with the old rules goes for the one clicked.
    t.sim.gameplay.rules = 16;
    t.hunt(&[own], far);
    assert_eq!(t.prey(own), Some(far));
    assert!(!t.sim.gameplay.actors[own].hunting);
}

/// A site of every size lights the cells it takes and no others, from the
/// first to the last of its building, for its own kingdom only.
#[test]
#[ignore = "Requires the installed original game archives"]
fn a_site_lights_the_cells_it_takes_and_no_more() {
    let mut sizes = BTreeSet::new();
    for class in class::TOWER_STONE..=class::EVILCASTLE {
        if matches!(class, class::BRIDGE | class::FIELD) {
            continue;
        }
        let mut t = Table::new(1);
        let site = t.put(class, 1, 1, [40, 40]);
        found_site(&mut t.sim, &mut t.m, &t.lib, &t.c, site);
        if t.m.objects[site].flags & FLAG_CONSTRUCTION == 0 {
            continue;
        }
        t.hide_all();
        let [w, h] = footprint(&t.lib, &t.m.objects[site]);
        sizes.insert([w, h]);
        let lit = |t: &Table| -> BTreeSet<[usize; 2]> {
            (30..56)
                .flat_map(|y| (30..56).map(move |x| [x, y]))
                .filter(|&[x, y]| {
                    [[0, 0], [1, 0], [0, 1], [1, 1]]
                        .iter()
                        .all(|d| t.sim.fog.vertex(x + d[0], y + d[1]).1)
                })
                .collect()
        };
        let own: BTreeSet<_> = (0..h)
            .flat_map(|dy| (0..w).map(move |dx| [40 + dx, 40 + dy]))
            .collect();
        let whole = t.m.objects[site].max_health;
        for tenth in [0, 3, 6, 9] {
            t.m.objects[site].health = (whole as u32 * tenth / 10).max(1) as _;
            t.sim.refresh_visibility(&t.m, None);
            assert_eq!(lit(&t), own, "class {class}, {tenth}/10");
        }
        // It is there to be clicked and told apart from a finished one.
        assert!(t.m.objects[site].selectable() && t.sim.visible(&t.m.objects[site]));
        // The enemy's shows nothing, nor does this one to the enemy.
        t.m.objects[site].owner = 2;
        t.sim.refresh_visibility(&t.m, None);
        assert_eq!(lit(&t).len(), 0, "class {class}");
        t.m.objects[site].owner = 1;
        // Razed or called off, it goes dark; what was seen is remembered.
        t.sim.refresh_visibility(&t.m, None);
        assert_eq!(lit(&t), own);
        t.m.objects[site].flags |= FLAG_INACTIVE;
        t.sim.refresh_visibility(&t.m, None);
        assert_eq!(lit(&t).len(), 0);
        assert!(t.sim.fog.at(40, 40).0);
        // The old rules leave it in the dark.
        t.m.objects[site].flags &= !FLAG_INACTIVE;
        t.sim.gameplay.rules = 16;
        t.sim.refresh_visibility(&t.m, None);
        assert_eq!(lit(&t).len(), 0);
    }
    assert!(sizes.len() >= 3, "{sizes:?}");
}

/// A building laid by a peasant: lit when it is founded, when its builder
/// leaves, and dark as soon as it is called off.
#[test]
#[ignore = "Requires the installed original game archives"]
fn a_site_left_by_its_builder_can_still_be_seen_and_called_off() {
    let mut t = Table::new(1);
    t.hide_all();
    position(&mut t.m.objects[1], [36, 40]);
    t.sim.refresh_visibility(&t.m, None);
    t.order(&Request {
        order: "e_house".into(),
        selected: vec![1],
        cell: Some([40, 40]),
        ..Default::default()
    })
    .unwrap();
    let mut site = None;
    for _ in 0..600 {
        t.ticks(1);
        site = (0..t.m.objects.len()).find(|&i| {
            t.m.objects[i].class == class::HOUSE && t.m.objects[i].flags & FLAG_CONSTRUCTION != 0
        });
        if site.is_some() {
            break;
        }
    }
    let site = site.expect("no site was laid");
    t.click(&[1], None, [10, 40]);
    t.ticks(1200);
    assert_eq!(t.at(1), [10, 40]);
    assert!(t.m.objects[site].flags & FLAG_CONSTRUCTION != 0);
    let [x, y] = t.at(site).map(|v| v as usize);
    assert!(t.sim.fog.vertex(x, y).1 && t.sim.fog.vertex(x + 1, y + 1).1);
    kill(&mut t.sim, &mut t.m, &t.g, &t.lib, site);
    t.ticks(SIGHT_EVERY + 1);
    assert!(!t.sim.fog.vertex(x + 1, y + 1).1);
}

/// Once decided nothing moves any more, whatever the time that passes or
/// what is ordered; until then, and for who watches on after losing in a
/// game that others play, everything goes on.
#[test]
#[ignore = "Requires the installed original game archives"]
fn the_game_stands_still_once_it_is_over() {
    let print = |t: &Table| crate::gameplay::fingerprint(&t.sim, &t.m);
    for (network, won) in [(false, true), (false, false), (true, true), (true, false)] {
        let mut t = Table::new(1);
        t.m.network = network;
        t.put(class::CASTLE, 2, 1, [50, 50]);
        t.click(&[1, 2], None, [60, 5]);
        t.order(&Request::command("e_peon", vec![0])).unwrap();
        t.ticks(END_DELAY_MS / TICK_MS + 1);
        assert!(!over(&t.sim, &t.m));
        resign(&mut t.sim, &t.m, if won { 2 } else { 1 });
        if !network && won {
            // The end comes with the next test, and its window 5 s later:
            // until then the game runs.
            t.sim.gameplay.script.over = Some((true, t.sim.ticks * TICK_MS));
            let at = t.at(1);
            t.ticks(40);
            assert_ne!(t.at(1), at);
            assert!(!over(&t.sim, &t.m));
            t.ticks(END_DELAY_MS / TICK_MS + 1);
        }
        assert!(over(&t.sim, &t.m), "network {network}, won {won}");
        let (ticks, before) = (t.sim.ticks, print(&t));
        t.ticks(2000);
        assert_eq!((t.sim.ticks, print(&t)), (ticks, before));
        // Nobody orders anything either.
        let order = crate::net::Order::Request(Request {
            order: "context".into(),
            selected: vec![1],
            cell: Some([10, 40]),
            ..Default::default()
        });
        let said =
            crate::replay::carry_out(&mut t.sim, &mut t.m, &t.g, &t.lib, &t.c, Some(1), &order);
        assert!(said.is_err());
        assert_eq!(print(&t), before);
    }
    // Three players: one gives up, the other two go on, with its units too.
    let mut t = Table::new(1);
    t.m.network = true;
    let mut third = t.m.kingdoms[1].clone();
    third.team = 2;
    t.m.kingdoms.push(third);
    t.m.diplomacy[18] = 0x40;
    t.put(class::CASTLE, 2, 1, [50, 50]);
    t.put(class::CASTLE, 3, 1, [50, 10]);
    resign(&mut t.sim, &t.m, 1);
    let ticks = t.sim.ticks;
    t.ticks(100);
    assert!(!over(&t.sim, &t.m));
    assert_eq!(t.sim.ticks, ticks + 100);
}

/// The unit walks to the point first, and looks round it before anywhere
/// else, from near to far.
#[test]
#[ignore = "Requires the installed original game archives"]
fn an_explorer_goes_to_its_point_and_sweeps_the_land_round_it() {
    for (point, known) in [([40u16, 36u16], false), ([40, 36], true), ([60, 60], false)] {
        let mut t = Table::new(1);
        t.hide_all();
        if known {
            // A known patch round the point: it goes there all the same.
            t.sim.fog.reveal(40, 36, 9);
            t.sim.fog.remember();
        }
        t.explore(&[1], point);
        let mut arrived = None;
        for n in 0..3000 {
            t.ticks(1);
            let [x, y] = t.at(1);
            if (x - point[0] as i32).abs().max((y - point[1] as i32).abs()) <= 1 {
                arrived = Some(n);
                break;
            }
        }
        assert!(arrived.is_some(), "{point:?}: it never got there");
        // While there is land to see within the zone it does not leave it.
        let mut farthest = 0;
        let mut rings = [0u64; 3];
        let start = t.sim.ticks;
        while t.unknown_round(point, 11) > 0 && t.sim.ticks < start + 20_000 {
            t.ticks(10);
            let [x, y] = t.at(1);
            farthest = farthest.max((x - point[0] as i32).abs().max((y - point[1] as i32).abs()));
            for (k, r) in [4, 8, 11].into_iter().enumerate() {
                if rings[k] == 0 && t.unknown_round(point, r) == 0 {
                    rings[k] = t.sim.ticks - start;
                }
            }
        }
        assert_eq!(t.unknown_round(point, 11), 0, "{point:?}");
        assert!(farthest <= ZONE + 2, "{point:?}: it went {farthest} cells away");
        assert!(rings[0] <= rings[1] && rings[1] <= rings[2], "{rings:?}");
        // Then on to the rest of the map until it is all known.
        while t.intent(1).is_some() && t.sim.ticks < 120_000 {
            t.ticks(100);
        }
        assert_eq!(t.unknown_round([32, 32], 32), 0, "{point:?}");
        println!("{point:?} known {known}: rings {rings:?}, all by {} s", t.sim.ticks / 20);
    }
}

/// Another order ends it at once and leaves nothing behind; one with no way
/// to its point explores where it can, and does not stand for ever.
#[test]
#[ignore = "Requires the installed original game archives"]
fn an_explorer_obeys_other_orders_and_is_not_stuck_by_water_or_trees() {
    let mut t = Table::new(1);
    t.hide_all();
    t.explore(&[1], [40, 36]);
    t.ticks(1500);
    assert!(t.sim.gameplay.actors[1].explore_centre.is_some());
    t.click(&[1], None, [20, 20]);
    let a = &t.sim.gameplay.actors[1];
    assert_eq!((a.explore_centre, a.explore_target), (None, None));
    assert!(a.dead_ends.is_empty());
    t.ticks(1500);
    assert_eq!((t.at(1), t.intent(1)), ([20, 20], None));

    // A lake over the point, and a wood across the way with a gap.
    let mut t = Table::new(1);
    for y in 28..44 {
        for x in 32..48 {
            t.g.cells[y * 64 + x] = 0;
        }
    }
    let tree = (t.lib.trunks as u16 + 2) << 11;
    for y in 0..60 {
        for x in 24..26 {
            t.g.cells[y * 64 + x] |= tree;
        }
    }
    movement::refresh(&mut t.sim, &t.m, &t.g, &t.lib);
    t.hide_all();
    t.explore(&[1, 2], [40, 36]);
    let (mut still, mut longest) = (0u64, 0);
    let mut at = t.at(1);
    while t.sim.ticks < 60_000 && (t.intent(1).is_some() || t.intent(2).is_some()) {
        t.ticks(10);
        let now = t.at(1);
        still = if now == at && t.intent(1).is_some() { still + 10 } else { 0 };
        longest = longest.max(still);
        at = now;
    }
    let side = 64;
    let cells = movement::cells_now(&t.sim, &t.m, &t.g, &t.lib);
    let layer = t.lib.layer(&t.m.objects[1]);
    // Those that can be got to: the wood closes some.
    let mut flood = ai::build::Flood::new(at, [0, 0, side - 1, side - 1], t.g.side);
    let mut left = 0;
    flood.run_levels(u32::MAX, |p, _, _| {
        let open = cells.enterable(layer, p);
        left += (open && unknown_cell(&t.sim.fog, p)) as u32;
        if open && unknown_cell(&t.sim.fog, p) {
            println!("{p:?} left");
        }
        open
    });
    println!("lake: {} s, longest halt {longest} ticks, {left} cells left", t.sim.ticks / 20);
    // One it could not get to, for who stood there, may be left for later.
    assert!(left <= 2, "{left}");
    assert!(longest <= 400, "it stood {longest} ticks");
}

/// On a random map, how much is known after some minutes with the new rules
/// and with the old, and how long the longest halt was. The old went in long
/// lines wherever it liked and left holes; sweeping one zone after another
/// takes somewhat longer for as much land.
#[test]
#[ignore = "Requires the installed original game archives"]
fn exploring_a_real_map_is_not_worse_than_before() {
    let assets = crate::assets::GameAssets::open(crate::vfs::test_root()).unwrap();
    let c = Catalog::load(&assets).unwrap();
    for scouts in [1usize, 3] {
        let mut known = Vec::new();
        for rules in [16, RULES] {
            let mut w = crate::watching::tests::open_seed(&assets, 11, 2);
            for k in &mut w.m.kingdoms {
                k.computer = false;
                k.ai_mode = 0;
            }
            w.sim.gameplay.rules = rules;
            let own = w.m.player();
            let units: Vec<usize> = (0..w.m.objects.len())
                .filter(|&i| w.m.objects[i].owner == own && w.m.objects[i].class == class::PEON)
                .take(scouts)
                .collect();
            assert_eq!(units.len(), scouts);
            // The beasts of the map are no part of this.
            for o in &mut w.m.objects {
                if o.owner != own && (crate::selection::unit(o) || o.class < class::TOWER_STONE) {
                    o.flags |= FLAG_INACTIVE;
                }
            }
            for &i in &units {
                w.m.objects[i].max_health = 60_000;
                w.m.objects[i].health = 60_000;
            }
            let point = [w.m.objects[units[0]].x, w.m.objects[units[0]].y].map(|v| if v < 64 { v + 24 } else { v - 24 });
            w.sim.refresh_visibility(&w.m, None);
            let count = |w: &crate::watching::tests::World| {
                w.sim.fog.explored.iter().filter(|&&b| b).count() * 1000 / w.sim.fog.explored.len()
            };
            let order = Request {
                order: "explore".into(),
                selected: units.clone(),
                cell: Some(point),
                ..Default::default()
            };
            issue(&mut w.sim, &mut w.m, &w.grid, &w.lib, &c, &order).unwrap();
            let mut at = [w.m.objects[units[0]].x, w.m.objects[units[0]].y];
            let (mut still, mut longest, mut line) = (0, 0, Vec::new());
            let begun = std::time::Instant::now();
            for step in 1..=1800u64 {
                ticks(&mut w.sim, &mut w.m, &mut w.grid, &w.lib, &c, 10);
                let now = [w.m.objects[units[0]].x, w.m.objects[units[0]].y];
                // Once all is seen it may stop to fight a building it met.
                let busy = matches!(w.sim.gameplay.actors[units[0]].intent, Some(Intent::Explore(_)));
                still = if now == at && busy { still + 10 } else { 0 };
                longest = longest.max(still);
                at = now;
                if step % 360 == 0 {
                    line.push(count(&w));
                }
            }
            let ways = {
                let cells = movement::cells_now(&w.sim, &w.m, &w.grid, &w.lib);
                let layer = w.lib.layer(&w.m.objects[units[0]]);
                let s = w.grid.side as i32;
                let mut f = ai::build::Flood::new(at.map(i32::from), [0, 0, s - 1, s - 1], w.grid.side);
                let (mut all, mut left) = (0, 0);
                f.run_levels(u32::MAX, |p, _, _| {
                    let open = cells.enterable(layer, p);
                    all += open as u32;
                    left += (open && unknown_cell(&w.sim.fog, p)) as u32;
                    open
                });
                format!("{left} of {all} cells it can get to not seen, busy {}, health {}", w.sim.gameplay.actors[units[0]].intent.is_some(), w.m.objects[units[0]].health)
            };
            println!("{ways}");
            println!(
                "{scouts} scouts, rules {rules}: per mille known every 3 min {line:?}, longest halt {longest} ticks, {:.1} s",
                begun.elapsed().as_secs_f32()
            );
            known.push(line);
            if rules == RULES {
                assert!(longest <= 400, "it stood {longest} ticks");
            }
        }
        let (old, new) = (known[0].last().unwrap(), known[1].last().unwrap());
        assert!(new * 10 >= old * 7, "{known:?}");
    }
}

/// The cowherd stays by the last cow it milked, though the farm where it
/// leaves the milk is far, and goes where the cow goes.
#[test]
#[ignore = "Requires the installed original game archives"]
fn a_cowherd_waits_by_the_cow_it_milked_last() {
    let mut t = Table::new(1);
    let farm = t.put(class::FARM, 1, 1, [14, 30]);
    let cow = t.put(class::COW, 1, 1, [36, 30]);
    t.sim.objects[cow].max_mana = 60;
    t.sim.objects[cow].mana = 60;
    position(&mut t.m.objects[1], [34, 30]);
    t.click_on(&[1], cow);
    // Until it has milked, been to the farm and has nothing to do.
    for _ in 0..6000 {
        t.ticks(1);
        t.sim.objects[cow].mana = t.sim.objects[cow].mana.min(
            if t.sim.gameplay.actors[1].last_cow.is_some() { 3 } else { 60 },
        );
        if t.sim.gameplay.actors[1].last_cow.is_some() && t.sim.gameplay.actors[1].loiter.is_some() {
            break;
        }
    }
    assert_eq!(t.sim.gameplay.actors[1].last_cow, Some(cow), "{:?}", t.intent(1));
    let _ = farm;
    // From the farm it goes back to the cow and stays there.
    let dry = |t: &mut Table, n: u64| {
        let mut seen = Vec::new();
        for _ in 0..n {
            t.sim.objects[cow].mana = 0;
            t.ticks(1);
            seen.push((t.apart(1, cow), t.sim.objects[1].order == OrderState::Moving));
        }
        seen
    };
    dry(&mut t, 900);
    let seen = dry(&mut t, 4000);
    let apart = seen.iter().map(|s| s.0).max().unwrap();
    let walking = seen.iter().filter(|s| s.1).count();
    assert!(apart <= 3 * LOITER_REACH, "{apart} cells away");
    assert!(walking > 0 && 2 * walking < seen.len(), "{walking} of {}", seen.len());
    // The cow is taken elsewhere.
    t.click(&[cow], None, [36, 54]);
    dry(&mut t, 1800);
    let seen = dry(&mut t, 1000);
    assert!(seen.iter().all(|s| s.0 <= 3 * LOITER_REACH), "{:?}", t.at(1));
    // With milk again it works again.
    t.sim.objects[cow].mana = t.sim.objects[cow].max_mana;
    let before = t.sim.gameplay.actors[1].cargo[2];
    t.ticks(600);
    assert!(t.sim.gameplay.actors[1].cargo[2] > before || t.at(1)[0] < 30);
}

/// The one it was sent to, for who never milked; where the cow fell, once
/// dead; the new one after a new order; and nobody else's.
#[test]
#[ignore = "Requires the installed original game archives"]
fn a_cowherd_that_never_milked_waits_by_the_cow_it_was_sent_to() {
    let mut t = Table::new(1);
    let (a, b) = (
        t.put(class::COW, 1, 1, [40, 20]),
        t.put(class::COW, 1, 1, [40, 50]),
    );
    t.put(class::CASTLE, 2, 1, [56, 5]);
    position(&mut t.m.objects[1], [20, 20]);
    let dry = |t: &mut Table, n: u64| {
        for _ in 0..n {
            t.sim.objects[a].mana = 0;
            t.sim.objects[b].mana = 0;
            t.ticks(1);
        }
    };
    dry(&mut t, 1);
    t.click_on(&[1], a);
    dry(&mut t, 1500);
    assert_eq!(t.sim.gameplay.actors[1].last_cow, None);
    assert!(t.apart(1, a) <= 3 * LOITER_REACH, "{:?} {:?}", t.at(1), t.at(a));
    // Another cow by order.
    t.click_on(&[1], b);
    dry(&mut t, 2000);
    assert!(t.apart(1, b) <= 3 * LOITER_REACH, "{:?} {:?}", t.at(1), t.at(b));
    // It dies, with no meat to fetch: the peasant stays where it was, near.
    let place = t.at(b);
    t.m.objects[b].flags |= FLAG_INACTIVE;
    t.m.objects[a].owner = 2;
    t.ally(0x47);
    dry(&mut t, 1500);
    let [x, y] = t.at(1);
    assert!((x - place[0]).abs().max((y - place[1]).abs()) <= 3 * LOITER_REACH);
    // Somebody else's cow is nobody to wait by, near as it is.
    assert!(t.apart(1, a) > 12);
    // A move is a move.
    t.click(&[1], None, [10, 40]);
    t.ticks(1500);
    assert_eq!((t.at(1), t.intent(1)), ([10, 40], None));
}

/// A cow nobody can get to: the peasant does not run up and down.
#[test]
#[ignore = "Requires the installed original game archives"]
fn a_cowherd_does_not_wear_itself_out_for_a_cow_shut_in() {
    let mut t = Table::new(1);
    for y in 26..=34 {
        for x in 36..=44 {
            if !(39..=41).contains(&x) || !(29..=31).contains(&y) {
                t.g.cells[y * 64 + x] = 0;
            }
        }
    }
    movement::refresh(&mut t.sim, &t.m, &t.g, &t.lib);
    let cow = t.put(class::COW, 1, 1, [40, 30]);
    position(&mut t.m.objects[1], [28, 30]);
    t.click_on(&[1], cow);
    let mut moving = 0;
    for _ in 0..4000 {
        t.sim.objects[cow].mana = 0;
        t.ticks(1);
        moving += (t.sim.objects[1].order == OrderState::Moving) as u32;
    }
    assert!(moving < 2000, "{moving} of 4000 ticks walking");
}
