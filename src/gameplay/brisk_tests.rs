//! How fast a scattered army gathers at a point and stands still (rules of
//! version 19), against the rules before; and the fish patches nothing harms.

use super::tests::ticks;
use super::travel_tests::{Field, TREE};
use super::*;

/// How an army gathered.
#[derive(Debug)]
struct Muster {
    /// Seconds until half of it, nine tenths and all stood still.
    half: f64,
    most: f64,
    all: f64,
    /// Seconds the last would have taken with nobody in its way.
    ideal: f64,
    /// Steps taken by those already within three cells of where they ended.
    fidgets: usize,
    /// Steps of all of them.
    steps: usize,
    /// The mean and the greatest distance from the middle, in cells.
    mean: f64,
    far: f64,
}
fn muster(f: &mut Field, units: &[usize], to: [u16; 2], seconds: u64) -> Muster {
    f.send(units, to);
    let mut stopped = vec![0u64; units.len()];
    let mut trace = vec![Vec::new(); units.len()];
    for n in 1..=seconds * 20 {
        ticks(&mut f.sim, &mut f.m, &mut f.g, &f.lib, &f.c, 1);
        let mut cells = BTreeSet::new();
        for (x, &k) in units.iter().enumerate() {
            assert!(cells.insert(f.at(k)), "two units on one cell");
            if trace[x].last() != Some(&f.at(k)) {
                trace[x].push(f.at(k));
            }
            if f.sim.gameplay.actors[k].intent.is_some() {
                stopped[x] = n;
            }
        }
        if stopped.iter().all(|&s| s < n) {
            break;
        }
    }
    let mut times = stopped.clone();
    times.sort_unstable();
    let at = |share: f64| times[((times.len() - 1) as f64 * share) as usize] as f64 / 20.;
    let ends: Vec<[u16; 2]> = units.iter().map(|&k| f.at(k)).collect();
    let n = units.len() as f64;
    let middle = [0, 1].map(|c| ends.iter().map(|p| p[c] as f64).sum::<f64>() / n);
    let gaps: Vec<f64> = (ends.iter())
        .map(|p| (p[0] as f64 - middle[0]).hypot(p[1] as f64 - middle[1]))
        .collect();
    let apart = |a: [u16; 2], b: [u16; 2]| a[0].abs_diff(b[0]).max(a[1].abs_diff(b[1]));
    let fidgets = (trace.iter().zip(&ends))
        .map(|(t, &e)| {
            let near = t.iter().position(|&p| apart(p, e) <= 3).unwrap_or(0);
            (t.len() - 1 - near).saturating_sub(3)
        })
        .sum();
    Muster {
        half: at(0.5),
        most: at(0.9),
        all: at(1.),
        ideal: 0.,
        fidgets,
        steps: trace.iter().map(|t| t.len() - 1).sum(),
        mean: gaps.iter().sum::<f64>() / n,
        far: gaps.iter().fold(0., |a, &b| a.max(b)),
    }
}
/// `n` units over the whole map, a cell between them.
fn scattered(f: &mut Field, n: usize) -> Vec<usize> {
    let mut rng = crate::simulation::NativeRng(n as u32 + 7);
    let mut taken = BTreeSet::new();
    while taken.len() < n {
        let p = [rng.range(3, 60) as u16, rng.range(3, 60) as u16];
        let free = f.g.cells[p[1] as usize * f.g.side + p[0] as usize] == 0x90
            && !f.m.objects.iter().any(|o| alive(o) && [o.x, o.y] == p);
        if free && (0..3).all(|x| (0..3).all(|y| !taken.contains(&[p[0] + x - 1, p[1] + y - 1]))) {
            taken.insert(p);
        }
    }
    taken.into_iter().map(|p| f.unit(class::FOOTMAN, 1, p)).collect()
}
fn scene(name: &str, rules: u32) -> Muster {
    let mut f = Field::new();
    f.sim.gameplay.rules = rules;
    let to = [32, 32];
    let units = match name {
        "camp 40" => f.camp(40, [4, 26], 6),
        "camp 120" => f.camp(120, [4, 26], 10),
        "wood 100" => {
            for k in 0..64 * 64usize {
                if (k % 64 * 7 + k / 64 * 13) % 17 == 0 && f.g.cells[k] == 0x90 {
                    f.g.cells[k] = TREE;
                }
            }
            scattered(&mut f, 100)
        }
        // As in Daniel's film of the original: most of them together, some
        // in a second lot, a few here and there, called to the middle.
        "film 110" => {
            let mut units = f.camp(75, [27, 27], 9);
            units.extend(f.camp(25, [17, 38], 5));
            for p in [[44, 26], [46, 28], [47, 24], [49, 30], [42, 22], [38, 21], [45, 36], [40, 44], [28, 45], [20, 28]] {
                units.push(f.unit(class::FOOTMAN, 1, p));
            }
            units
        }
        _ => {
            let n = name.rsplit(' ').next().unwrap().parse().unwrap();
            scattered(&mut f, n)
        }
    };
    // The farthest one, with nobody in its way, sets how soon it can be.
    let ideal = {
        let from: Vec<_> = units.iter().map(|&k| f.at(k)).collect();
        let mut alone = Field::new();
        alone.sim.gameplay.rules = rules;
        alone.g.cells = f.g.cells.clone();
        let gap = |p: [u16; 2]| p[0].abs_diff(to[0]).max(p[1].abs_diff(to[1]));
        let k = from.iter().copied().max_by_key(|&p| gap(p)).unwrap();
        let u = alone.unit(class::FOOTMAN, 1, k);
        muster(&mut alone, &[u], to, 200).all
    };
    let out = Muster { ideal, ..muster(&mut f, &units, to, 200) };
    let here: Vec<_> = units.iter().map(|&k| f.at(k)).collect();
    ticks(&mut f.sim, &mut f.m, &mut f.g, &f.lib, &f.c, 200);
    let later: Vec<_> = units.iter().map(|&k| f.at(k)).collect();
    assert_eq!(here, later, "{name}: somebody moved again");
    out
}

/// The army gathers sooner than before, keeps together and stays put.
#[test]
#[ignore = "Requires the installed original game archives"]
fn an_army_gathers_fast_and_stands_still() {
    let names = [
        "scattered 12",
        "scattered 40",
        "scattered 100",
        "scattered 200",
        "camp 40",
        "camp 120",
        "wood 100",
        "film 110",
    ];
    let played: Vec<[Muster; 3]> = std::thread::scope(|s| {
        let runs = names.map(|name| {
            s.spawn(move || [scene(name, 18), scene(name, 19), scene(name, RULES)])
        });
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    });
    for (name, [old, last, new]) in names.iter().zip(&played) {
        eprintln!("{name}\n  18: {old:?}\n  19: {last:?}\n  20: {new:?}");
    }
    for (name, [old, last, new]) in names.iter().zip(&played) {
        // All stand still about when the farthest one alone would have come.
        assert!(new.all <= new.ideal * 1.25, "{name}: {new:?}");
        assert!(new.fidgets <= old.fidgets.max(5), "{name}: {new:?}");
        // Those already there stay, and the others stop on reaching them.
        if name.starts_with("film") {
            assert!(new.all < last.all * 0.6 && new.steps * 10 < last.steps * 6, "{last:?} {new:?}");
        }
        // The scattered ones used to stay in a ring; now they come together.
        if name.starts_with("scattered") {
            assert!(new.mean < old.mean * 0.8, "{name}: {new:?}");
        }
        if name.ends_with("0") && old.all > old.ideal * 1.25 {
            assert!(new.all < old.all * 0.8, "{name}: {old:?} {new:?}");
        }
    }
}

/// A lake with a fish patch in it, seen by all.
fn lake(rules: u32) -> (super::fix_tests::Table, usize) {
    let mut t = super::fix_tests::Table::new(1);
    t.sim.gameplay.rules = rules;
    for y in 30..46 {
        for x in 30..46 {
            t.g.cells[y * 64 + x] = 0;
        }
    }
    let patch = t.put(class::FISHPATCH, 0, 0, [36, 36]);
    t.ticks(2);
    (t, patch)
}

/// No blow, arrow, spell, blast, Delete key or script takes a fish patch off
/// the map, and it goes on giving fish; by the rules before a stray arrow did.
#[test]
#[ignore = "Requires the installed original game archives"]
fn nothing_harms_a_fish_patch() {
    let (mut t, patch) = lake(18);
    apply_damage(&mut t.sim, &mut t.m, &t.g, &t.lib, &t.c, patch, 5, 1, Some(1));
    assert!(!alive(&t.m.objects[patch]), "the fault this version mends");

    let (mut t, patch) = lake(RULES);
    let state = |t: &super::fix_tests::Table| {
        let o = &t.m.objects[patch];
        (o.health, o.max_health, o.flags, o.owner, o.data.clone())
    };
    let whole = state(&t);
    for category in 0..=9 {
        for from in [None, Some(1)] {
            for amount in [1, 40, 10_000, u16::MAX] {
                apply_damage(
                    &mut t.sim, &mut t.m, &t.g, &t.lib, &t.c, patch, amount, category, from,
                );
                assert_eq!(state(&t), whole);
            }
        }
    }
    kill(&mut t.sim, &mut t.m, &t.g, &t.lib, patch);
    let _ = t.order(&Request::command("die", vec![patch]));
    assert_eq!(state(&t), whole);
    // Archers, a catapult and mages on the ground of the patch itself.
    let mut army = Vec::new();
    for (k, class) in [5, 5, 17, 17, 19].into_iter().enumerate() {
        army.push(t.put(class, 1, 1, [27, 32 + 2 * k as u16]));
    }
    for _ in 0..40 {
        let at = [t.m.objects[patch].x, t.m.objects[patch].y];
        let shot = Request {
            order: "attack_ground".into(),
            selected: army.clone(),
            cell: Some(at),
            ..Default::default()
        };
        let _ = t.order(&shot);
        for kind in [missile::FIRE, missile::ARROW] {
            let now = t.sim.ticks;
            t.sim.gameplay.projectiles.push(Projectile {
                target: usize::MAX,
                amount: 40,
                splash: 20,
                category: 3,
                cell: at,
                kind,
                launched: now,
                lands: now + 1,
                shooter: 17,
                ..Default::default()
            });
        }
        t.ticks(20);
        assert_eq!(state(&t).0, whole.0);
        assert!(alive(&t.m.objects[patch]));
    }
    for k in army {
        kill(&mut t.sim, &mut t.m, &t.g, &t.lib, k);
    }
    t.ticks(100);
    let boat = t.put(class::FISHING_BOAT, 1, 1, [40, 40]);
    t.click_on(&[boat], patch);
    t.ticks(900);
    assert_eq!(t.sim.gameplay.actors[boat].cargo[2], 50);
}
