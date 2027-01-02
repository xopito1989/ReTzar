//! What version 24 adds to the rules: allies who win together, peasants who
//! find work by themselves, the light of the magic vision, and items one to
//! a cell that go from hand to hand.

use super::fix_tests::Table;
use super::tests::request;
use super::travel_tests::TREE;
use super::*;
use crate::test_game;

fn class_of(name: &str) -> usize {
    CLASSES.iter().position(|&s| s == name).unwrap()
}

/// A network game of `n` persons on a random map, with their teams.
fn match_of(teams: &[u8]) -> test_game::World {
    let assets = crate::assets::GameAssets::open(crate::vfs::test_root()).unwrap();
    let mut w = test_game::open(&assets, teams.len(), Default::default());
    w.m.network = true;
    w.m.diplomacy = vec![0x10; 64];
    for k in &mut w.m.kingdoms {
        k.computer = false;
        k.ai_mode = 0;
    }
    w.sim.gameplay.ai.players.clear();
    for (a, t) in teams.iter().enumerate() {
        for (b, u) in teams.iter().enumerate() {
            if a != b && *t != 0 && t == u {
                w.m.diplomacy[a * 8 + b] = 0x41;
            }
        }
    }
    w
}
fn run(w: &mut test_game::World, c: &Catalog, n: u64) {
    super::tests::ticks(&mut w.sim, &mut w.m, &mut w.grid, &w.lib, c, n);
}
fn wipe_out(w: &mut test_game::World, k: u8) {
    for o in w.m.objects.iter_mut().filter(|o| o.owner == k) {
        o.flags |= FLAG_INACTIVE;
    }
    // The end test follows a death, as in `kill`.
    w.sim.gameplay.script.end_due = true;
}
fn outcomes(w: &test_game::World, n: u8) -> Vec<Option<bool>> {
    (1..=n)
        .map(|p| scripting::network_outcome(&w.sim.gameplay.script, p))
        .collect()
}

#[test]
#[ignore = "Requires the game data (TZAR_DATA_ROOT: the installation or ReTzar.dat)"]
fn a_team_wins_together_when_its_enemies_are_gone() {
    const WON: Option<bool> = Some(true);
    const LOST: Option<bool> = Some(false);
    let assets = crate::assets::GameAssets::open(crate::vfs::test_root()).unwrap();
    let c = Catalog::load(&assets).unwrap();
    // Teams, who goes and how (true gives up, false is destroyed), and how
    // each ends.
    type Case = (&'static [u8], &'static [(u8, bool)], &'static [Option<bool>]);
    let cases: [Case; 8] = [
        (&[0, 0], &[(2, false)], &[WON, LOST]),
        (&[0, 0], &[(1, true)], &[LOST, WON]),
        (&[1, 1, 2, 2], &[(3, false), (4, false)], &[WON, WON, LOST, LOST]),
        (&[1, 2, 1, 2], &[(1, true), (3, false)], &[LOST, WON, LOST, WON]),
        // One of the winners fell on the way: the other wins, it does not.
        (&[1, 1, 2, 2], &[(2, false), (3, true), (4, true)], &[WON, LOST, LOST, LOST]),
        (
            &[1, 1, 1, 2, 2, 2],
            &[(4, true), (5, false), (6, true)],
            &[WON, WON, WON, LOST, LOST, LOST],
        ),
        (
            &[1, 2, 2, 2],
            &[(1, false)],
            &[LOST, WON, WON, WON],
        ),
        // Everybody for themselves: the last one.
        (&[0, 0, 0], &[(1, true), (2, false)], &[LOST, LOST, WON]),
    ];
    for (teams, gone, end) in cases {
        let mut w = match_of(teams);
        run(&mut w, &c, 60);
        for (n, &(k, resigns)) in gone.iter().enumerate() {
            let before = outcomes(&w, teams.len() as u8);
            assert!(!w.sim.gameplay.script.decided, "{teams:?} {n} {before:?}");
            if resigns {
                scripting::resign(&mut w.sim, &w.m, k);
            } else {
                wipe_out(&mut w, k);
            }
            run(&mut w, &c, 60);
        }
        assert!(w.sim.gameplay.script.decided, "{teams:?} goes on");
        assert_eq!(outcomes(&w, teams.len() as u8), end, "{teams:?}");
    }
    // An alliance broken on the way is none: the two go on alone.
    let mut w = match_of(&[1, 1, 2]);
    w.m.diplomacy[8] = 0x10;
    wipe_out(&mut w, 3);
    run(&mut w, &c, 60);
    assert!(!w.sim.gameplay.script.decided);
    // Nor do friends who never had an enemy win at the start.
    let mut w = match_of(&[1, 1]);
    run(&mut w, &c, 200);
    assert!(!w.sim.gameplay.script.decided);
}

/// The table with a storehouse beside two mines, built by `n` peasants.
fn storehouse(n: usize) -> (Table, Vec<usize>, [usize; 2], usize) {
    let mut t = Table::new(1);
    let store = t.put(51, 1, 1, [30, 30]);
    let gold = t.put(class::RES_GOLD, 0, 0, [36, 30]);
    let stone = t.put(class::RES_STONE, 0, 0, [30, 37]);
    for j in [gold, stone] {
        t.m.objects[j].data.resize(64, 0);
        t.m.objects[j].data[58..62].copy_from_slice(&5000u32.to_le_bytes());
    }
    let peons: Vec<usize> = (0..n as u16)
        .map(|k| t.put(class::PEON, 1, 1, [28 + k, 35]))
        .collect();
    t.m.objects[store].flags |= FLAG_CONSTRUCTION;
    let a = &mut t.sim.gameplay.actors[store];
    (a.construction, a.construction_total) = (20, 20);
    let mut build = request("context", peons.clone(), [30, 30], Some(store));
    build.selected = peons.clone();
    t.order(&build).unwrap();
    for _ in 0..200 {
        t.ticks(5);
        if t.m.objects[store].flags & FLAG_CONSTRUCTION == 0 {
            return (t, peons, [gold, stone], store);
        }
    }
    panic!("the storehouse is never finished");
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn the_builders_of_a_storehouse_go_to_its_mines_after_ten_seconds() {
    let (mut t, peons, mines, _) = storehouse(3);
    t.ticks(140);
    for &i in &peons {
        assert_eq!(t.intent(i), None, "they wait first");
    }
    t.ticks(60);
    for &i in &peons {
        let at = matches!(t.intent(i), Some(Intent::Harvest(j)) if mines.contains(j));
        assert!(at, "{:?}", t.intent(i));
    }
    // And they bring in what they dig.
    let before = t.m.kingdoms[0].resources;
    t.ticks(3000);
    let now = t.m.kingdoms[0].resources;
    assert!(now[0] + now[1] > before[0] + before[1]);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn an_order_ends_the_wait_of_a_builder() {
    let (mut t, peons, _, _) = storehouse(2);
    t.ticks(60);
    t.order(&request("move", vec![peons[0]], [50, 50], None)).unwrap();
    t.order(&Request::command("stop", vec![peons[1]])).unwrap();
    t.ticks(3000);
    assert_eq!(t.intent(peons[0]), None);
    assert_eq!(t.at(peons[0]), [50, 50]);
    assert_eq!(t.intent(peons[1]), None, "who was told to stop stays");
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn who_built_anything_looks_for_a_task_after_two_minutes() {
    let mut t = Table::new(1);
    // A house; a mine near the castle that can be reached, and another one
    // closer behind water.
    let house = t.put(class_of("house"), 1, 1, [24, 10]);
    let mine = t.put(class::RES_GOLD, 0, 0, [14, 16]);
    let shut = t.put(class::RES_GOLD, 0, 0, [30, 12]);
    for y in 9..17 {
        for x in 27..36 {
            let edge = !(29..=33).contains(&x) || !(11..=14).contains(&y);
            if edge {
                t.g.cells[y * 64 + x] = 0;
            }
        }
    }
    let builder = t.put(class::PEON, 1, 1, [23, 14]);
    let idle = t.put(class::PEON, 1, 1, [22, 16]);
    t.m.objects[house].flags |= FLAG_CONSTRUCTION;
    let a = &mut t.sim.gameplay.actors[house];
    (a.construction, a.construction_total) = (20, 20);
    t.click_on(&[builder], house);
    for _ in 0..100 {
        t.ticks(5);
        if t.m.objects[house].flags & FLAG_CONSTRUCTION == 0 {
            break;
        }
    }
    assert_eq!(t.m.objects[house].flags & FLAG_CONSTRUCTION, 0);
    t.ticks(1880);
    assert_eq!(t.intent(builder), None, "not before two minutes");
    t.ticks(100);
    assert_eq!(t.intent(builder), Some(&Intent::Harvest(mine)), "not {shut}");
    // Who built nothing is left alone.
    t.ticks(1000);
    assert_eq!(t.intent(idle), None);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_woodcutter_goes_on_to_another_tree_and_never_to_one_out_of_reach() {
    let mut t = Table::new(1);
    let lumber = t.put(class_of("lumber"), 1, 1, [20, 20]);
    t.m.objects[lumber].flags &= !FLAG_CONSTRUCTION;
    let at = |x: usize, y: usize| y * 64 + x;
    t.g.cells[at(27, 22)] = TREE;
    // The next one far beyond the original's look, and one closer on an
    // island.
    t.g.cells[at(43, 24)] = TREE;
    for y in 26..33 {
        for x in 26..33 {
            t.g.cells[at(x, y)] = 0;
        }
    }
    t.g.cells[at(29, 29)] = TREE;
    let peon = t.put(class::PEON, 1, 1, [26, 21]);
    t.click(&[peon], None, [27, 22]);
    assert!(matches!(t.intent(peon), Some(Intent::Chop([27, 22]))));
    let mut seen = false;
    for _ in 0..2000 {
        t.ticks(10);
        if t.intent(peon) == Some(&Intent::Chop([43, 24])) {
            seen = true;
            break;
        }
        assert_ne!(t.intent(peon), Some(&Intent::Chop([29, 29])));
    }
    assert!(seen, "{:?}", t.intent(peon));
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn the_magic_vision_lights_ten_cells_for_ten_seconds() {
    let mut t = Table::new(1);
    t.m.game_rules.no_fog = false;
    t.sim.fog = crate::simulation::Fog::new(64);
    let priest = t.put(class_of("priest"), 1, 1, [10, 12]);
    let foe = t.put(class::FOOTMAN, 2, 1, [45, 45]);
    t.sim.objects[priest].max_mana = 60_000;
    t.sim.objects[priest].mana = 60_000;
    t.research(1, &["te_magicvision"]);
    t.ticks(2);
    let at = |x: usize, y: usize| y * 64 + x;
    assert!(!t.sim.fog.explored[at(44, 44)]);
    let aim = request("", vec![], [44, 44], None);
    cast(
        &mut t.sim, &mut t.m, &t.g, &t.lib, &t.c, priest, "spell_magicvision", &aim,
    )
    .unwrap();
    let mut lit = 0u32;
    let mut most = 0;
    for _ in 0..1000 {
        t.ticks(1);
        if t.sim.fog.visible[at(44, 44)] {
            lit += 1;
            for y in 0..64usize {
                for x in 0..64usize {
                    if t.sim.fog.visible[at(x, y)] && x > 28 && y > 28 {
                        most = most.max(x.abs_diff(44).max(y.abs_diff(44)));
                    }
                }
            }
        } else if lit > 0 {
            break;
        }
    }
    // Ten seconds on the player's watch, eight on the game's.
    assert!((155..=165).contains(&lit), "{lit} ticks");
    assert!((9..=11).contains(&most), "{most} cells");
    assert!(t.sim.fog.explored[at(44, 44)] && !t.sim.fog.visible[at(44, 44)]);
    assert!(!t.sim.fog.visible[at(45, 45)], "{foe} is hidden again");
}

fn lying_on(t: &Table) -> Vec<[u16; 2]> {
    let mut cells: Vec<_> = (t.m.objects.iter())
        .filter(|o| carried(o) && alive(o) && o.flags & FLAG_HELD == 0)
        .map(|o| [o.x, o.y])
        .collect();
    cells.sort_unstable();
    cells
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn no_cell_has_two_items() {
    let mut t = Table::new(1);
    // Every kind, all put on the same cell.
    let kinds = [
        class::ITEM_PLUSPLUS,
        class::ITEM_HEALTH,
        class::ITEM_MAGIC,
        class::ITEM_SCROLL,
        class::ITEM_PLUSPLUS,
    ];
    let items: Vec<usize> = kinds.iter().map(|&k| t.put(k, 0, 0, [30, 30])).collect();
    for kind in 0..4 {
        spawn_resources(&mut t.sim, &mut t.m, &t.g, &t.lib, [30, 30], kind, 50, "item_gold").unwrap();
    }
    t.ticks(2);
    let cells = lying_on(&t);
    assert_eq!(cells.len(), 9);
    let mut one = cells.clone();
    one.dedup();
    assert_eq!(cells, one);
    assert_eq!([t.m.objects[items[0]].x, t.m.objects[items[0]].y], [30, 30], "the first stays");
    // Left on a cell with an item it goes beside it.
    let man = t.put(class::FOOTMAN, 1, 1, [28, 28]);
    let sword = t.put(class::ITEM_PLUSPLUS, 0, 0, [28, 29]);
    t.order(&request("pick_item", vec![man], [28, 29], Some(sword))).unwrap();
    t.ticks(60);
    assert_eq!(t.sim.objects[sword].holder, Some(man));
    t.order(&request("item_drop", vec![sword], [30, 30], None)).unwrap();
    t.ticks(100);
    assert_eq!(t.sim.objects[sword].holder, None);
    let cells = lying_on(&t);
    let mut one = cells.clone();
    one.dedup();
    assert_eq!((cells.len(), one.len()), (10, 10));
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn an_item_with_no_room_around_stays_in_its_inventory() {
    let mut t = Table::new(1);
    let man = t.put(class::FOOTMAN, 1, 1, [40, 40]);
    let sword = t.put(class::ITEM_PLUSPLUS, 0, 0, [40, 41]);
    t.order(&request("pick_item", vec![man], [40, 41], Some(sword))).unwrap();
    t.ticks(60);
    // Water all around the point, further than an item looks.
    for y in 5..30 {
        for x in 35..60 {
            t.g.cells[y * 64 + x] = 0;
        }
    }
    let refused = t.order(&request("item_drop", vec![sword], [47, 17], None));
    assert!(refused.is_err());
    t.ticks(100);
    assert_eq!(t.sim.objects[sword].holder, Some(man));
    assert_eq!(t.sim.objects[man].contents, [sword]);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn items_go_from_hand_to_hand_and_are_never_lost_nor_doubled() {
    let mut t = Table::new(1);
    let man = t.put(class::FOOTMAN, 1, 1, [28, 28]);
    let friend = t.put(class::FOOTMAN, 1, 1, [36, 28]);
    let foe = t.put(class::FOOTMAN, 2, 1, [28, 60]);
    let catapult = t.put(19, 1, 1, [36, 36]);
    let mut items = Vec::new();
    for k in 0..6 {
        let j = t.put(class::ITEM_PLUSPLUS, 0, 0, [27, 26 - k]);
        items.push(j);
    }
    let (capacity, taken) = (holder_capacity(&t.sim, &t.m, &t.lib, friend), items[0]);
    let hold = |t: &mut Table, who: usize, j: usize| {
        t.sim.objects[j].holder = Some(who);
        t.sim.objects[who].contents.push(j);
        t.m.objects[j].flags |= FLAG_HELD;
    };
    hold(&mut t, man, taken);
    let owners = |t: &Table, j: usize| {
        let n = t.sim.objects.iter().filter(|o| o.contents.contains(&j)).count();
        (t.sim.objects[j].holder, n)
    };
    // An enemy and a catapult take nothing.
    for no in [foe, catapult] {
        let cell = [t.m.objects[no].x, t.m.objects[no].y];
        assert!(t.order(&request("item_drop", vec![taken], cell, Some(no))).is_err());
        assert_eq!(owners(&t, taken), (Some(man), 1));
    }
    t.order(&request("item_drop", vec![taken], [36, 28], Some(friend))).unwrap();
    t.ticks(200);
    assert_eq!(owners(&t, taken), (Some(friend), 1));
    // Full on arrival: it stays with who carried it.
    hold(&mut t, man, items[1]);
    position(&mut t.m.objects[man], [28, 28]);
    t.order(&request("item_drop", vec![items[1]], [36, 28], Some(friend))).unwrap();
    for &j in items[2..].iter().take(capacity - 1) {
        hold(&mut t, friend, j);
    }
    t.ticks(200);
    if t.sim.objects[friend].contents.len() == capacity {
        assert_eq!(owners(&t, items[1]), (Some(man), 1));
        // And asked again it is refused at once.
        assert!(t.order(&request("item_drop", vec![items[1]], [36, 28], Some(friend))).is_err());
    } else {
        assert_eq!(owners(&t, items[1]), (Some(friend), 1));
    }
    // To an ally, too.
    t.ally(1);
    let ally = foe;
    let spare = t.sim.objects[man].contents.first().copied().unwrap_or_else(|| {
        let j = t.put(class::ITEM_PLUSPLUS, 0, 0, [1, 1]);
        hold(&mut t, man, j);
        j
    });
    let cell = [t.m.objects[ally].x, t.m.objects[ally].y];
    t.order(&request("item_drop", vec![spare], cell, Some(ally))).unwrap();
    t.ticks(900);
    assert_eq!(owners(&t, spare), (Some(ally), 1));
}
