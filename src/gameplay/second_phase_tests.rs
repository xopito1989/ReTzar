//! The spell book, the spells of several mages, the tavern's loans on the
//! panel, the units inside a castle and what the best player counts.
use super::fix_tests::Table;
use super::*;
use crate::hud::{self, Command, HudSkin, HudState};

struct Panel {
    skin: HudSkin,
    locale: crate::assets::Ini,
}
impl Panel {
    fn new() -> Self {
        let assets = crate::assets::GameAssets::open(crate::vfs::test_root()).unwrap();
        Self {
            skin: HudSkin::load(&assets).unwrap(),
            locale: crate::assets::Ini::locale(&assets).unwrap(),
        }
    }
    /// The commands of the panel, with the simulation in its mission as the
    /// game has it on the screen.
    fn commands(&self, t: &mut Table, state: &HudState) -> Vec<Command> {
        t.m.simulation = Some(t.sim.clone());
        let out = hud::commands(&self.skin, &self.locale, state, &t.m, &t.lib);
        t.m.simulation = None;
        out
    }
}
fn chosen(selected: &[usize]) -> HudState {
    HudState {
        selected: selected.to_vec(),
        ..Default::default()
    }
}
fn learn(t: &mut Table, i: usize, key: &str, mana: u16) {
    let id = (0..=255u8)
        .find(|&s| world::spell_key(s) == Some(key))
        .unwrap();
    t.sim.gameplay.actors[i].spells.push(id);
    t.sim.objects[i].mana = mana;
    t.sim.objects[i].max_mana = 100;
}
fn find<'a>(list: &'a [Command], order: &str) -> Option<&'a Command> {
    list.iter().find(|c| c.order == order)
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn units_that_learnt_spells_open_their_book_with_l() {
    let panel = Panel::new();
    let mut t = Table::new(1);
    t.m.viewer = Some(1);
    let a = t.put(class::FOOTMAN, 1, 1, [30, 30]);
    let b = t.put(4, 1, 1, [32, 30]);
    // Nothing learnt, no book.
    let list = panel.commands(&mut t, &chosen(&[a, b]));
    assert!(find(&list, hud::SPELL_BOOK).is_none());
    learn(&mut t, a, "spell_lightning", 100);
    learn(&mut t, a, "spell_heal", 100);
    learn(&mut t, b, "spell_firerain", 40);
    for units in [vec![a], vec![a, b]] {
        let list = panel.commands(&mut t, &chosen(&units));
        let book = find(&list, hud::SPELL_BOOK).unwrap();
        assert_eq!(book.hotkey, "L");
        assert!(book.unavailable.is_none());
        // No other command of these units has its key.
        assert_eq!(list.iter().filter(|c| c.hotkey == "L").count(), 1);
    }
    // Inside, what each one learnt, with a key of its own; the rain of fire
    // asks for more mana than the archer has.
    let mut inside = chosen(&[a, b]);
    inside.command_menu = Some(hud::SPELL_BOOK.into());
    let list = panel.commands(&mut t, &inside);
    let shown: BTreeMap<_, _> = (list.iter())
        .map(|c| {
            (
                c.order.as_str(),
                (c.hotkey.as_str(), c.unavailable.is_some()),
            )
        })
        .collect();
    let wanted = [
        ("spell_firerain", ("R", true)),
        ("spell_heal", ("H", false)),
        ("spell_lightning", ("L", false)),
    ];
    assert_eq!(shown, wanted.into_iter().collect());
    t.sim.objects[b].mana = 100;
    let list = panel.commands(&mut t, &inside);
    assert!(list.iter().all(|c| c.unavailable.is_none()));
    // The player's own keys count here too.
    let own = [
        (hud::SPELL_BOOK.to_owned(), "B".to_owned()),
        ("spell_heal".to_owned(), "J".to_owned()),
    ];
    inside.command_keys = std::sync::Arc::new(own.into_iter().collect());
    let list = panel.commands(&mut t, &inside);
    assert_eq!(find(&list, "spell_heal").unwrap().hotkey, "J");
    inside.command_menu = None;
    let list = panel.commands(&mut t, &inside);
    assert_eq!(find(&list, hud::SPELL_BOOK).unwrap().hotkey, "B");
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn mages_and_priests_keep_their_own_menus() {
    let panel = Panel::new();
    let mut t = Table::new(1);
    t.m.viewer = Some(1);
    let soldier = t.put(class::FOOTMAN, 1, 1, [28, 30]);
    learn(&mut t, soldier, "spell_heal", 100);
    for class in [class::MAGE, class::PRIEST] {
        let i = t.put(class, 1, 1, [30, 30]);
        let before: Vec<_> = (panel.commands(&mut t, &chosen(&[i])).into_iter())
            .map(|c| (c.order, c.hotkey))
            .collect();
        learn(&mut t, i, "spell_berserk", 100);
        let after = panel.commands(&mut t, &chosen(&[i]));
        assert!(find(&after, hud::SPELL_BOOK).is_none());
        let kept: Vec<_> = (after.into_iter())
            .filter(|c| c.order != "spell_berserk")
            .map(|c| (c.order, c.hotkey))
            .collect();
        assert_eq!(kept, before);
        // Nor does a group with one of them open the soldier's.
        let list = panel.commands(&mut t, &chosen(&[soldier, i]));
        assert!(find(&list, hud::SPELL_BOOK).is_none());
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn every_mage_that_can_casts_and_the_others_do_not() {
    let mut t = Table::new(1);
    t.research(1, &["te_lightning"]);
    let mages: Vec<usize> = (0..4)
        .map(|k| {
            let i = t.put(class::MAGE, 1, 1, [30 + k, 30]);
            t.sim.objects[i].max_mana = 100;
            t.sim.objects[i].mana = 60;
            i
        })
        .collect();
    let foe = t.put(class::FOOTMAN, 2, 1, [32, 36]);
    t.m.objects[foe].max_health = 30_000;
    t.m.objects[foe].health = 30_000;
    t.sim.gameplay.actors[foe].stance = 2;
    // One without mana, and a soldier who knows nothing.
    t.sim.objects[mages[3]].mana = 10;
    let soldier = t.put(class::FOOTMAN, 1, 1, [34, 30]);
    let selected = [&mages[..], &[soldier]].concat();
    let cast = Request {
        order: "spell_lightning".into(),
        selected,
        cell: Some([32, 36]),
        target: Some(foe),
        ..Default::default()
    };
    t.order(&cast).unwrap();
    let casting = |t: &Table, i| matches!(t.intent(i), Some(Intent::Cast { .. }));
    assert!(mages[..3].iter().all(|&i| casting(&t, i)));
    assert!(!casting(&t, mages[3]) && !casting(&t, soldier));
    t.ticks(200);
    // Each paid for one spell and no more.
    for &i in &mages[..3] {
        let mana = t.sim.objects[i].mana;
        assert!((10..=32).contains(&mana), "{i}: {mana}");
        assert!(!casting(&t, i));
    }
    assert!(t.m.objects[foe].health < 30_000);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn several_mages_cast_the_spell_that_some_read_in_a_book() {
    let panel = Panel::new();
    let mut t = Table::new(1);
    t.m.viewer = Some(1);
    let [a, b, c] = [30, 31, 32].map(|x| t.put(class::MAGE, 1, 1, [x, 30]));
    let key = "spell_lightning";
    let list = panel.commands(&mut t, &chosen(&[a, b, c]));
    let shown = |list: &[Command]| find(list, key).map(|k| k.unavailable.is_none());
    assert_eq!(shown(&list), Some(false), "{:?}", list.iter().map(|c| &c.order).collect::<Vec<_>>());
    learn(&mut t, a, key, 100);
    learn(&mut t, b, key, 100);
    t.sim.objects[c].mana = 100;
    t.sim.objects[c].max_mana = 100;
    let list = panel.commands(&mut t, &chosen(&[c, a, b]));
    assert_eq!(shown(&list), Some(true));
    let _ = t.order(&Request {
        order: key.into(),
        selected: vec![c, a, b],
        cell: Some([32, 38]),
        ..Default::default()
    });
    // The one that has neither the book nor the research does not cast.
    let casting = [a, b, c].map(|i| matches!(t.intent(i), Some(Intent::Cast { .. })));
    assert_eq!(casting, [true, true, false]);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_scripts_spell_is_still_cast_by_one() {
    let mut t = Table::new(1);
    let mages = [0, 1].map(|k| {
        let i = t.put(class::MAGE, 1, 1, [30 + k, 30]);
        t.sim.objects[i].max_mana = 100;
        t.sim.objects[i].mana = 100;
        i
    });
    let cast = Request {
        order: "spell_lightning".into(),
        selected: mages.to_vec(),
        cell: Some([32, 36]),
        ..Default::default()
    };
    issue_as(&mut t.sim, &mut t.m, &t.g, &t.lib, &t.c, &cast, true).unwrap();
    let casting = mages.map(|i| matches!(t.intent(i), Some(Intent::Cast { .. })));
    assert_eq!(casting, [true, false]);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn the_tavern_offers_a_loan_and_then_its_repayment() {
    let panel = Panel::new();
    let mut t = Table::new(1);
    t.m.viewer = Some(1);
    let tavern = t.put(class::TAVERN, 1, 1, [30, 30]);
    let theirs = t.put(class::TAVERN, 2, 1, [44, 30]);
    let state = chosen(&[tavern]);
    // Usury comes first.
    let list = panel.commands(&mut t, &state);
    assert!(find(&list, "loan").unwrap().unavailable.is_some());
    t.research(1, &["te_usury"]);
    t.research(2, &["te_usury"]);
    let list = panel.commands(&mut t, &state);
    let loan = find(&list, "loan").unwrap();
    assert!(loan.unavailable.is_none() && loan.hotkey == "L");
    assert_eq!(loan.submenu.as_deref(), Some("loan"));
    let mut open = state.clone();
    open.command_history.push(None);
    open.command_menu = Some("loan".into());
    let offers = panel.commands(&mut t, &open);
    assert_eq!(offers.len(), 4);
    assert!(offers.iter().all(|c| c.label.contains("1000")), "{offers:?}");
    for (r, order) in ["loan_gold", "loan_stone", "loan_food", "loan_wood"]
        .into_iter()
        .enumerate()
    {
        let mut t = Table::new(1);
        t.m.viewer = Some(1);
        t.research(1, &["te_usury"]);
        let tavern = t.put(class::TAVERN, 1, 1, [30, 30]);
        let mut wanted = t.m.kingdoms[0].resources;
        t.order(&Request::command(order, vec![tavern])).unwrap();
        wanted[r] += 1000;
        assert_eq!(t.m.kingdoms[0].resources, wanted, "{order}");
        // No other one, whatever the resource, and the button changes.
        for again in ["loan_gold", "loan_wood"] {
            assert!(t.order(&Request::command(again, vec![tavern])).is_err());
        }
        assert_eq!(t.m.kingdoms[0].resources, wanted);
        let list = panel.commands(&mut t, &chosen(&[tavern]));
        assert!(find(&list, "loan").is_none());
        let back = find(&list, "loan_return").unwrap();
        assert!(back.unavailable.is_none() && back.submenu.is_none());
        assert_eq!(back.hotkey, "L");
        assert!(back.label.contains("1200"), "{}", back.label);
        // Without what it takes it is grey, and refused.
        t.m.kingdoms[0].resources[r] = 1199;
        let list = panel.commands(&mut t, &chosen(&[tavern]));
        assert!(find(&list, "loan_return").unwrap().unavailable.is_some());
        let pay = Request::command("loan_return", vec![tavern]);
        assert!(t.order(&pay).is_err());
        assert_eq!(t.m.kingdoms[0].resources[r], 1199);
        // The debt goes through a saved game.
        let kept = serde_json::to_string(&t.sim.gameplay).unwrap();
        t.sim.gameplay = serde_json::from_str(&kept).unwrap();
        assert_eq!(t.sim.gameplay.treasury[&1].loan, Some(r as u8));
        t.m.kingdoms[0].resources[r] = 1200;
        t.order(&pay).unwrap();
        assert_eq!(t.m.kingdoms[0].resources[r], 0);
        assert!(t.order(&pay).is_err());
        let list = panel.commands(&mut t, &chosen(&[tavern]));
        assert!(find(&list, "loan").is_some() && find(&list, "loan_return").is_none());
        t.order(&Request::command(order, vec![tavern])).unwrap();
    }
    // Each kingdom has its own debt.
    t.order(&Request::command("loan_gold", vec![tavern]))
        .unwrap();
    assert!((t.sim.gameplay.treasury.get(&2)).is_none_or(|x| x.loan.is_none()));
    t.m.viewer = Some(2);
    let list = panel.commands(&mut t, &chosen(&[theirs]));
    assert!(find(&list, "loan").is_some() && find(&list, "loan_return").is_none());
    // The list of the loans closes once one is taken.
    assert!(!open.clone().leave_spent_menu(false, false));
    assert!(open.leave_spent_menu(true, false));
    assert_eq!(open.command_menu, None);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_castle_tells_how_many_are_inside_at_every_moment() {
    let panel = Panel::new();
    for class in [class::CASTLE, class::OUTPOST] {
        let mut t = Table::new(1);
        t.m.viewer = Some(1);
        let house = t.put(class, 1, 1, [30, 30]);
        let inside = |t: &Table| hud::garrison(&t.m, &t.sim, house);
        assert_eq!(inside(&t), Some(0));
        let units: Vec<usize> = (0..5)
            .map(|k| t.put(class::FOOTMAN, 1, 1, [28 + k, 36]))
            .collect();
        // All at once, and ordered twice.
        t.click_on(&units, house);
        t.click_on(&units, house);
        t.ticks(400);
        assert_eq!(inside(&t), Some(5), "{class}");
        t.m.simulation = Some(t.sim.clone());
        let rows = hud::object_statistics(&panel.skin, &t.m, house);
        t.m.simulation = None;
        assert!(rows.contains(&("insideicon", "5".to_owned())), "{rows:?}");
        // One leaves the map while inside, then the others come out.
        vanish(&mut t.sim, &mut t.m, units[0]);
        for i in [units[0]] {
            t.sim.objects[house].contents.retain(|&k| k != i);
        }
        assert_eq!(inside(&t), Some(4));
        t.order(&Request::command("emerge", vec![house])).unwrap();
        t.ticks(200);
        assert_eq!(inside(&t), Some(0));
        // The number goes with the building.
        t.click_on(&units[1..], house);
        t.ticks(400);
        assert_eq!(inside(&t), Some(4));
        t.order(&Request::command("die", vec![house])).unwrap();
        t.ticks(200);
        assert_eq!(inside(&t), None);
    }
    // The icon is the game's own.
    let (sheet, from) = panel.skin.icon("insideicon").unwrap();
    assert_eq!((sheet.width, from.w, from.h), (20, 20, 20));
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn the_army_and_the_researches_are_counted_once() {
    let mut t = Table::new(1);
    let barrack = t.put(class::BARRACK, 1, 1, [30, 30]);
    t.put(class::HOUSE, 1, 1, [40, 40]);
    let made = |t: &Table| {
        let x = t.sim.gameplay.tally.get(&1).copied().unwrap_or_default();
        (x.units_trained, x.technologies)
    };
    for order in ["e_footman", "e_footman"] {
        t.order(&Request::command(order, vec![barrack])).unwrap();
    }
    t.order(&Request::command("e_peon", vec![0])).unwrap();
    t.ticks(3000);
    // The peasant is no soldier.
    assert_eq!(made(&t), (2, 0));
    let smith = t.put(58, 1, 1, [40, 30]);
    let known = t.m.rules[0].initial_researches.len();
    t.order(&Request::command("te_temperiron", vec![smith]))
        .unwrap();
    t.ticks(6000);
    assert_eq!(t.m.rules[0].initial_researches.len(), known + 1);
    assert_eq!(made(&t), (2, 1));
}
