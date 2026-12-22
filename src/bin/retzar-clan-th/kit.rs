//! What the campaign's maps are made with: terrain, objects set on free
//! cells, and the scripts, written in few words.
use retzar::{
    Result,
    assets::GameAssets,
    dialogue::{Conversation, Phrase},
    editor::{self, MapFile, Palette, props},
    map::MapGrid,
    script::{Action, Area, Event, Named, Rule, Script, Selector, any, order},
    world::{FLAG_LOCKED, Kingdom, MapObject, MissionWorld, ObjectLibrary, class, starting},
};
use std::cell::RefCell;
use std::collections::{BTreeSet, VecDeque};

pub const ENEMY: u32 = 0x10;
pub const NEUTRAL: u32 = 0x20;
pub const ALLY: u32 = 0x41;
/// Allies that do not share what they see.
pub const PEACE: u32 = 0x40;
/// What a kingdom asks for in a `Diplomacy` action.
pub const WANTS_WAR: u32 = 0x1000_0000;
pub const WANTS_PEACE: u32 = 0x2000_0000;

/// A class by its name.
pub fn c(name: &str) -> usize {
    retzar::world::CLASSES
        .iter()
        .position(|n| *n == name)
        .unwrap_or_else(|| panic!("clase {name}"))
}

/// A step of a conversation.
pub enum T {
    /// A line of an object's.
    Say(u16, &'static str),
    /// Statements run with the line before.
    Do(&'static str),
    /// Answers to choose from, said by an object: the text, its
    /// statements and what follows it. The conversation then goes on.
    Pick(u16, Vec<(&'static str, &'static str, Vec<T>)>),
}

/// A named hero's figures.
pub struct Hero {
    pub name: &'static str,
    pub subtitle: &'static str,
    pub class: &'static str,
    pub civ: u8,
    pub health: u16,
    pub attack: u16,
    pub defence: u16,
}

pub struct Map {
    pub title: &'static str,
    pub stem: &'static str,
    pub description: &'static str,
    pub grid: MapGrid,
    pub palette: Palette,
    lib: ObjectLibrary,
    mission: MissionWorld,
    ids: BTreeSet<u16>,
    /// Cells under objects, and those kept free of trees.
    used: Vec<bool>,
    clear: Vec<bool>,
    ground: u8,
    patches: Vec<(u8, usize)>,
    seed: u64,
    script: RefCell<Script>,
    talks: RefCell<Vec<Conversation>>,
}

impl Map {
    pub fn new(
        assets: &GameAssets,
        stem: &'static str,
        title: &'static str,
        description: &'static str,
        side: usize,
        biome: &str,
        ground: u8,
    ) -> Result<Self> {
        let mission = MissionWorld {
            kingdoms: (1..=8)
                .map(|i| Kingdom {
                    name: format!("Reino {i}"),
                    color: i,
                    team: i,
                    civilization: 1,
                    ..Default::default()
                })
                .collect(),
            diplomacy: vec![ENEMY; 64],
            ..Default::default()
        };
        Ok(Self {
            title,
            stem,
            description,
            grid: editor::blank(side, ground, &format!("MAPS/{stem}")),
            palette: Palette::load(assets, biome)?,
            lib: ObjectLibrary::load(assets, biome)?,
            mission,
            ids: BTreeSet::new(),
            used: vec![false; side * side],
            clear: vec![false; side * side],
            ground,
            patches: Vec::new(),
            seed: stem
                .bytes()
                .fold(7u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64)),
            script: Default::default(),
            talks: Default::default(),
        })
    }
    fn random(&mut self) -> u64 {
        self.seed = self.seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.seed ^ (self.seed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    // The kingdoms.

    /// A kingdom that takes part; `ai` is the mode of its computer player
    /// (1 economy, 2 war, 3 both), none for the player's.
    pub fn kingdom(&mut self, i: usize, name: &str, civ: u8, ai: Option<u8>, stocks: [u32; 4]) {
        let k = &mut self.mission.kingdoms[i - 1];
        k.name = name.into();
        k.leader = name.into();
        k.active = true;
        k.civilization = civ;
        k.computer = ai.is_some();
        k.ai_mode = ai.unwrap_or(0);
        k.resources = stocks;
    }
    pub fn relation(&mut self, a: usize, b: usize, how: u32) {
        self.mission.diplomacy[(a - 1) * 8 + b - 1] = how;
        self.mission.diplomacy[(b - 1) * 8 + a - 1] = how;
    }

    // The land.

    pub fn blob(&mut self, x: f32, y: f32, r: f32, kind: u8) {
        editor::paint(&mut self.grid, &self.palette, [x, y], r, kind);
    }
    /// A strip through the points; over dry land it is kept free of trees.
    pub fn strip(&mut self, points: &[(f32, f32)], r: f32, kind: u8) {
        for w in points.windows(2) {
            let ((x0, y0), (x1, y1)) = (w[0], w[1]);
            let n = ((x1 - x0).hypot(y1 - y0) / (r * 0.7).max(0.7)).ceil() as usize;
            for i in 0..=n {
                let t = i as f32 / n.max(1) as f32;
                // A gentle wave, so that nothing runs ruled.
                let wave = (t * 9.4).sin() * 1.3;
                let len = (x1 - x0).hypot(y1 - y0).max(1.);
                let (nx, ny) = (-(y1 - y0) / len, (x1 - x0) / len);
                let (x, y) = (
                    x0 + (x1 - x0) * t + nx * wave,
                    y0 + (y1 - y0) * t + ny * wave,
                );
                self.blob(x, y, r, kind);
                if kind >= self.palette.water {
                    self.clearing(x, y, r + 1.5);
                }
            }
        }
    }
    pub fn clearing(&mut self, x: f32, y: f32, r: f32) {
        let side = self.grid.side;
        for j in 0..side {
            for i in 0..side {
                if (i as f32 - x).hypot(j as f32 - y) <= r {
                    self.clear[j * side + i] = true;
                }
            }
        }
    }
    /// Patches of another ground, `share` of the map in percent. They are
    /// laid with the woods, where nothing else has been painted: a road that
    /// crossed them would break up.
    pub fn patches(&mut self, kind: u8, share: usize) {
        self.patches.push((kind, share));
    }
    fn lay_patches(&mut self, kind: u8, share: usize) {
        let side = self.grid.side;
        let n = side * side * share / 100 / 20;
        for _ in 0..n {
            let x = (self.random() % side as u64) as f32;
            let y = (self.random() % side as u64) as f32;
            let r = 1.5 + (self.random() % 25) as f32 / 10.;
            if self.plain(x as usize, y as usize, r as usize + 3, kind) {
                self.blob(x, y, r, kind);
            }
        }
    }
    /// Two grounds that touch only by a corner of a cell have no picture of
    /// their own, just hard squares: the one of land is joined there.
    fn smooth(&mut self) {
        let side = self.grid.side;
        for _ in 0..30 {
            let mut left = 0;
            for cell in 0..side * side {
                let [a, b, c, d] = editor::corners(self.grid.cells[cell]);
                if a != c || b != d || a == b {
                    continue;
                }
                left += 1;
                let (x, y) = ((cell % side) as f32, (cell / side) as f32);
                // The corner that takes the other's ground.
                let (corner, kind) = if a > b { ([x + 1., y], a) } else { ([x, y], b) };
                editor::paint(&mut self.grid, &self.palette, corner, 0.5, kind);
            }
            if left == 0 {
                return;
            }
        }
        eprintln!("{}: quedan esquinas duras", self.stem);
    }
    /// Whether only the ground of the map, or `kind`, lies within `r` cells.
    fn plain(&self, x: usize, y: usize, r: usize, kind: u8) -> bool {
        let side = self.grid.side;
        (y.saturating_sub(r)..=(y + r).min(side - 1)).all(|j| {
            (x.saturating_sub(r)..=(x + r).min(side - 1)).all(|i| {
                editor::corners(self.grid.cells[j * side + i])
                    .iter()
                    .all(|&t| t == self.ground || t == kind)
            })
        })
    }
    fn wet(&self, cell: usize) -> bool {
        editor::corners(self.grid.cells[cell])
            .iter()
            .any(|&t| t < self.palette.water)
    }
    /// Woods where a smooth noise is above what leaves `share` percent of
    /// the map under trees, away from the clearings and the objects. Planted
    /// last.
    pub fn woods(&mut self, share: usize) {
        for (kind, share) in std::mem::take(&mut self.patches) {
            self.lay_patches(kind, share);
        }
        let side = self.grid.side;
        const STEP: usize = 9;
        let n = side / STEP + 3;
        let knots: Vec<f32> = (0..n * n)
            .map(|_| (self.random() % 1000) as f32 / 1000.)
            .collect();
        let at = |x: usize, y: usize| {
            let (fx, fy) = (x as f32 / STEP as f32, y as f32 / STEP as f32);
            let (i, j) = (fx as usize, fy as usize);
            let ease = |t: f32| t * t * (3. - 2. * t);
            let (u, v) = (ease(fx.fract()), ease(fy.fract()));
            let k = |i: usize, j: usize| knots[j * n + i];
            (k(i, j) * (1. - u) + k(i + 1, j) * u) * (1. - v)
                + (k(i, j + 1) * (1. - u) + k(i + 1, j + 1) * u) * v
        };
        let mut sorted: Vec<f32> = (0..side * side).map(|c| at(c % side, c / side)).collect();
        sorted.sort_by(f32::total_cmp);
        let limit = sorted[side * side * (100 - share) / 100];
        for cell in 0..side * side {
            let r = self.random();
            // Dense inside, a few lone trees outside.
            let inside = at(cell % side, cell / side) > limit;
            let plant = if inside { r % 10 < 7 } else { r % 60 == 0 };
            if plant && !self.clear[cell] && !self.used[cell] {
                editor::set_tree(&mut self.grid, &self.palette, cell, true, r >> 8);
            }
        }
    }

    // The objects.

    fn free(&self, x: i32, y: i32, size: [usize; 2], margin: i32) -> bool {
        let side = self.grid.side as i32;
        (y - margin..y + size[1] as i32 + margin).all(|j| {
            (x - margin..x + size[0] as i32 + margin).all(|i| {
                let inside = (1..side - 1).contains(&i) && (1..side - 1).contains(&j);
                inside && {
                    let k = (j * side + i) as usize;
                    !self.used[k] && !self.wet(k)
                }
            })
        })
    }
    /// An object at the free place nearest to the cell; its id.
    pub fn put(&mut self, name: &str, owner: u8, civ: u8, x: i32, y: i32) -> u16 {
        let cell = [x as u16, y as u16];
        let mut o =
            starting::new_object(&mut self.ids, 1, c(name), owner, civ, cell, &self.lib).unwrap();
        let size = self.lib.cell_footprint(&o);
        // A palisade's pieces stand side by side.
        let margin = i32::from(o.building() && !name.starts_with("wall"));
        let (px, py) = (0..40i32)
            .find_map(|r| {
                (-r..=r)
                    .flat_map(|dy| (-r..=r).map(move |dx| (dx, dy)))
                    .filter(|(dx, dy)| dx.abs().max(dy.abs()) == r)
                    .min_by_key(|&(dx, dy)| {
                        let ok = self.free(x + dx, y + dy, size, margin);
                        (!ok, dx * dx + dy * dy)
                    })
                    .filter(|&(dx, dy)| self.free(x + dx, y + dy, size, margin))
                    .map(|(dx, dy)| (x + dx, y + dy))
            })
            .unwrap_or_else(|| panic!("{}: sin sitio para {name} en {x},{y}", self.stem));
        (o.x, o.y) = (px as u16, py as u16);
        let side = self.grid.side;
        for j in 0..size[1] {
            for i in 0..size[0] {
                self.used[(py as usize + j) * side + px as usize + i] = true;
            }
        }
        let half = (size[0].max(size[1]) as f32) / 2.;
        self.clearing(px as f32 + half, py as f32 + half, half + 2.5);
        o.variant = (self.random() % 8) as u16;
        if o.building() {
            o.variant = 0;
        }
        self.mission.objects.push(o);
        self.mission.objects.last().unwrap().id
    }
    pub fn group(&mut self, n: usize, name: &str, owner: u8, civ: u8, x: i32, y: i32) -> Vec<u16> {
        (0..n).map(|_| self.put(name, owner, civ, x, y)).collect()
    }
    /// A mine with what it holds.
    pub fn mine(&mut self, name: &str, x: i32, y: i32, amount: u32) {
        let id = self.put(name, 0, 0, x, y);
        self.edit(id, |o, lib| {
            o.data.resize(72, 0);
            props::set(o, lib, props::Prop::Amount, &amount.to_string());
        });
    }
    fn edit(&mut self, id: u16, f: impl FnOnce(&mut MapObject, &ObjectLibrary)) {
        let o = self.mission.objects.iter_mut().find(|o| o.id == id);
        f(o.unwrap(), &self.lib);
    }
    pub fn hero(&mut self, h: &Hero, owner: u8, x: i32, y: i32) -> u16 {
        let id = self.put(h.class, owner, h.civ, x, y);
        self.edit(id, |o, lib| {
            use props::Prop::*;
            for (p, v) in [
                (Name, h.name.to_owned()),
                (Subtitle, h.subtitle.to_owned()),
                (Health, h.health.to_string()),
                (Attack, h.attack.to_string()),
                (Defence, h.defence.to_string()),
            ] {
                props::set(o, lib, p, &v);
            }
        });
        id
    }
    /// The object waits for [`Self::appear`].
    pub fn hide(&mut self, id: u16) {
        self.edit(id, |o, _| props::set_hidden(o, true));
    }
    /// The object cannot be ordered nor act until it is freed.
    pub fn lock(&mut self, id: u16) {
        self.edit(id, |o, _| {
            let f = props::flags(o) | FLAG_LOCKED;
            o.data[4..8].copy_from_slice(&f.to_le_bytes());
        });
    }
    pub fn at(&self, id: u16) -> (i32, i32) {
        let o = self.mission.objects.iter().find(|o| o.id == id).unwrap();
        (o.x as i32, o.y as i32)
    }

    // The script.

    pub fn event(&self, name: &str, value: Event) {
        self.script.borrow_mut().events.push(Named {
            name: name.into(),
            value,
        });
    }
    /// The units among `ids` (any of them) within `r` cells of an object.
    pub fn near(&self, name: &str, ids: &[u16], object: u16, r: u32) {
        self.event(name, Event::InArea(some(ids), around(object, r)));
    }
    /// Any of the objects within `r` cells of a place.
    pub fn inside(&self, name: &str, ids: &[u16], x: i32, y: i32, r: i32) {
        self.event(name, Event::InArea(some(ids), spot(x, y, r)));
    }
    /// None of the objects is left.
    pub fn dead(&self, name: &str, ids: &[u16]) {
        self.event(name, Event::Destroyed(every(ids)));
    }
    /// An action under a name of its own.
    pub fn named(&self, name: &str, value: Action) -> String {
        self.script.borrow_mut().actions.push(Named {
            name: name.into(),
            value,
        });
        name.into()
    }
    pub fn act(&self, value: Action) -> String {
        let name = format!("a{:03}", self.script.borrow().actions.len() + 1);
        self.named(&name, value)
    }
    /// Its actions run once, when the condition holds.
    pub fn rule(&self, name: &str, condition: &str, actions: &[String]) {
        self.script.borrow_mut().rules.push(Rule {
            name: name.into(),
            condition: condition.into(),
            actions: actions.to_vec(),
        });
    }
    pub fn story(&self, text: &str) -> String {
        self.act(Action::Story {
            text: text.into(),
            image: String::new(),
            sound: String::new(),
            music: String::new(),
            time: "0".into(),
            close: false,
        })
    }
    pub fn message(&self, title: &str, text: &str) -> String {
        self.act(Action::Message {
            text: text.into(),
            image: String::new(),
            title: title.into(),
        })
    }
    pub fn chat(&self, text: &str) -> String {
        self.act(Action::Chat(text.into()))
    }
    /// An objective, by the name [`Self::done`] takes it off by.
    pub fn quest(&self, name: &str, text: &str) -> String {
        self.named(
            name,
            Action::AddQuest {
                text: text.into(),
                portrait: String::new(),
            },
        )
    }
    pub fn done(&self, quest: &str) -> String {
        self.act(Action::RemoveQuest(quest.into()))
    }
    pub fn talk(&self, name: &str) -> String {
        self.act(Action::Conversation(name.into()))
    }
    pub fn wait(&self, ms: u32) -> String {
        self.act(Action::Delay(ms.to_string()))
    }
    pub fn set(&self, statements: &str) -> String {
        self.act(Action::Expression(statements.into()))
    }
    pub fn give(&self, ids: &[u16], owner: u8) -> String {
        self.act(Action::Owner(some(ids), owner))
    }
    pub fn property(&self, ids: &[u16], statements: &str) -> String {
        self.act(Action::SetProperty(some(ids), statements.into()))
    }
    pub fn appear(&self, ids: &[u16]) -> String {
        self.act(Action::Appear(some(ids)))
    }
    pub fn unlock(&self, ids: &[u16]) -> String {
        self.act(Action::Lock(some(ids), true))
    }
    pub fn look(&self, x: i32, y: i32) -> String {
        let a = spot(x, y, 0);
        self.act(Action::ScrollView(a.clone(), a))
    }
    pub fn reveal(&self, x: i32, y: i32, r: i32, ms: u32) -> String {
        self.act(Action::Explore(spot(x, y, r), ms.to_string()))
    }
    pub fn march(&self, ids: &[u16], x: i32, y: i32) -> String {
        self.act(Action::Order(some(ids), spot(x, y, 1), order::ADVANCE))
    }
    /// Every unit of the kingdom fights its way to the place.
    pub fn march_all(&self, kingdom: u8, x: i32, y: i32) -> String {
        let s = units(kingdom, any::UNIT, "1");
        self.act(Action::Order(s, spot(x, y, 2), order::ADVANCE))
    }
    pub fn spawn(&self, count: &str, name: &str, owner: u8, civ: u8, x: i32, y: i32) -> String {
        self.act(Action::Spawn {
            class: c(name) as u16,
            count: count.into(),
            owner,
            area: spot(x, y, 2),
            civilization: civ,
        })
    }
    pub fn clock(&self, name: &str) -> String {
        self.named(
            name,
            Action::SetTimer {
                init: "0".into(),
                countdown: false,
            },
        )
    }
    pub fn keep(&self) -> String {
        self.act(Action::KeepRule)
    }
    pub fn relate(&self, a: u8, b: u8, flags: u32) -> [String; 2] {
        [(a, b), (b, a)].map(|(from, to)| self.act(Action::Diplomacy { from, to, flags }))
    }
    /// The scripts alone decide the end of the mission.
    pub fn only_scripts(&self) -> String {
        self.act(Action::Status {
            kingdom: 1,
            cannot_win: true,
            cannot_lose: true,
        })
    }
    pub fn lose(&self, text: &str) -> String {
        self.act(Action::Lose(1, format!("|{text}")))
    }
    pub fn win(&self, text: &str) -> String {
        self.act(Action::Win(1, format!("|{text}")))
    }
    pub fn next(&self, stem: &str) -> String {
        self.act(Action::LoadMap(format!("MAPS\\{stem}.wmp")))
    }
    /// The mission is lost with any of the heroes, each with its words.
    pub fn mourn(&self, heroes: &[(u16, &str)]) {
        for (id, name) in heroes {
            let e = format!("cae_{id}");
            self.dead(&e, &[*id]);
            let text = format!(
                "{name} ha caído. Los TH no dejan a nadie atrás: hay que intentarlo otra vez."
            );
            self.rule(&e, &e, &[self.lose(&text)]);
        }
    }
    /// An inn heals the heroes that rest beside it.
    pub fn inn(&self, inn: u16, heroes: &[u16]) {
        for &h in heroes {
            let e = format!("descansa_{inn}_{h}");
            self.near(&e, &[h], inn, 6);
            let heal = "$health=@min($maxhealth,$health+6)";
            self.rule(&e, &e, &[self.keep(), self.property(&[h], heal)]);
        }
    }

    pub fn conversation(&self, name: &str, steps: Vec<T>) {
        let mut phrases = Vec::new();
        chain(&mut phrases, steps, Vec::new(), true);
        self.talks.borrow_mut().push(Conversation {
            name: name.into(),
            phrases,
        });
    }

    // The file.

    /// The cells a walker reaches from `from`.
    fn walk(&self, from: (i32, i32)) -> Vec<bool> {
        let side = self.grid.side as i32;
        let mut blocked = vec![false; self.grid.cells.len()];
        for (k, &cell) in self.grid.cells.iter().enumerate() {
            blocked[k] = cell >> 11 != 0 || self.wet(k);
        }
        for o in self
            .mission
            .objects
            .iter()
            .filter(|o| !class::is_unit(o.class))
        {
            let [w, h] = self.lib.cell_footprint(o);
            for j in 0..h {
                for i in 0..w {
                    blocked[(o.y as usize + j) * side as usize + o.x as usize + i] = true;
                }
            }
        }
        let mut seen = vec![false; blocked.len()];
        let mut queue = VecDeque::from([from]);
        seen[(from.1 * side + from.0) as usize] = true;
        while let Some((x, y)) = queue.pop_front() {
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (i, j) = (x + dx, y + dy);
                let k = (j * side + i) as usize;
                if (0..side).contains(&i) && (0..side).contains(&j) && !blocked[k] && !seen[k] {
                    seen[k] = true;
                    queue.push_back((i, j));
                }
            }
        }
        seen
    }
    /// The map in letters, for whoever draws it: `~` water, `t` trees, `#`
    /// buildings, `x` cells out of reach, digits the owners of the units.
    fn plan(&self, seen: &[bool]) {
        let side = self.grid.side;
        let mut out: Vec<char> = (0..side * side)
            .map(|k| match () {
                _ if self.wet(k) => '~',
                _ if self.grid.cells[k] >> 11 != 0 => 't',
                _ if self.used[k] => '#',
                _ if !seen[k] => 'x',
                _ => '.',
            })
            .collect();
        for o in self
            .mission
            .objects
            .iter()
            .filter(|o| class::is_unit(o.class))
        {
            out[o.y as usize * side + o.x as usize] = (b'0' + o.owner) as char;
        }
        for (y, row) in out.chunks(side).enumerate() {
            println!("{y:3} {}", row.iter().collect::<String>());
        }
    }
    /// The map's file, once every unit and every place named is shown to be
    /// within reach of the object `from`.
    pub fn finish(mut self, from: u16, places: &[(i32, i32)]) -> Result<(String, Vec<u8>)> {
        self.smooth();
        let seen = self.walk(self.at(from));
        if std::env::var("CLAN_PLAN").is_ok_and(|n| self.stem.starts_with(&n)) {
            self.plan(&seen);
        }
        let side = self.grid.side as i32;
        let close = |x: i32, y: i32| {
            (-2..=2).any(|dy| {
                (-2..=2).any(|dx| {
                    let (i, j) = (x + dx, y + dy);
                    (0..side).contains(&i)
                        && (0..side).contains(&j)
                        && seen[(j * side + i) as usize]
                })
            })
        };
        for o in &self.mission.objects {
            if class::is_unit(o.class) && !close(o.x as i32, o.y as i32) {
                return Err(format!(
                    "{}: {} {:?} en {},{} no se alcanza",
                    self.stem,
                    retzar::world::CLASSES[o.class],
                    o.name,
                    o.x,
                    o.y
                )
                .into());
            }
        }
        for &(x, y) in places {
            if !close(x, y) {
                return Err(format!("{}: {x},{y} no se alcanza", self.stem).into());
            }
        }
        self.mission.script = self.script.take();
        self.mission.conversations = self.talks.take();
        for a in &self.mission.script.actions {
            if a.name.len() > 31 {
                return Err(format!("{}: nombre largo {}", self.stem, a.name).into());
            }
        }
        let bytes = editor::write(&MapFile {
            stem: self.stem,
            title: self.title,
            description: self.description,
            biome: &self.palette.biome.to_ascii_lowercase(),
            grid: &self.grid,
            mission: &self.mission,
            deleted: &BTreeSet::new(),
            source: None,
            script_edited: true,
        })?;
        Ok((format!("{}.wmp", self.stem), bytes))
    }
}

/// Lays the steps after the phrases `open` (positions), or as openings
/// when `start`; the phrases left open at the end.
fn chain(
    out: &mut Vec<Phrase>,
    steps: Vec<T>,
    mut open: Vec<usize>,
    mut start: bool,
) -> Vec<usize> {
    fn add(
        out: &mut Vec<Phrase>,
        open: &[usize],
        start: bool,
        speaker: u16,
        text: &str,
        action: &str,
    ) -> usize {
        let index = out.len() as u16 + 1;
        for &k in open {
            out[k].next.push(index);
        }
        out.push(Phrase {
            index,
            speaker,
            start,
            condition: String::new(),
            action: action.into(),
            voice: String::new(),
            text: text.into(),
            next: Vec::new(),
        });
        out.len() - 1
    }
    for step in steps {
        match step {
            T::Say(who, text) => {
                open = vec![add(out, &open, start, who, text, "")];
                start = false;
            }
            T::Do(statements) => {
                for &k in &open {
                    let a = &mut out[k].action;
                    if !a.is_empty() {
                        a.push(';');
                    }
                    a.push_str(statements);
                }
            }
            T::Pick(who, answers) => {
                let mut ends = Vec::new();
                for (text, statements, then) in answers {
                    let k = add(out, &open, start, who, text, statements);
                    ends.extend(chain(out, then, vec![k], false));
                }
                open = ends;
                start = false;
            }
        }
    }
    open
}

/// Any of the objects.
pub fn some(ids: &[u16]) -> Selector {
    Selector {
        class: any::OBJECT,
        ids: ids.to_vec(),
        count: "0".into(),
        ..Default::default()
    }
}
/// All of the objects.
pub fn every(ids: &[u16]) -> Selector {
    Selector {
        all: true,
        ..some(ids)
    }
}
/// At least `count` of a kingdom's objects of a class.
pub fn units(kingdom: u8, class: u16, count: &str) -> Selector {
    Selector {
        by_class: true,
        class,
        kingdoms: 1 << (kingdom - 1),
        count: count.into(),
        ..Default::default()
    }
}
pub fn spot(x: i32, y: i32, r: i32) -> Area {
    Area {
        rect: [x - r, y - r, x + r, y + r].map(|v| v.max(0) as i16),
        radius: "0".into(),
        ..Default::default()
    }
}
pub fn around(object: u16, r: u32) -> Area {
    Area {
        around: true,
        object,
        radius: r.to_string(),
        ..Default::default()
    }
}
