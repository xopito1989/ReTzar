//! The campaign of the TH clan (`retzar-clan-th`) played as a careful
//! player would, with nothing forced: the band advances together from
//! place to place, rests at the inn, and talks by walking up to people.
//! Losing a hero loses the mission, so each test also says that the
//! battles can be won. `TZAR_DATA_ROOT` names the pack with the maps
//! beside it, in `Campaign/El clan TH`.
use super::*;

const WHY: &str = "la campaña del clan TH";

fn play(mission: usize) -> Play {
    let catalog = crate::scenario::ScenarioCatalog::load(root()).unwrap();
    let campaign = catalog
        .campaigns
        .iter()
        .position(|c| c.title == "El clan TH")
        .expect(WHY);
    assert_eq!(catalog.campaigns[campaign].missions.len(), 6);
    let mut p = Play::open_at(&catalog, campaign, mission);
    p.second();
    p.second();
    p
}
impl Play {
    /// The hero of that name.
    fn named(&self, name: &str) -> u16 {
        let o = self.m.objects.iter().find(|o| o.name == name);
        o.unwrap_or_else(|| panic!("{name} assente")).id
    }
    /// The player's living fighters, by name for heroes.
    fn band(&self) -> Vec<u16> {
        self.m
            .objects
            .iter()
            .filter(|o| {
                o.owner == 1
                    && alive(o)
                    && o.flags & (FLAG_INACTIVE | FLAG_DYING) == 0
                    && (3..=38).contains(&o.class)
            })
            .map(|o| o.id)
            .collect()
    }
    /// The player's Ctrl+right click: the unit fights whoever it meets on
    /// the way.
    fn attack_move(&mut self, id: u16, cell: [u16; 2]) {
        let mut req = request("move", vec![self.obj(id)], cell, None);
        req.ctrl = true;
        let _ = issue(
            &mut self.sim,
            &mut self.m,
            &self.g,
            &self.lib,
            &self.c,
            &req,
        );
    }
    /// A step of the band toward the place, the badly hurt staying back.
    fn send(&mut self, cell: [u16; 2], shelter: [u16; 2]) {
        for id in self.band() {
            let o = &self.m.objects[self.obj(id)];
            let hurt = (o.health as u32) * 100 < o.max_health as u32 * 35;
            if hurt && !o.name.is_empty() {
                self.try_order("move", &[id], shelter, None);
            } else {
                self.attack_move(id, cell);
            }
        }
    }
    fn heroes_health(&self) -> i32 {
        self.m
            .objects
            .iter()
            .filter(|o| o.owner == 1 && !o.name.is_empty() && alive(o))
            .map(|o| o.health as i32 * 100 / o.max_health.max(1) as i32)
            .min()
            .unwrap_or(0)
    }
    /// The band fights its way to the place until `done`: the order given
    /// again every few seconds to those standing about.
    fn advance_to(
        &mut self,
        who: &[u16],
        cell: [u16; 2],
        seconds: u64,
        what: &str,
        done: impl Fn(&mut Play) -> bool,
    ) {
        for k in 0..seconds {
            if done(self) {
                return;
            }
            if let Some(over) = self.sim.gameplay.script.over {
                panic!("{what}: partita finita {over:?}{}", self.tale());
            }
            if k % 4 == 0 && std::env::var_os("CLAN_LOG").is_some() {
                self.report(what);
            }
            if k % 12 == 0 {
                let ids: Vec<u16> = if who.is_empty() {
                    self.band()
                } else {
                    who.to_vec()
                };
                for id in ids {
                    let o = &self.m.objects[self.obj(id)];
                    if alive(o) {
                        self.attack_move(id, cell);
                    }
                }
            }
            self.second();
        }
        let band: Vec<String> = self
            .band()
            .iter()
            .map(|&id| {
                let o = &self.m.objects[self.obj(id)];
                format!("{}{} {:?} {}", o.name, o.class, [o.x, o.y], o.health)
            })
            .collect();
        panic!("{what}: non avviene; {band:?}{}", self.tale());
    }
    /// The band goes beside the inn and stays until the heroes are whole.
    fn rest(&mut self, cell: [u16; 2]) {
        self.advance_to(&[], cell, 240, "riposo", |p| p.heroes_health() >= 95);
    }
    /// The rules run so far, without the inn's.
    fn tale(&self) -> String {
        let t = self
            .sim
            .gameplay
            .script
            .trace
            .0
            .as_deref()
            .unwrap_or_default();
        t.iter()
            .filter(|(_, l)| l.starts_with("regola") && !l.contains("descansa"))
            .map(|(ms, l)| format!("\n  {}:{:02} {l}", ms / 60_000, ms / 1000 % 60))
            .collect()
    }
    fn report(&self, title: &str) {
        let heroes: Vec<String> = self
            .m
            .objects
            .iter()
            .filter(|o| o.owner == 1 && !o.name.is_empty())
            .map(|o| format!("{} {}/{}", o.name, o.health, o.max_health))
            .collect();
        let s = self.sim.ticks * TICK_MS / 1000;
        eprintln!(
            "{title}: {}:{:02} {heroes:?} banda {}",
            s / 60,
            s % 60,
            self.band().len()
        );
        let foes = self.foes_near([64, 64], 200, &[2, 4]);
        let foes: Vec<_> = foes
            .iter()
            .take(8)
            .map(|f| {
                (
                    crate::world::CLASSES[f.3],
                    f.2,
                    &self.sim.gameplay.actors[f.1].intent,
                )
            })
            .collect();
        eprintln!("  enemigos: {foes:?}");
    }
    fn won(&self, next: &str) {
        let s = &self.sim.gameplay.script;
        assert!(s.over.is_some_and(|o| o.0), "{}", self.tale());
        assert_eq!(s.next_map.as_deref().unwrap_or(""), next);
    }
    fn over(&mut self) -> bool {
        self.sim.gameplay.script.over.is_some()
    }
}

#[test]
#[ignore = "Requires the game data and the clan's maps (TZAR_DATA_ROOT)"]
fn the_first_afternoon_ends_at_the_beacon() {
    let mut p = play(0);
    p.advance_to(&[], [24, 64], 200, "Psi", |p| p.fired("se_une_psi"));
    p.advance_to(&[], [24, 18], 260, "cazadores", |p| p.fired("cazadores"));
    p.rest([24, 63]);
    p.advance_to(&[], [70, 60], 300, "forja", |p| p.fired("se_une_maxi"));
    p.report("forja");
    p.rest([24, 63]);
    p.advance_to(&[], [79, 38], 300, "camino", |p| {
        p.foes_near([79, 38], 7, &[2]).is_empty() && p.at(p.named("Rey Paco"))[1] < 46
    });
    p.advance_to(&[], [78, 18], 400, "faro", |p| p.fired("fin"));
    p.until(20, Play::over);
    p.report("1");
    p.won("MAPS\\2 Noche tras noche.wmp");
}

/// Trains fighters while the stocks last, as a player does between nights.
fn train(p: &mut Play, building: usize, product: &str) {
    let Some(b) =
        p.m.objects
            .iter()
            .position(|o| o.owner == 1 && o.class == building && alive(o))
    else {
        return;
    };
    let mut req = Request::command(product, vec![b]);
    req.cell = None;
    let r = issue(&mut p.sim, &mut p.m, &p.g, &p.lib, &p.c, &req);
    if std::env::var_os("CLAN_LOG").is_some() {
        eprintln!("  entrena {product}: {r:?}");
    }
}

#[test]
#[ignore = "Requires the game data and the clan's maps (TZAR_DATA_ROOT)"]
fn the_five_nights_are_held_at_the_inn() {
    let mut p = play(1);
    for k in 0..1100u64 {
        if p.fired("amanece") || p.over() {
            break;
        }
        if k % 10 == 0 {
            train(&mut p, class::BARRACK, "e_footman");
        }
        // Out toward whoever comes near, back to the inn when none does.
        if k % 6 == 0 {
            // The last ones are looked for farther out.
            let reach = if p.fired("rezagados") { 60 } else { 24 };
            let near = p.foes_near([48, 48], reach, &[2]);
            let to = near.first().map_or([48, 53], |f| f.2);
            p.send(to, [49, 52]);
        }
        if k % 60 == 0 && std::env::var_os("CLAN_LOG").is_some() {
            p.report("noches");
        }
        p.second();
    }
    p.until(60, Play::over);
    p.report("2");
    p.won("MAPS\\3 Dos nombres parecidos.wmp");
}

/// The gate talked through, by the relief or the supper, and the flight.
fn through_the_gate(answer: u16) {
    let mut p = play(2);
    p.answers = vec![("Puerta", answer)];
    let two = [p.named("Aksha"), p.named("PsiKosnake")];
    p.order("move", &two, [52, 38], None);
    p.until(120, |p| p.fired("puerta"));
    assert!(p.fired("puerta"), "{}", p.tale());
    p.until(5, |p| p.fired("cuela"));
    p.order("move", &two, [51, 16], None);
    p.until(120, |p| p.fired("huida"));
    assert!(p.fired("huida"), "{}", p.tale());
    flight(p);
}
fn flight(mut p: Play) {
    let three = ["Aksha", "PsiKosnake", "AKS"].map(|n| p.named(n));
    for _ in 0..30 {
        if p.fired("fin") || p.over() {
            break;
        }
        for id in three {
            let k = p.obj(id);
            if alive(&p.m.objects[k]) {
                p.try_order("move", &[id], [77, 78], None);
            }
        }
        p.until(8, |p| p.fired("fin"));
    }
    p.until(20, Play::over);
    p.report("3");
    p.won("MAPS\\4 El largo camino.wmp");
}

#[test]
#[ignore = "Requires the game data and the clan's maps (TZAR_DATA_ROOT)"]
fn aks_is_freed_by_passing_for_the_relief() {
    through_the_gate(4);
}

#[test]
#[ignore = "Requires the game data and the clan's maps (TZAR_DATA_ROOT)"]
fn aks_is_freed_by_the_forgotten_gap() {
    let mut p = play(2);
    let two = [p.named("Aksha"), p.named("PsiKosnake")];
    p.order("move", &two, [26, 42], None);
    p.until(60, |_| false);
    // Without looking for a fight: an attack would lead them to the gate.
    p.order("move", &two, [40, 14], None);
    p.until(90, |p| p.fired("detras"));
    assert!(p.fired("detras"), "{}", p.tale());
    p.advance_to(&two, [51, 16], 200, "prisión", |p| p.fired("huida"));
    flight(p);
}

#[test]
#[ignore = "Requires the game data and the clan's maps (TZAR_DATA_ROOT)"]
fn the_neighbours_cross_the_mountains() {
    let mut p = play(3);
    p.advance_to(&[], [50, 88], 300, "vado", |p| {
        p.foes_near([50, 88], 9, &[2]).is_empty() && p.at(p.named("Rey Paco"))[0] > 42
    });
    p.advance_to(&[], [52, 77], 300, "refugio", |p| p.fired("refugio"));
    p.rest([52, 76]);
    p.advance_to(&[], [74, 98], 300, "Conan", |p| p.fired("se_une_conan"));
    p.rest([52, 76]);
    p.advance_to(&[], [61, 67], 300, "claro", |p| {
        p.foes_near([61, 67], 9, &[2]).is_empty() && p.at(p.named("Rey Paco"))[1] < 72
    });
    p.rest([52, 76]);
    p.advance_to(&[], [74, 51], 300, "Rommel", |p| p.fired("se_une_rommel"));
    p.advance_to(&[], [93, 41], 400, "paso", |p| p.fired("paso"));
    p.report("paso");
    p.rest([52, 76]);
    p.advance_to(&[], [111, 25], 400, "final", |p| {
        p.foes_near([111, 25], 10, &[2]).is_empty() && p.at(p.named("Rey Paco"))[0] > 100
    });
    // The road is clear: the neighbours follow.
    let folk: Vec<u16> = peasants(&p, 1);
    p.advance_to(&[p.named("Rey Paco")], [113, 14], 120, "Paco", |p| {
        p.at(p.named("Rey Paco"))[1] < 17
    });
    for _ in 0..60 {
        if p.fired("fin") || p.over() {
            break;
        }
        for &id in &folk {
            p.try_order("move", &[id], [114, 14], None);
        }
        p.until(15, |p| p.fired("fin"));
    }
    p.until(20, Play::over);
    p.report("4");
    p.won("MAPS\\5 Entre gigantes.wmp");
}

#[test]
#[ignore = "Requires the game data and the clan's maps (TZAR_DATA_ROOT)"]
fn the_giants_learn_the_name_of_the_clan() {
    let mut p = play(4);
    let mut at = 0;
    let towers = [[64u16, 67], [96, 111], [31, 27]];
    for k in 0..3600u64 {
        if p.fired("fin") || p.over() {
            break;
        }
        if k % 10 == 0 {
            train(&mut p, class::BARRACK, "e_footman");
        }
        if k % 30 == 0 && k > 300 && std::env::var_os("CLAN_LOG").is_some() {
            p.report("gigantes");
            let near = p.foes_near(p.at(p.named("Rey Paco")), 14, &[2, 3, 4]).len();
            eprintln!("  Paco {:?}, cerca {near}", p.at(p.named("Rey Paco")));
        }
        // An army first, as the advice of the mission says.
        if k >= 300 && k % 12 == 0 {
            let fallen = p.fired("tregua");
            while at < 3 && p.fired(&format!("atalaya{}", [2, 3, 1][at])) {
                at += 1;
            }
            let weak = p.heroes_health() < 45;
            let to = if fallen && p.fired("duelo") {
                [74, 56]
            } else if fallen {
                [78, 54]
            } else if weak && at == 0 {
                [30, 98]
            } else if weak {
                towers[at - 1]
            } else {
                towers[at.min(2)]
            };
            let shelter = if at == 0 { [30, 98] } else { towers[at - 1] };
            p.send(to, shelter);
        }
        p.second();
    }
    p.until(20, Play::over);
    p.report("5");
    p.won("MAPS\\6 El reencuentro.wmp");
}

#[test]
#[ignore = "Requires the game data and the clan's maps (TZAR_DATA_ROOT)"]
fn the_oblivion_is_beaten_by_remembering() {
    let mut p = play(5);
    let home = [66, 72];
    for (rule, at) in [
        ("vuelve_maxi", [19u16, 98u16]),
        ("vuelve_psi", [93, 112]),
        ("vuelven_rommel", [115, 72]),
        ("vuelven_aks", [13, 57]),
        ("vuelven_rodaran", [36, 20]),
    ] {
        // The keepers stay with the inn.
        let who: Vec<u16> = p
            .band()
            .into_iter()
            .filter(|&id| !p.m.objects[p.obj(id)].name.is_empty())
            .collect();
        p.advance_to(&who, at, 500, rule, |p| p.fired(rule));
        p.rest(home);
    }
    assert!(p.var("$recuerdos") == 5, "{}", p.var("$recuerdos"));
    p.advance_to(&[], [99, 19], 600, "faro", |p| p.fired("fin"));
    p.until(20, Play::over);
    p.report("6");
    p.won("");
}

/// A hero's walk looked at closely: `CLAN_WALK=mission,name,order,x,y`.
#[test]
#[ignore = "A tool: requires CLAN_WALK and the clan's maps"]
fn a_walk_step_by_step() {
    let Ok(asked) = std::env::var("CLAN_WALK") else {
        return;
    };
    let a: Vec<&str> = asked.split(',').collect();
    let mut p = play(a[0].parse().unwrap());
    let id = p.named(a[1]);
    let cell = [a[3].parse().unwrap(), a[4].parse().unwrap()];
    eprintln!("orden aceptada: {}", p.try_order(a[2], &[id], cell, None));
    for k in 0..90 {
        if k % 3 == 0 {
            let i = p.obj(id);
            let intent = format!("{:?}", p.sim.gameplay.actors[i].intent);
            let intent: String = intent.chars().take(160).collect();
            eprintln!("{k}: {:?} {intent}", p.at(id));
        }
        p.second();
    }
    eprintln!("{}", p.tale());
}
