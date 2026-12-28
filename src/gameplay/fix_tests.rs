//! What this version changes of the orders, the buildings and the work of
//! the units, against the original data.

use super::tests::setup;
use super::*;

pub(super) struct Table {
    pub(super) c: Catalog,
    pub(super) lib: ObjectLibrary,
    pub(super) m: MissionWorld,
    pub(super) g: MapGrid,
    pub(super) sim: Simulation,
}
impl Table {
    /// The castle and three peasants of `setup`, everything in sight.
    pub(super) fn new(civ: u8) -> Self {
        let (c, lib, mut m, g, mut sim) = setup(civ);
        m.game_rules.no_fog = true;
        m.kingdoms[1].ai_mode = 0;
        m.kingdoms[1].computer = false;
        sim.fog.explore_all();
        sync(&mut sim, &mut m, &lib);
        Self { c, lib, m, g, sim }
    }
    pub(super) fn put(&mut self, class: usize, owner: u8, civ: u8, cell: [u16; 2]) -> usize {
        new_unit(
            &mut self.sim,
            &mut self.m,
            &self.lib,
            class,
            owner,
            civ,
            cell,
        )
        .unwrap()
    }
    pub(super) fn order(&mut self, req: &Request) -> std::result::Result<String, String> {
        issue(&mut self.sim, &mut self.m, &self.g, &self.lib, &self.c, req)
    }
    pub(super) fn click(&mut self, selected: &[usize], target: Option<usize>, cell: [u16; 2]) {
        self.order(&Request {
            order: "context".into(),
            selected: selected.to_vec(),
            cell: Some(cell),
            target,
            ..Default::default()
        })
        .unwrap();
    }
    pub(super) fn click_on(&mut self, selected: &[usize], j: usize) {
        let cell = [self.m.objects[j].x, self.m.objects[j].y];
        self.click(selected, Some(j), cell);
    }
    pub(super) fn ticks(&mut self, n: u64) {
        super::tests::ticks(
            &mut self.sim,
            &mut self.m,
            &mut self.g,
            &self.lib,
            &self.c,
            n,
        );
    }
    pub(super) fn at(&self, i: usize) -> [i32; 2] {
        [self.m.objects[i].x as i32, self.m.objects[i].y as i32]
    }
    pub(super) fn apart(&self, i: usize, j: usize) -> i32 {
        let (a, b) = (self.at(i), self.at(j));
        (a[0] - b[0]).abs().max((a[1] - b[1]).abs())
    }
    pub(super) fn intent(&self, i: usize) -> Option<&Intent> {
        self.sim.gameplay.actors[i].intent.as_ref()
    }
    pub(super) fn research(&mut self, owner: usize, names: &[&str]) {
        for name in names {
            self.m.rules[owner - 1]
                .initial_researches
                .push((*name).into());
        }
    }
    pub(super) fn ally(&mut self, bits: u32) {
        self.m.diplomacy[1] = 0x40 | bits;
        self.m.diplomacy[8] = 0x40 | bits;
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_field_is_laid_without_the_sound_of_a_finished_building() {
    let mut t = Table::new(1);
    let done = |t: &Table| {
        (t.sim.sounds.iter())
            .filter(|e| e.property == "@notify/bldgdone.wav")
            .count()
    };
    for x in [24, 28] {
        t.order(&Request {
            order: "field".into(),
            selected: vec![1],
            cell: Some([x, 20]),
            ..Default::default()
        })
        .unwrap();
    }
    assert_eq!(t.m.objects.last().unwrap().class, class::FIELD);
    assert_eq!(done(&t), 0);
    // The other buildings keep theirs.
    let house = t.put(class::HOUSE, 1, 1, [40, 40]);
    found_site(&mut t.sim, &mut t.m, &t.lib, &t.c, house);
    complete_site(&mut t.sim, &mut t.m, &t.lib, house);
    assert_eq!(done(&t), 1);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_group_goes_after_the_unit_clicked_until_it_is_gone() {
    let mut t = Table::new(1);
    let band: Vec<usize> = (0..3)
        .map(|k| t.put(class::FOOTMAN, 1, 1, [20 + k, 30]))
        .collect();
    let prey = t.put(class::FOOTMAN, 1, 1, [40, 30]);
    t.click_on(&band, prey);
    t.click(&[prey], None, [40, 50]);
    // They pass where it was when it was clicked and go on behind it.
    t.ticks(1200);
    assert_eq!(t.at(prey), [40, 50]);
    for &i in &band {
        assert!(t.apart(i, prey) <= 3, "{:?}", t.at(i));
        assert_eq!(t.intent(i), Some(&Intent::Follow(prey)));
        assert_ne!(t.sim.objects[i].order, OrderState::Attacking);
    }
    t.click(&[prey], None, [20, 50]);
    t.ticks(1200);
    assert!(band.iter().all(|&i| t.apart(i, prey) <= 3));
    // Its death ends the walk; another order does too.
    t.click(&[band[0]], None, [10, 50]);
    assert_eq!(t.intent(band[0]), Some(&Intent::Move([10, 50])));
    let (sim, m) = (&mut t.sim, &mut t.m);
    kill(sim, m, &t.g, &t.lib, prey);
    t.ticks(5);
    assert!(band[1..].iter().all(|&i| t.intent(i).is_none()));
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn who_follows_a_unit_fights_beside_it_and_follows_on() {
    let mut t = Table::new(1);
    let guard = t.put(class::FOOTMAN, 1, 1, [30, 30]);
    let friend = t.put(class::PRIEST, 1, 1, [32, 30]);
    t.click_on(&[guard], friend);
    t.ticks(60);
    let foe = t.put(class::FOOTMAN, 2, 1, [33, 32]);
    t.m.objects[foe].health = 5;
    let (sim, m) = (&mut t.sim, &mut t.m);
    assert!(retaliate(sim, m, &t.lib, &t.c, guard, foe));
    assert_eq!(t.intent(guard), Some(&Intent::Attack(foe)));
    for _ in 0..600 {
        t.ticks(1);
        if !standing(&t.m, foe) {
            break;
        }
    }
    t.ticks(100);
    assert!(!standing(&t.m, foe));
    assert_eq!(t.intent(guard), Some(&Intent::Follow(friend)));
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_spell_read_in_a_book_needs_no_research() {
    let mut t = Table::new(1);
    let i = t.put(class::FOOTMAN, 1, 1, [30, 30]);
    let foe = t.put(class::FOOTMAN, 2, 1, [36, 30]);
    let cast = Request {
        order: "spell_flamebolt".into(),
        selected: vec![i],
        cell: Some([36, 30]),
        target: Some(foe),
        ..Default::default()
    };
    t.sim.objects[i].mana = 100;
    t.sim.objects[i].max_mana = 100;
    assert!(t.order(&cast).is_err());
    let id = (0..=255u8)
        .find(|&s| world::spell_key(s) == Some("spell_flamebolt"))
        .unwrap();
    t.sim.gameplay.actors[i].spells.push(id);
    t.order(&cast).unwrap();
    let before = t.m.objects[foe].health;
    t.ticks(100);
    assert!(t.m.objects[foe].health < before);
    // Without mana it is still refused.
    t.sim.objects[i].mana = 0;
    assert!(t.order(&cast).is_err());
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn buildings_give_sight_once_finished() {
    let mut t = Table::new(1);
    t.m.game_rules.no_fog = false;
    t.sim.fog.explored.fill(false);
    t.sim.fog.explored_vertices.fill(false);
    let house = t.put(class::HOUSE, 1, 1, [45, 45]);
    found_site(&mut t.sim, &mut t.m, &t.lib, &t.c, house);
    // Until then only the cells it takes, for who made it.
    t.sim.refresh_visibility(&t.m, None);
    assert_eq!(t.sim.fog.at(45, 45), (true, true));
    assert_eq!(t.sim.fog.at(43, 43), (false, false));
    t.m.objects[house].owner = 2;
    t.sim.fog.explored.fill(false);
    t.sim.fog.explored_vertices.fill(false);
    t.sim.refresh_visibility(&t.m, None);
    assert_eq!(t.sim.fog.at(45, 45), (false, false));
    t.m.objects[house].owner = 1;
    complete_site(&mut t.sim, &mut t.m, &t.lib, house);
    t.sim.refresh_visibility(&t.m, None);
    assert_eq!(t.sim.fog.at(45, 45), (true, true));
    assert_eq!(t.sim.fog.at(43, 43), (true, true));
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn an_unfinished_tower_does_not_shoot_even_when_ordered() {
    for class in 39..=43 {
        let mut t = Table::new(1);
        let tower = t.put(class, 1, 1, [30, 30]);
        found_site(&mut t.sim, &mut t.m, &t.lib, &t.c, tower);
        let foe = t.put(class::PEON, 2, 1, [38, 30]);
        t.m.objects[foe].max_health = 5000;
        t.m.objects[foe].health = 5000;
        t.sim.gameplay.actors[foe].stance = 2;
        for order in ["context", "attack", "attack_ground"] {
            let asked = t.order(&Request {
                order: order.into(),
                selected: vec![tower],
                cell: Some([38, 30]),
                target: Some(foe),
                ..Default::default()
            });
            assert!(asked.is_err(), "{class} {order}");
        }
        // Not even one given before, as by an older saved game.
        t.sim.gameplay.actors[tower].intent = Some(Intent::Attack(foe));
        t.ticks(200);
        assert_eq!(t.m.objects[foe].health, 5000, "{class}");
        complete_site(&mut t.sim, &mut t.m, &t.lib, tower);
        // Another one that stands still: the first had gone for the site, and
        // a cannon misses who walks and spares who is under it.
        let foe = t.put(class::PEON, 2, 1, [38, 30]);
        t.m.objects[foe].max_health = 5000;
        t.m.objects[foe].health = 5000;
        t.sim.gameplay.actors[foe].stance = 2;
        t.click_on(&[tower], foe);
        t.ticks(200);
        assert!(t.m.objects[foe].health < 5000, "{class}");
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn cancelling_by_unit_empties_the_queue_whatever_moved_in_between() {
    let mut t = Table::new(1);
    let full = t.m.kingdoms[0].resources;
    let queue = |t: &Table| t.sim.gameplay.actors[0].jobs.len();
    let mut cancel = Request::command("cancel_unit", vec![0]);
    cancel.item = class::PEON as u8;
    for _ in 0..3 {
        t.order(&Request::command("e_peon", vec![0])).unwrap();
    }
    // Three clicks in one step: with places in the queue the second and the
    // third named one that was gone, and a peasant came out.
    for left in [2, 1, 0] {
        t.order(&cancel).unwrap();
        assert_eq!(queue(&t), left);
    }
    assert_eq!(t.m.kingdoms[0].resources, full);
    assert!(t.order(&cancel).is_err());
    let count = t.m.objects.len();
    t.ticks(2000);
    assert_eq!(t.m.objects.len(), count);
    // The last goes first, and the one under way too.
    for _ in 0..3 {
        t.order(&Request::command("e_peon", vec![0])).unwrap();
    }
    t.ticks(40);
    for _ in 0..3 {
        t.order(&cancel).unwrap();
    }
    assert_eq!(queue(&t), 0);
    assert_eq!(t.m.kingdoms[0].resources, full);
    t.ticks(2000);
    assert_eq!(t.m.objects.len(), count);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn enemy_buildings_are_captured_before_they_are_finished() {
    let mut t = Table::new(1);
    let house = t.put(class::HOUSE, 2, 1, [30, 30]);
    found_site(&mut t.sim, &mut t.m, &t.lib, &t.c, house);
    position(&mut t.m.objects[1], [28, 30]);
    let what = |t: &Table| right_click(&t.sim, &t.m, &t.g, &t.lib, &t.c, 1, Some(house), None);
    assert_eq!(what(&t), "capture");
    t.click_on(&[1], house);
    t.ticks(3000);
    assert_eq!(t.m.objects[house].owner, 1);
    // It is the captor's site now, to be finished like any other.
    if t.m.objects[house].flags & FLAG_CONSTRUCTION != 0 {
        assert_eq!(what(&t), "repair");
        t.click_on(&[1], house);
        t.ticks(3000);
    }
    assert_eq!(t.m.objects[house].flags & FLAG_CONSTRUCTION, 0);
    // By the captor's castle a site is worth less than it holds: it is
    // taken all the same.
    t.put(class::CASTLE, 1, 1, [50, 28]);
    let near = t.put(class::HOUSE, 2, 1, [47, 29]);
    found_site(&mut t.sim, &mut t.m, &t.lib, &t.c, near);
    assert!(resistance_target(&t.sim, &t.m, &t.lib, near) < t.sim.objects[near].resistance as i32);
    position(&mut t.m.objects[1], [45, 30]);
    t.click_on(&[1], near);
    t.ticks(3000);
    assert_eq!(t.m.objects[near].owner, 1);
    // The kingdom's own site is built, not captured.
    let own = t.put(class::HOUSE, 1, 1, [40, 40]);
    found_site(&mut t.sim, &mut t.m, &t.lib, &t.c, own);
    let own = right_click(&t.sim, &t.m, &t.g, &t.lib, &t.c, 1, Some(own), None);
    assert_eq!(own, "repair");
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn the_flame_ball_flies_to_any_cell_and_trains_nobody_on_a_dummy() {
    let mut t = Table::new(1);
    t.research(1, &["te_flamebolt"]);
    let mage = t.put(class::MAGE, 1, 3, [30, 30]);
    let foe = t.put(class::FOOTMAN, 2, 1, [38, 30]);
    t.sim.gameplay.actors[foe].stance = 2;
    let ready = |t: &mut Table| {
        t.sim.objects[mage].mana = 100;
        t.sim.objects[mage].max_mana = 100;
    };
    let flame = |target, cell| Request {
        order: "spell_flamebolt".into(),
        selected: vec![mage],
        cell: Some(cell),
        target,
        ..Default::default()
    };
    ready(&mut t);
    let before = t.m.objects[foe].health;
    t.order(&flame(None, [40, 30])).unwrap();
    t.ticks(100);
    assert!(t.m.objects[foe].health < before);
    assert!(t.sim.objects[mage].mana < 100);
    // Beyond its range the mage first walks nearer.
    ready(&mut t);
    let from = t.at(mage);
    t.order(&flame(None, [60, 60])).unwrap();
    let mut least = 100;
    for _ in 0..1200 {
        t.ticks(1);
        least = least.min(t.sim.objects[mage].mana);
    }
    assert_ne!(t.at(mage), from);
    assert!(least < 100);
    // The dummy: not a target, nor burnt on the way.
    let mut t = Table::new(1);
    t.research(1, &["te_flamebolt", "te_learning"]);
    let mage = t.put(class::MAGE, 1, 3, [30, 30]);
    let dummy = t.put(class::DUMMY, 1, 1, [34, 30]);
    ready(&mut t);
    assert!(t.order(&flame(Some(dummy), [34, 30])).is_err());
    let (health, xp) = (t.m.objects[dummy].health, t.sim.objects[mage].xp);
    t.order(&flame(None, [38, 30])).unwrap();
    t.ticks(100);
    assert!(t.sim.objects[mage].mana < 100);
    assert_eq!(
        (t.m.objects[dummy].health, t.sim.objects[mage].xp),
        (health, xp)
    );
    // The right click trains it as ever.
    t.click_on(&[mage], dummy);
    t.ticks(200);
    assert_eq!(t.intent(mage), Some(&Intent::Attack(dummy)));
    assert!(t.m.objects[dummy].health < health);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_cowherd_without_cows_strolls_near_its_work_and_goes_back_to_it() {
    let mut t = Table::new(1);
    let cow = t.put(class::COW, 1, 1, [30, 30]);
    position(&mut t.m.objects[1], [28, 30]);
    t.click_on(&[1], cow);
    t.ticks(40);
    t.m.objects[cow].flags |= FLAG_INACTIVE;
    t.ticks(400);
    let home = t.sim.gameplay.actors[1].loiter.unwrap().home.map(i32::from);
    let (mut walked, mut stood) = (0, 0);
    let mut seen = BTreeSet::new();
    for _ in 0..4000 {
        t.ticks(1);
        let [x, y] = t.at(1);
        assert!((x - home[0]).abs() <= LOITER_REACH + 1 && (y - home[1]).abs() <= LOITER_REACH + 1);
        seen.insert([x, y]);
        match t.sim.objects[1].order {
            OrderState::Moving => walked += 1,
            _ => stood += 1,
        }
    }
    assert!(
        seen.len() > 3 && walked > 0 && stood > 2 * walked,
        "{walked} {stood}"
    );
    assert!(matches!(t.intent(1), Some(Intent::Harvest(_))));
    // A new cow takes it back to work.
    let cow = t.put(class::COW, 1, 1, [34, 30]);
    t.sim.objects[cow].mana = t.sim.objects[cow].max_mana;
    t.ticks(400);
    assert_eq!(t.intent(1), Some(&Intent::Harvest(cow)));
    assert!(t.sim.gameplay.actors[1].loiter.is_none());
    // An order of the player's is an order.
    t.click(&[1], None, [10, 40]);
    t.ticks(1200);
    assert_eq!((t.at(1), t.intent(1)), ([10, 40], None));
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn fish_never_run_out_and_peasants_milk_only_their_own_cows() {
    let mut t = Table::new(1);
    for y in 30..50 {
        for x in 30..50 {
            t.g.cells[y * 64 + x] = 0;
        }
    }
    let patch = t.put(class::FISHPATCH, 0, 0, [36, 36]);
    // A patch the map leaves with four fish, and one with none.
    for amount in [4u32, 0] {
        t.m.objects[patch].data.resize(77, 0);
        t.m.objects[patch].data[0x38..0x3c].copy_from_slice(&amount.to_le_bytes());
        let boat = t.put(class::FISHING_BOAT, 1, 1, [38 + amount as u16, 38]);
        t.click_on(&[boat], patch);
        t.ticks(800);
        assert!(alive(&t.m.objects[patch]));
        assert_eq!(t.sim.gameplay.actors[boat].cargo[2], 50);
    }
    t.ally(0x47);
    let theirs = t.put(class::COW, 2, 1, [20, 20]);
    let click = |t: &Table| right_click(&t.sim, &t.m, &t.g, &t.lib, &t.c, 1, Some(theirs), None);
    assert_ne!(click(&t), "harvest");
    let asked = t.order(&Request {
        order: "harvest".into(),
        selected: vec![1],
        cell: Some([20, 20]),
        target: Some(theirs),
        ..Default::default()
    });
    assert!(asked.is_err());
    t.m.objects[theirs].owner = 1;
    assert_eq!(click(&t), "harvest");
    // A cow that changes hands is left.
    t.click_on(&[1], theirs);
    t.ticks(200);
    t.m.objects[theirs].owner = 2;
    let milk = t.sim.objects[theirs].mana;
    t.ticks(400);
    assert!(t.sim.objects[theirs].mana >= milk);
    assert_ne!(t.sim.objects[1].order, OrderState::Working);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn an_enemy_shares_nothing_whatever_one_side_asks() {
    let mut t = Table::new(1);
    t.m.kingdoms[1].ai_mode = 3;
    t.m.kingdoms[1].computer = true;
    // The player offers an alliance with everything; the computer's row
    // stays an enemy's.
    let mut asked = t.m.diplomacy.clone();
    asked[1] = 0x47;
    t.m.simulation = Some(t.sim.clone());
    let next = accept_diplomacy(&t.m, &asked);
    assert_eq!(next[8] & 7, 0);
    assert_eq!(next[8] & 0x40, 0);
    // Nor do bits left from other times count while it is an enemy.
    t.m.diplomacy[1] = 0x47;
    t.m.diplomacy[8] = 0x16;
    let foe = t.put(class::FOOTMAN, 2, 1, [30, 30]);
    assert!(!t.m.controls(2) && !t.m.commands(&t.m.objects[foe]));
    let own = t.m.kingdoms[0].resources;
    assert_eq!(stock(&t.m, 1), own);
    // Two allies share as they choose.
    t.ally(6);
    assert!(t.m.controls(2));
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn gates_are_built_in_their_four_ways() {
    for class in [class::GATE_WOOD, class::GATE_STONE] {
        for way in 0..4u8 {
            let mut t = Table::new(1);
            t.research(1, &["te_stonewall", "te_stonewalls", "te_architecture"]);
            t.m.cheats = Default::default();
            let order = if class == class::GATE_WOOD {
                "gate_wood"
            } else {
                "gate_stone"
            };
            let by = t.m.objects[1].clone();
            let probe = building_at(&t.lib, &t.c, &by, order, [30, 30], way).unwrap();
            let [w, h] = footprint(&t.lib, &probe);
            assert_eq!(w > h, way < 2, "{order} {way}");
            t.m.simulation = Some(t.sim.clone());
            assert!(can_place(&t.g, &t.m, &t.lib, &probe));
            // A unit in the passage on its own side stops it.
            let r = gate_passage(&probe);
            let j = lay_site(
                &mut t.sim,
                &mut t.m,
                &t.lib,
                &t.c,
                &by,
                class,
                [probe.x, probe.y],
                way,
            )
            .unwrap();
            assert_eq!(t.m.objects[j].byte(56), way);
            assert_eq!(gate_passage(&t.m.objects[j]), r);
            complete_site(&mut t.sim, &mut t.m, &t.lib, j);
            t.ticks(100);
            assert_eq!(t.m.objects[j].byte(56), way);
        }
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn the_ninja_stabs_with_its_own_picture_and_the_blow_lands_in_it() {
    for order in ["murder", "context"] {
        let mut t = Table::new(3);
        let ninja = t.put(class::NINJA, 1, 3, [30, 30]);
        let foe = t.put(class::FOOTMAN, 2, 1, [31, 30]);
        t.sim.gameplay.actors[foe].stance = 2;
        t.sim.objects[ninja].mana = 100;
        t.order(&Request {
            order: order.into(),
            selected: vec![ninja],
            cell: Some([31, 30]),
            target: Some(foe),
            ..Default::default()
        })
        .unwrap();
        let (mut shown, mut landed) = (0, None);
        for _ in 0..60 {
            t.ticks(1);
            let a = &t.sim.gameplay.actors[ninja];
            if a.action_image == "image_murder" {
                shown += 1;
                assert_eq!(t.sim.objects[ninja].order, OrderState::Attacking);
            }
            if !standing(&t.m, foe) && landed.is_none() {
                landed = Some(shown);
            }
        }
        // 14 rows of 100 ms, the blow at the sixth.
        assert_eq!(shown, 28, "{order}");
        assert_eq!(landed, Some(13), "{order}");
        assert!(t.sim.objects[ninja].mana < 60);
        assert!(t.intent(ninja).is_none());
    }
}
