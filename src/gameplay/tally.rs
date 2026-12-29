//! What each kingdom did in the game, for the statistics of its end (an
//! addition of this version). The counts only record what the simulation
//! does: nothing reads them back into the game.
use super::*;

/// The counts of a kingdom.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Tally {
    /// Health taken from the kingdoms that are not allies, and by them.
    pub damage_dealt: u64,
    pub damage_taken: u64,
    pub units_killed: u32,
    pub units_lost: u32,
    /// Finished buildings; walls, gates, bridges and fields do not count.
    pub buildings_destroyed: u32,
    pub buildings_lost: u32,
    /// The most peasants, finished towers and finished stone towers the
    /// kingdom had at once.
    pub max_peasants: u32,
    pub max_towers: u32,
    pub max_stone_towers: u32,
    /// What its peasants and fishing boats delivered: gold, stone, food
    /// and wood.
    pub gathered: [u64; 4],
    /// The gold its trade earned over what the traders took with them.
    pub gold_traded: u64,
    /// The gold got at the tavern in exchange for other resources.
    pub gold_converted: u64,
    /// The soldiers, mages, ships and engines of war that left its buildings
    /// or a tavern, and the researches it completed, each once.
    pub units_trained: u32,
    pub technologies: u32,
    /// Every unit that left its buildings or a tavern, peasants included.
    pub units_created: u32,
    /// Buildings finished; those of the start of the game do not count.
    pub buildings_built: u32,
    /// What units, buildings, researches, items and summonings cost: gold,
    /// stone, food and wood. What a cancelled one gave back is not in it, nor
    /// is what was lent, exchanged, traded or given away.
    pub spent: [u64; 4],
}

/// A kingdom's row of the statistics.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TallyRow {
    pub player: u8,
    pub name: String,
    /// Colour 1–8.
    pub color: u8,
    /// The team it shares with another kingdom, 0 for none.
    pub team: u8,
    /// Whether it won; `None` while its game goes on.
    pub won: Option<bool>,
    /// The score as F4 shows it.
    pub score: u64,
    /// European, Arab, Asian; unknown in the games kept by older versions.
    #[serde(default)]
    pub civilization: Option<u8>,
    pub tally: Tally,
}
/// The statistics of a game.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    /// Game time in milliseconds.
    pub time_ms: u64,
    /// And by the game's own, that of F4 (`Simulation::clock_ms`); unknown in
    /// the games kept by older versions.
    #[serde(default)]
    pub clock_ms: Option<u64>,
    /// Whether the counts of version 21 ([`Tally::units_created`] and those
    /// after it) run since the start: not in a game an older one began.
    #[serde(default)]
    pub full: bool,
    /// The winners first, then by team and score.
    pub rows: Vec<TallyRow>,
}

fn of(sim: &mut Simulation, owner: u8) -> Option<&mut Tally> {
    (1..=8)
        .contains(&owner)
        .then(|| sim.gameplay.tally.entry(owner).or_default())
}
/// What the statistics count of an object: `Some(true)` for a finished
/// building, `Some(false)` for a unit (animals aside).
fn counted(o: &MapObject) -> Option<bool> {
    if o.building() {
        (scripting::major(o.class) && o.flags & FLAG_CONSTRUCTION == 0).then_some(true)
    } else {
        ((class::PEON..=class::MESSIAH).contains(&o.class) || o.class == class::FISHING_BOAT)
            .then_some(false)
    }
}
/// Two kingdoms that are not allies.
fn foes(m: &MissionWorld, a: u8, b: u8) -> bool {
    (1..=8).contains(&a) && (1..=8).contains(&b) && !allied(m, a, b)
}

/// `by` took `health` points from `victim`.
pub(super) fn damage(sim: &mut Simulation, m: &MissionWorld, by: u8, victim: u8, health: u32) {
    if !foes(m, by, victim) {
        return;
    }
    if let Some(t) = of(sim, by) {
        t.damage_dealt += u64::from(health);
    }
    if let Some(t) = of(sim, victim) {
        t.damage_taken += u64::from(health);
    }
}
/// Object `j`, still of its kingdom, falls to a blow of `by`.
pub(super) fn killed(sim: &mut Simulation, m: &MissionWorld, by: u8, j: usize) {
    let o = &m.objects[j];
    if !foes(m, by, o.owner) {
        return;
    }
    let (kind, tally) = (counted(o), of(sim, by));
    if let (Some(building), Some(t)) = (kind, tally) {
        if building {
            t.buildings_destroyed += 1;
        } else {
            t.units_killed += 1;
        }
    }
}
/// Object `j`, still of its kingdom, is lost, whatever the reason.
pub(super) fn lost(sim: &mut Simulation, m: &MissionWorld, j: usize) {
    let o = &m.objects[j];
    let (kind, tally) = (counted(o), of(sim, o.owner));
    if let (Some(building), Some(t)) = (kind, tally) {
        if building {
            t.buildings_lost += 1;
        } else {
            t.units_lost += 1;
        }
    }
}
/// A load delivered for `owner`.
pub(super) fn gathered(sim: &mut Simulation, owner: u8, cargo: [u32; 4]) {
    if let Some(t) = of(sim, owner) {
        for (a, b) in t.gathered.iter_mut().zip(cargo) {
            *a += u64::from(b);
        }
    }
}
/// The profit of a trader's sale, in resource `r`.
pub(super) fn traded(sim: &mut Simulation, owner: u8, r: u8, profit: u32) {
    if r == 0
        && let Some(t) = of(sim, owner)
    {
        t.gold_traded += u64::from(profit);
    }
}
/// The tavern's exchange gave `n` of resource `r`.
pub(super) fn converted(sim: &mut Simulation, owner: u8, r: u8, n: u32) {
    if r == 0
        && let Some(t) = of(sim, owner)
    {
        t.gold_converted += u64::from(n);
    }
}
/// A unit of `class` trained or hired: peasants, traders, fishing boats and
/// animals are no army.
pub(super) fn trained(sim: &mut Simulation, owner: u8, class: usize) {
    if ((class::PEON..=class::MESSIAH).contains(&class) || class == class::FISHING_BOAT)
        && let Some(t) = of(sim, owner)
    {
        t.units_created += 1;
    }
    if (class::FOOTMAN..=class::MESSIAH).contains(&class)
        && let Some(t) = of(sim, owner)
    {
        t.units_trained += 1;
    }
}
/// Building `j` is finished.
pub(super) fn built(sim: &mut Simulation, m: &MissionWorld, j: usize) {
    let o = &m.objects[j];
    if counted(o) == Some(true)
        && let Some(t) = of(sim, o.owner)
    {
        t.buildings_built += 1;
    }
}
/// `owner` paid `cost` for something that is its own.
pub(super) fn spent(sim: &mut Simulation, owner: u8, cost: [u32; 4]) {
    if let Some(t) = of(sim, owner) {
        for (a, b) in t.spent.iter_mut().zip(cost) {
            *a += u64::from(b);
        }
    }
}
/// And got `cost` back, as it came to nothing.
pub(super) fn refunded(sim: &mut Simulation, owner: u8, cost: [u32; 4]) {
    if let Some(t) = of(sim, owner) {
        for (a, b) in t.spent.iter_mut().zip(cost) {
            *a = a.saturating_sub(u64::from(b));
        }
    }
}
/// A research completed for the first time.
pub(super) fn researched(sim: &mut Simulation, owner: u8) {
    if let Some(t) = of(sim, owner) {
        t.technologies += 1;
    }
}
/// The highest numbers of peasants and towers, taken once a second.
pub(super) fn peaks(sim: &mut Simulation, m: &MissionWorld) {
    let mut now = [[0u32; 3]; 9];
    for o in &m.objects {
        if !(1..=8).contains(&o.owner)
            || !matches!(
                o.class,
                class::PEON | class::TOWER_WOOD | class::TOWER_STONE
            )
            || !alive(o)
            || o.flags & (FLAG_DYING | FLAG_CONSTRUCTION) != 0
        {
            continue;
        }
        let n = &mut now[usize::from(o.owner)];
        match o.class {
            class::PEON => n[0] += 1,
            class::TOWER_STONE => {
                n[1] += 1;
                n[2] += 1;
            }
            _ => n[1] += 1,
        }
    }
    for (owner, n) in (0u8..).zip(now) {
        if n != [0; 3]
            && let Some(t) = of(sim, owner)
        {
            t.max_peasants = t.max_peasants.max(n[0]);
            t.max_towers = t.max_towers.max(n[1]);
            t.max_stone_towers = t.max_stone_towers.max(n[2]);
        }
    }
}

/// The statistics of the game as it stands.
pub fn report(sim: &Simulation, m: &MissionWorld) -> Report {
    let team_of = |k: u8| m.kingdoms[usize::from(k) - 1].team;
    let scores = scores(sim, m);
    let mut rows: Vec<TallyRow> = scores
        .iter()
        .map(|&(k, score, _)| {
            let kingdom = &m.kingdoms[usize::from(k) - 1];
            let shared = scores
                .iter()
                .any(|&(o, _, _)| o != k && team_of(o) == kingdom.team);
            TallyRow {
                player: k,
                name: if kingdom.name.trim().is_empty() {
                    kingdom.leader.clone()
                } else {
                    kingdom.name.clone()
                },
                color: kingdom.color,
                team: if shared { kingdom.team } else { 0 },
                won: scripting::outcome(&sim.gameplay.script, m, k),
                score,
                civilization: Some(m.civilization(k) as u8),
                tally: sim.gameplay.tally.get(&k).copied().unwrap_or_default(),
            }
        })
        .collect();
    // Who is left alone once the game is over has won it, also when the last
    // of the others gave up and no script says so.
    let left: Vec<usize> = (0..rows.len()).filter(|&i| rows[i].won.is_none()).collect();
    let lost = rows.iter().any(|r| r.won == Some(false));
    let won = rows.iter().any(|r| r.won == Some(true));
    if sim.gameplay.script.over.is_some()
        && lost
        && !won
        && let [first, rest @ ..] = &left[..]
        && (rest.iter()).all(|&i| rows[i].team != 0 && rows[i].team == rows[*first].team)
    {
        for i in left {
            rows[i].won = Some(true);
        }
    }
    // Stable: the scores stay from the best within a team.
    rows.sort_by_key(|r| (r.won != Some(true), r.team == 0, r.team));
    Report {
        time_ms: sim.played().as_millis() as u64,
        clock_ms: Some(sim.clock_ms()),
        full: sim.gameplay.counted,
        rows,
    }
}

/// How the game stands for the ranking ([`crate::net::ranking`]).
pub fn for_ranking(sim: &Simulation, m: &MissionWorld) -> crate::net::ranking::Report {
    crate::net::ranking::Report {
        ms: sim.played().as_millis() as u64,
        cheats: m.cheats.used != 0,
        rows: ends(sim, m)
            .into_iter()
            .map(|(kingdom, won)| crate::net::ranking::ReportRow {
                kingdom,
                won,
                race: m.kingdoms[usize::from(kingdom) - 1].civilization,
                tally: sim
                    .gameplay
                    .tally
                    .get(&kingdom)
                    .copied()
                    .unwrap_or_default(),
            })
            .collect(),
    }
}
/// How the game ended for each kingdom, so far.
pub fn ends(sim: &Simulation, m: &MissionWorld) -> Vec<(u8, Option<bool>)> {
    (1u8..)
        .zip(&m.kingdoms)
        .take(8)
        .filter(|(_, k)| k.active)
        .map(|(k, _)| (k, scripting::outcome(&sim.gameplay.script, m, k)))
        .collect()
}
