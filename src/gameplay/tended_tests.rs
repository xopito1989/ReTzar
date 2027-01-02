//! What version 25 adds to the rules: potions and books used with Ctrl from
//! the cell beside them, cows that stand while they are milked, Slavery for
//! the Arabs' peasants alone, the storage of supplies that counts once
//! wherever it is researched, and the notices of what happens.

use super::tests::{request, setup, ticks};
use super::*;
use crate::assets::{Edition, GameAssets};

struct Game {
    c: Catalog,
    lib: ObjectLibrary,
    m: MissionWorld,
    g: MapGrid,
    sim: Simulation,
}
impl Game {
    fn new(civ: u8, edition: Edition) -> Self {
        let (mut c, mut lib, mut m, g, sim) = setup(civ);
        if edition != Edition::Original {
            let assets = GameAssets::open(crate::vfs::test_root()).unwrap();
            let assets = assets.of_edition(edition).unwrap();
            c = Catalog::load(&assets).unwrap();
            lib = ObjectLibrary::load(&assets, "grass").unwrap();
            m.game_rules.edition = edition;
        }
        // One player's own kingdom, without the other's hand in it.
        m.kingdoms[1].computer = false;
        let mut game = Self { c, lib, m, g, sim };
        sync(&mut game.sim, &mut game.m, &game.lib);
        game
    }
    fn run(&mut self, n: u64) {
        ticks(
            &mut self.sim,
            &mut self.m,
            &mut self.g,
            &self.lib,
            &self.c,
            n,
        );
    }
    fn order(&mut self, r: &Request) -> std::result::Result<(), String> {
        issue(&mut self.sim, &mut self.m, &self.g, &self.lib, &self.c, r).map(drop)
    }
    fn unit(&mut self, class: usize, owner: u8, at: [u16; 2]) -> usize {
        let civ = self.m.kingdoms.first().map_or(1, |k| k.civilization);
        new_unit(&mut self.sim, &mut self.m, &self.lib, class, owner, civ, at).unwrap()
    }
    fn potion(&mut self, at: [u16; 2]) -> usize {
        let j = self.unit(class::ITEM_HEALTH, 0, at);
        self.m.objects[j].data.resize(110, 0);
        self.m.objects[j].data[0x12..0x14].copy_from_slice(&20u16.to_le_bytes());
        j
    }
    fn at(&self, i: usize) -> [u16; 2] {
        [self.m.objects[i].x, self.m.objects[i].y]
    }
    fn away(&self, i: usize, p: [u16; 2]) -> u16 {
        let o = self.at(i);
        o[0].abs_diff(p[0]).max(o[1].abs_diff(p[1]))
    }
    fn wall(&mut self, p: [usize; 2]) {
        // A tree's trunk, which blocks (0x5072a0).
        let side = self.g.side;
        self.g.cells[p[1] * side + p[0]] |= 4 << 11;
    }
    fn research(&mut self, building: usize, name: &str) {
        self.sim.gameplay.actors[building].jobs.push_back(Job {
            kind: JobKind::Research(name.into()),
            remaining: 1,
            total: 1,
            paid: [0; 4],
            due_ms: Some(0),
            waiting: false,
        });
        self.run(1);
    }
}
fn with_ctrl(order: &str, who: Vec<usize>, cell: [u16; 2], target: usize) -> Request {
    Request {
        ctrl: true,
        ..request(order, who, cell, Some(target))
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_potion_is_drunk_from_the_cell_beside_it() {
    let mut drank = 0;
    for who in 1..=class::MESSIAH {
        let mut t = Game::new(1, Edition::Original);
        let i = t.unit(who, 1, [20, 20]);
        let potion = t.potion([30, 20]);
        let most = t.m.objects[i].max_health;
        if t.order(&with_ctrl("context", vec![i], [30, 20], potion))
            .is_err()
        {
            // Machines have no hands for it, as before.
            assert!(
                who != class::PEON && who != class::FOOTMAN,
                "{}",
                CLASSES[who]
            );
            continue;
        }
        let mut nearest = u16::MAX;
        for _ in 0..1200 {
            t.run(1);
            nearest = nearest.min(t.away(i, [30, 20]));
            if t.sim.gameplay.actors[i].intent.is_none() {
                break;
            }
        }
        if t.at(i) == [20, 20] {
            // A ship on dry land.
            continue;
        }
        drank += 1;
        assert_eq!(nearest, 1, "{} never on it", CLASSES[who]);
        assert_eq!(t.m.objects[i].max_health, most + 20);
        assert!(!alive(&t.m.objects[potion]));
        // It stays there, with nothing left to do.
        let there = t.at(i);
        t.run(100);
        assert_eq!(t.at(i), there);
    }
    assert!(drank >= 16, "{drank}");
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn an_item_among_obstacles_is_used_from_where_there_is_room() {
    let mut t = Game::new(1, Edition::Original);
    let i = t.unit(class::FOOTMAN, 1, [20, 20]);
    let potion = t.potion([30, 20]);
    // Shut in but for the farthest corner.
    for y in 19..=21 {
        for x in 29..=31 {
            if [x, y] != [30, 20] && [x, y] != [31, 21] {
                t.wall([x, y]);
            }
        }
    }
    let most = t.m.objects[i].max_health;
    t.order(&with_ctrl("context", vec![i], [30, 20], potion))
        .unwrap();
    t.run(800);
    assert_eq!(t.m.objects[i].max_health, most + 20);
    assert_eq!(t.at(i), [31, 21]);
    // Shut in all round: the order ends, and the item stays where it is.
    let potion = t.potion([40, 40]);
    for y in 39..=41 {
        for x in 39..=41 {
            if [x, y] != [40, 40] {
                t.wall([x, y]);
            }
        }
    }
    for y in 38..=42 {
        for x in 38..=42 {
            t.wall([x, y].map(|v: usize| v));
        }
    }
    t.order(&with_ctrl("context", vec![i], [40, 40], potion))
        .unwrap();
    t.run(1600);
    assert!(t.sim.gameplay.actors[i].intent.is_none());
    assert!(alive(&t.m.objects[potion]) && t.sim.objects[potion].holder.is_none());
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_book_teaches_from_beside_it_and_one_gone_ends_the_walk() {
    let mut t = Game::new(1, Edition::Original);
    let mage = t.unit(class::PRIEST, 1, [20, 20]);
    let book = t.unit(class::ITEM_MAGIC, 0, [28, 20]);
    t.m.objects[book].data.resize(110, 0);
    t.m.objects[book].data[96] = 10;
    let mage = mage;
    let key = t.m.objects[book].spell_key().unwrap();
    assert!(!learned_spell(&t.sim, mage, key));
    t.order(&with_ctrl("context", vec![mage], [28, 20], book))
        .unwrap();
    t.run(600);
    assert!(learned_spell(&t.sim, mage, key), "{key}");
    assert_eq!(t.away(mage, [28, 20]), 1);
    assert!(!alive(&t.m.objects[book]));
    assert!(
        t.sim
            .gameplay
            .bulletins
            .iter()
            .any(|b| b.news == News::Learned)
    );
    // Two go to one potion: the first drinks it, the other stops.
    let (a, b) = (
        t.unit(class::FOOTMAN, 1, [40, 30]),
        t.unit(class::FOOTMAN, 1, [52, 30]),
    );
    let potion = t.potion([44, 30]);
    let most = t.m.objects[b].max_health;
    t.order(&with_ctrl("context", vec![a], [44, 30], potion))
        .unwrap();
    t.order(&with_ctrl("context", vec![b], [44, 30], potion))
        .unwrap();
    t.run(300);
    assert!(!alive(&t.m.objects[potion]));
    assert_eq!(t.m.objects[b].max_health, most);
    assert!(t.sim.gameplay.actors[b].intent.is_none());
    // Without Ctrl an item is still taken from its own cell, and a sword is
    // with it too.
    let potion = t.potion([44, 40]);
    t.order(&request("pick_item", vec![a], [44, 40], Some(potion)))
        .unwrap();
    t.run(600);
    assert_eq!((t.at(a), t.sim.objects[potion].holder), ([44, 40], Some(a)));
}

/// A peasant who milks a cow, some time after the work began.
fn dairy() -> (Game, usize, usize) {
    let mut t = Game::new(1, Edition::Original);
    let cow = t.unit(class::COW, 1, [30, 30]);
    t.sim.objects[cow].mana = t.sim.objects[cow].max_mana;
    let man = t.unit(class::PEON, 1, [26, 30]);
    t.order(&request("harvest", vec![man], [30, 30], Some(cow)))
        .unwrap();
    for _ in 0..600 {
        t.run(1);
        if milked(&t.sim, cow) {
            break;
        }
    }
    assert!(held_by_milker(&t.sim, &t.m, &t.lib, cow));
    (t, cow, man)
}
fn send(t: &mut Game, cow: usize) {
    t.order(&request("move", vec![cow], [50, 50], None))
        .unwrap();
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_cow_stands_while_it_is_milked_and_goes_on_afterwards() {
    let (mut t, cow, _) = dairy();
    let here = t.at(cow);
    // Told to go again and again, it waits for the peasant to finish.
    let mut milking = 0;
    for k in 0..4000 {
        if k % 20 == 0 {
            send(&mut t, cow);
        }
        t.run(1);
        if held_by_milker(&t.sim, &t.m, &t.lib, cow) {
            milking += 1;
            assert_eq!(t.at(cow), here, "after {k}");
            assert_eq!(movement::motion_offset(&t.sim, &t.m, cow), [0., 0.]);
        } else {
            break;
        }
    }
    assert!(milking > 100, "{milking}");
    t.run(600);
    assert_ne!(t.at(cow), here, "free, it does as it was told");
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_cow_is_free_however_its_milking_ends() {
    for how in ["dies", "vanishes", "moves", "stops", "boards"] {
        let (mut t, cow, man) = dairy();
        let here = t.at(cow);
        send(&mut t, cow);
        t.run(40);
        assert_eq!(t.at(cow), here, "{how}");
        match how {
            "dies" => kill(&mut t.sim, &mut t.m, &t.g, &t.lib, man),
            "vanishes" => vanish(&mut t.sim, &mut t.m, man),
            "moves" => t
                .order(&request("move", vec![man], [10, 30], None))
                .unwrap(),
            "stops" => t.order(&request("stop", vec![man], [0, 0], None)).unwrap(),
            _ => garrison(&mut t.sim, &mut t.m, 0, man),
        }
        t.run(200);
        assert!(!held_by_milker(&t.sim, &t.m, &t.lib, cow), "{how}");
        assert_ne!(t.at(cow), here, "{how}: the order it was given goes on");
        t.run(2400);
        // It got there, and wanders as any other.
        assert!(t.away(cow, [50, 50]) <= 6, "{how}");
        t.order(&request("move", vec![cow], [40, 40], None))
            .unwrap();
        t.run(1200);
        assert!(t.away(cow, [40, 40]) <= 6, "{how}");
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn older_games_keep_their_rules() {
    let (mut t, cow, _) = dairy();
    let here = t.at(cow);
    t.sim.gameplay.rules = 24;
    send(&mut t, cow);
    t.run(100);
    assert_ne!(t.at(cow), here);
    let i = t.unit(class::FOOTMAN, 1, [20, 40]);
    let potion = t.potion([26, 40]);
    t.order(&with_ctrl("context", vec![i], [26, 40], potion))
        .unwrap();
    t.run(400);
    assert_eq!(t.at(i), [26, 40]);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn slavery_leaves_the_arab_peasant_at_32_and_no_other() {
    for edition in [Edition::Original, Edition::Revised] {
        let mut t = Game::new(2, edition);
        let price = |t: &mut Game, castle: usize| {
            t.m.kingdoms[0].resources = [10_000; 4];
            t.order(&Request::command("r_peon", vec![castle])).unwrap();
            let left = t.m.kingdoms[0].resources;
            t.sim.gameplay.actors[castle].jobs.clear();
            left.map(|n| 10_000 - n)
        };
        assert_eq!(price(&mut t, 0), [0, 0, 50, 0]);
        // Being researched changes nothing.
        t.sim.gameplay.actors[0].jobs.push_back(Job {
            kind: JobKind::Research("te_slavery".into()),
            remaining: 1 << 20,
            total: 1 << 20,
            paid: [0; 4],
            due_ms: Some(1 << 40),
            waiting: false,
        });
        t.run(5);
        let known = price_researches(&t.sim, &t.m, &t.m.objects[0]);
        assert_eq!(
            t.c.stats(&t.m.objects[0], "peon", &known).cost,
            [0, 0, 50, 0]
        );
        t.sim.gameplay.actors[0].jobs.clear();
        t.research(0, "te_feudalism");
        assert_eq!(price(&mut t, 0), [0, 0, 40, 0]);
        t.research(0, "te_slavery");
        assert_eq!(price(&mut t, 0), [0, 0, 32, 0]);
        // A European castle in the same hands: its peasants keep theirs.
        t.m.objects[0].civilization = 1;
        let charged = |t: &mut Game| {
            t.m.kingdoms[0].resources = [10_000; 4];
            t.order(&Request::command("e_peon", vec![0])).unwrap();
            t.sim.gameplay.actors[0].jobs.clear();
            10_000 - t.m.kingdoms[0].resources[2]
        };
        assert_eq!(charged(&mut t), 40);
        t.sim.gameplay.rules = 24;
        assert_eq!(charged(&mut t), 32);
        t.sim.gameplay.rules = RULES;
        t.m.objects[0].civilization = 2;
        // Saved and loaded, the price is the same.
        let raw = serde_json::to_vec(&(&t.m, &t.sim)).unwrap();
        (t.m, t.sim) = serde_json::from_slice(&raw).unwrap();
        assert_eq!(price(&mut t, 0), [0, 0, 32, 0]);
        // The other kingdom learned nothing.
        assert!(researches(&t.m, 2).is_empty());
    }
}

#[test]
#[ignore = "Requires the installed original game archives and ReTzar-extra.dat"]
fn the_asians_of_1_13b_grow_from_21_to_300_by_tens() {
    let mut t = Game::new(3, Edition::Revised);
    let limit = |t: &Game| population(&t.m, &t.lib, 1).1;
    assert_eq!(limit(&t), 21, "the castle alone");
    let house = |t: &mut Game, k: usize| {
        let at = [(k % 30 * 2 + 2) as u16, (k / 30 * 3 + 12) as u16];
        let j = t.unit(class::HOUSE, 1, at);
        t.m.objects[j].flags &= !FLAG_CONSTRUCTION;
    };
    let mut steps = Vec::new();
    for k in 0..18 {
        house(&mut t, k);
        steps.push(limit(&t));
    }
    assert_eq!(
        steps,
        (3..=20)
            .map(|k| k * 10 + 1)
            .map(|n| n.min(200))
            .collect::<Vec<_>>()
    );
    t.research(0, "te_seafood");
    for k in 18..23 {
        house(&mut t, k);
    }
    assert_eq!(limit(&t), 250);
    t.research(0, "te_supplystorage");
    // Every step from the first house to the top.
    let mut steps = vec![limit(&t)];
    for k in 23..32 {
        house(&mut t, k);
        steps.push(limit(&t));
    }
    assert_eq!(steps, [251, 261, 271, 281, 291, 300, 300, 300, 300, 300]);
    // Not even researched twice does it go over.
    t.research(0, "te_supplystorage");
    t.research(0, "te_seafood");
    assert_eq!(limit(&t), 300);
    assert_eq!(researches(&t.m, 1).len(), 2);
    let raw = serde_json::to_vec(&(&t.m, &t.sim)).unwrap();
    let (m, _): (MissionWorld, Simulation) = serde_json::from_slice(&raw).unwrap();
    assert_eq!(population(&m, &t.lib, 1).1, 300);
    // Recruiting fills it to the last place.
    let castle = 0;
    while population(&t.m, &t.lib, 1).0 < 299 {
        let j = t.unit(class::PEON, 1, [60, 60]);
        t.sim.objects[j].holder = Some(castle);
    }
    t.m.kingdoms[0].resources = [100_000; 4];
    for _ in 0..3 {
        t.order(&Request::command("a_peon", vec![castle])).unwrap();
    }
    t.run(20 * 60);
    assert_eq!(population(&t.m, &t.lib, 1), (300, 300));
    // The others stay as they were.
    for civ in [1, 2] {
        let mut t = Game::new(civ, Edition::Revised);
        for k in 0..32 {
            house(&mut t, k);
        }
        assert_eq!(limit(&t), 200, "{civ}");
    }
}

#[test]
#[ignore = "Requires the installed original game archives and ReTzar-extra.dat"]
fn the_storage_of_supplies_is_one_research_in_two_buildings() {
    let mut t = Game::new(3, Edition::Revised);
    let farm = t.unit(class::FARM, 1, [20, 20]);
    let guild = t.unit(
        CLASSES.iter().position(|c| *c == "tcguild").unwrap(),
        1,
        [30, 20],
    );
    let cost = t.c.stats(&t.m.objects[farm], "te_supplystorage", &[]).cost;
    let ask = Request::command("te_supplystorage", vec![farm]);
    let other = Request::command("te_supplystorage", vec![guild]);
    t.order(&ask).unwrap();
    assert_eq!(
        t.m.kingdoms[0].resources,
        [0, 1, 2, 3].map(|r| 10_000 - cost[r])
    );
    // Under way in one, it cannot be begun in the other.
    assert_eq!(t.order(&other), Err("Ricerca già in corso".into()));
    for _ in 0..40_000 {
        t.run(1);
        if researches(&t.m, 1).iter().any(|r| r == "te_supplystorage") {
            break;
        }
    }
    let known = researches(&t.m, 1);
    assert_eq!(known.iter().filter(|r| *r == "te_supplystorage").count(), 1);
    // Known, it is so for both.
    assert!(t.order(&ask).is_err() && t.order(&other).is_err());
    assert_eq!(
        t.m.kingdoms[0].resources,
        [0, 1, 2, 3].map(|r| 10_000 - cost[r])
    );
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn what_happens_is_told_once_to_whom_it_happens() {
    let mut t = Game::new(1, Edition::Original);
    let news = |t: &mut Game| -> Vec<(u8, News, usize)> {
        std::mem::take(&mut t.sim.gameplay.bulletins)
            .into_iter()
            .map(|b| (b.owner, b.news, b.object.class))
            .collect()
    };
    t.order(&Request::command("e_peon", vec![0])).unwrap();
    for _ in 0..2000 {
        t.run(1);
        if !t.sim.gameplay.bulletins.is_empty() {
            break;
        }
    }
    assert_eq!(news(&mut t), [(1, News::Produced, class::PEON)]);
    t.research(0, "te_feudalism");
    let name = "te_feudalism".to_owned();
    assert_eq!(news(&mut t), [(1, News::Discovered(name), class::CASTLE)]);
    let house = t.unit(class::HOUSE, 1, [30, 30]);
    t.m.objects[house].flags |= FLAG_CONSTRUCTION;
    complete_site(&mut t.sim, &mut t.m, &t.lib, house);
    assert_eq!(news(&mut t), [(1, News::Built, class::HOUSE)]);
    // A tower raised tells what it has become.
    let tower = t.unit(class::TOWER_WOOD, 1, [40, 30]);
    t.sim.gameplay.actors[tower].jobs.push_back(Job {
        kind: JobKind::Upgrade("to_wtower2".into(), None),
        remaining: 1,
        total: 1,
        paid: [0; 4],
        due_ms: Some(0),
        waiting: false,
    });
    t.run(1);
    assert_eq!(news(&mut t), [(1, News::Upgraded, class::TOWER_WOOD + 1)]);
    // An attack is told once in 15 s, and the enemy's nowhere.
    let foe = t.unit(class::FOOTMAN, 2, [50, 50]);
    for _ in 0..3 {
        let (sim, m) = (&mut t.sim, &t.m);
        event(sim, m, &t.lib, 1, house, house);
        event(sim, m, &t.lib, 1, foe, foe);
        t.run(5);
    }
    assert_eq!(news(&mut t), [(1, News::Attacked, class::HOUSE)]);
    // Looked at again, it tells what became of it.
    let e = t
        .sim
        .gameplay
        .events
        .iter()
        .find(|e| e.kind == 1)
        .unwrap()
        .clone();
    assert_eq!(e.bulletin(&t.m).unwrap().news, News::Attacked);
    kill(&mut t.sim, &mut t.m, &t.g, &t.lib, house);
    assert_eq!(e.bulletin(&t.m).unwrap().news, News::Lost);
}
