//! The map editor on screen: a map opened with the game still, its fog
//! lifted, and the cheat panel turned into the editor's window. The tools
//! wait on the map as the panel's «spawn» does; what they change is the
//! map itself (`retzar::editor`), drawn again as it changes, and saved as
//! a `.wmp` in the `Maps` folder, where the map lists find it.
use super::{
    Game, MenuState,
    mission::{MissionUi, post},
    scene::{Loaded, Scene},
};
use bevy::{camera::visibility::RenderLayers, prelude::*};
use retzar::{
    editor::{self, Palette},
    hud::{
        Panel,
        cheat_panel::{self as panel, CheatControl as C, CheatTab, EditorChoices},
        editor_bar::Category,
        rules_panel::RulesControl,
    },
    terrain::Terrain,
    world::{self, Layer, ObjectVisual},
};
use std::collections::{BTreeSet, HashMap};

/// A key for the field being written in the rules window.
#[derive(Clone, Debug)]
pub enum Typed {
    Text(String),
    Back,
    Enter,
    /// Escape: the field is done.
    Done,
}

/// A change asked of the map.
#[derive(Clone, Debug)]
pub enum EditOp {
    /// A terrain type painted around a point (in cells).
    Paint {
        at: [f32; 2],
        kind: u8,
    },
    /// Trees planted or felled around a point.
    Trees {
        at: [f32; 2],
        on: bool,
    },
    Place {
        class: usize,
        civ: u8,
        owner: u8,
        cell: [u16; 2],
    },
    Erase(usize),
    EraseSelected,
    /// A copy of the object put at the cell.
    Duplicate {
        from: usize,
        cell: [u16; 2],
    },
    /// The selected units turned by one eighth (1 clockwise, -1 back).
    Rotate(i8),
    /// A control of the rules window.
    Rules(RulesControl),
    /// A control of the object's properties window.
    Props(retzar::hud::props_panel::PropsControl),
    /// A key for the rules window's field being written.
    Type(Typed),
    /// The rectangle drawn on the map for a field of the rules window.
    Area(u8, [i16; 4]),
    Clear,
    Save,
}

/// The pictures of a tree, by its cell value.
struct TreeArt {
    images: [Handle<Image>; 2],
    sizes: [Vec2; 2],
    anchors: [[f32; 2]; 2],
}

/// The map being edited.
#[derive(Resource)]
pub struct EditorSession {
    pub palette: Palette,
    terrain: Terrain,
    /// Objects taken away, left out of the saved map.
    pub deleted: BTreeSet<usize>,
    pub description: String,
    /// The terrain changed and waits to be drawn again, since when.
    ground_dirty: bool,
    ground_at: f32,
    seed: u64,
    /// The tree pictures of each cell, by index of the scene's visuals.
    trees: Option<HashMap<usize, Vec<usize>>>,
    tree_art: HashMap<usize, TreeArt>,
    /// The file this session saved, which a later save may replace.
    saved: Option<std::path::PathBuf>,
    /// The rules window changed the scripts.
    script_edited: bool,
}

/// The map just opened becomes the editor's.
pub fn start(world: &mut World) {
    world.resource_mut::<MenuState>().editing = false;
    let assets = world.resource::<Game>().assets.clone();
    let Some(scene) = world.resource::<Loaded>().scene.as_ref() else {
        return;
    };
    let biome = scene.biome.clone();
    let side = scene.side;
    let random = matches!(scene.selection, retzar::menu::Selection::Random { .. });
    let title = if random {
        retzar::lang::t("Nuova mappa").to_owned()
    } else {
        scene.title.clone()
    };
    let description = if random {
        String::new()
    } else {
        scene.description.clone()
    };
    let (palette, terrain) = match (
        Palette::load(&assets, &biome),
        Terrain::load(&assets, &biome),
    ) {
        (Ok(p), Ok(t)) => (p, t),
        (Err(e), _) | (_, Err(e)) => {
            let mut menu = world.resource_mut::<MenuState>();
            menu.notice = format!("Editor: {e}");
            menu.dirty = true;
            return;
        }
    };
    let mut ui = world.resource_mut::<MissionUi>();
    ui.hud.editor = EditorChoices {
        on: true,
        kinds: palette.kinds.clone(),
        brush: 2,
        title,
        side,
        ..Default::default()
    };
    ui.hud.cheats = true;
    ui.hud.cheat.tab = CheatTab::Map;
    ui.hud.cheat.owner = 1;
    // The whole map in sight, as the editor shows it.
    for cheat in [
        retzar::gameplay::cheats::Cheat::NoFog,
        retzar::gameplay::cheats::Cheat::Reveal,
    ] {
        ui.requests.push(retzar::gameplay::Request {
            order: "cheat".into(),
            cheat: Some(cheat),
            ..Default::default()
        });
    }
    // The bar on the left holds the tools; the window waits for «Mappa».
    ui.hud.set_panel(None);
    // A map of the player's own `Maps` folder, beside a portable pack, is
    // saved again into its own file.
    let menu = world.resource::<MenuState>();
    let saved = match world
        .resource::<Loaded>()
        .scene
        .as_ref()
        .map(|s| &s.selection)
    {
        Some(retzar::menu::Selection::Scenario {
            campaign: None,
            mission,
        }) if menu.source.is_file() => menu
            .catalog
            .missions
            .get(*mission)
            .map(|m| m.file.clone())
            .filter(|f| {
                f.is_file() && f.parent() == menu.source.parent().map(|d| d.join("Maps")).as_deref()
            }),
        _ => None,
    };
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(7, |d| d.as_nanos() as u64);
    world.insert_resource(EditorSession {
        palette,
        terrain,
        deleted: BTreeSet::new(),
        description,
        ground_dirty: false,
        ground_at: 0.,
        seed,
        trees: None,
        tree_art: HashMap::new(),
        saved,
        script_edited: false,
    });
    world.resource_mut::<MenuState>().dirty = true;
}

/// A control of the editor's window; false for the cheat panel's own.
pub(super) fn control(ui: &mut MissionUi, scene: &Scene, control: C) -> bool {
    if !ui.hud.editor.on {
        return false;
    }
    let tool = |ui: &mut MissionUi, c: C| {
        ui.hud.editor.tool = Some(c);
        ui.hud.editor.typing = false;
        ui.pointing = None;
        ui.target_order = None;
        ui.editor_last = None;
        ui.hud.set_panel(None);
    };
    match control {
        C::Paint(_) | C::Trees(_) | C::Erase => {
            ui.spawning = None;
            tool(ui, control);
        }
        C::Brush(step) => {
            let n = panel::BRUSHES.len() as i64;
            ui.hud.editor.brush =
                (ui.hud.editor.brush as i64 + step as i64).clamp(0, n - 1) as usize;
        }
        C::Place(class) => {
            let owned = panel::NATURE
                .iter()
                .any(|&(k, owned)| k == class && owned == 1);
            let owner = if owned {
                panel::owner(&ui.hud, &scene.mission)
            } else {
                0
            };
            let civ = if owner == 0 {
                0
            } else {
                panel::civilization(&ui.hud, &scene.mission)
            };
            ui.spawning = Some((class, civ, owner));
            tool(ui, control);
        }
        C::Spawn(class) => {
            let civ = panel::civilization(&ui.hud, &scene.mission);
            let owner = panel::owner(&ui.hud, &scene.mission);
            ui.spawning = Some((class, civ, owner));
            tool(ui, control);
        }
        C::Rename => ui.hud.editor.typing = !ui.hud.editor.typing,
        C::SaveMap => {
            ui.hud.editor.typing = false;
            ui.editor_ops.push(EditOp::Save);
        }
        C::ClearMap => ui.editor_ops.push(EditOp::Clear),
        C::Select => {
            ui.hud.editor.tool = None;
            ui.spawning = None;
        }
        C::Category(n) => {
            ui.hud.editor.category = match n {
                1 => Category::Buildings,
                2 => Category::Units,
                3 => Category::Objects,
                _ => Category::Terrain,
            };
            ui.hud.editor.scroll = 0;
        }
        C::Swatch(k) => {
            ui.hud.cheat.owner = k;
            if let Some((class, civ, owner)) = ui.spawning
                && owner != 0
            {
                ui.spawning = Some((class, civ, k));
            }
        }
        C::OpenRules => {
            ui.hud.editor.rules.picking = None;
            ui.hud.editor.tool = None;
            ui.spawning = None;
            ui.hud.set_panel(Some(Panel::Rules));
        }
        C::OpenMap => {
            ui.hud.editor.tool = None;
            ui.spawning = None;
            ui.hud.cheat.tab = CheatTab::Map;
            ui.hud.set_panel(Some(Panel::Cheats));
        }
        // A field takes the keys at once, before the next key arrives.
        C::Rules(RulesControl::Focus(f)) => {
            ui.hud.editor.rules.focus = Some(f);
            ui.hud.editor.rules.fresh = true;
        }
        C::Props(retzar::hud::props_panel::PropsControl::Focus(n)) => {
            ui.hud.editor.props_focus = Some(n);
            ui.hud.editor.props_fresh = true;
        }
        C::Rules(rc) => ui.editor_ops.push(EditOp::Rules(rc)),
        C::Props(pc) => ui.editor_ops.push(EditOp::Props(pc)),
        _ => return false,
    }
    true
}

/// What the line at the bottom says while a tool of the editor waits.
pub(super) fn waiting(ui: &MissionUi) -> Option<String> {
    let e = &ui.hud.editor;
    if !e.on {
        return None;
    }
    let end = retzar::lang::t("Tasto destro per finire.");
    let name = |k: u8| {
        e.kinds
            .iter()
            .find(|(kind, _)| *kind == k)
            .map_or(String::new(), |(_, n)| n.clone())
    };
    let words = match e.tool? {
        C::Paint(k) => retzar::lang::fill(
            "Dipingi «{}» tenendo premuto il tasto sinistro.",
            &[&name(k)],
        ),
        C::Trees(true) => {
            retzar::lang::t("Pianta alberi tenendo premuto il tasto sinistro.").into()
        }
        C::Trees(false) => {
            retzar::lang::t("Togli alberi tenendo premuto il tasto sinistro.").into()
        }
        C::Erase => retzar::lang::t("Clicca gli oggetti da togliere dalla mappa.").into(),
        C::Place(_) | C::Spawn(_) => {
            retzar::lang::t("Clicca i punti della mappa dove metterlo.").into()
        }
        _ => return None,
    };
    Some(format!("{words} {end}"))
}

/// Carry out the changes asked this frame, and draw the terrain again once
/// the painting pauses.
pub fn update(world: &mut World) {
    let ops = std::mem::take(&mut world.resource_mut::<MissionUi>().editor_ops);
    let painting = world.resource::<MissionUi>().editor_painting;
    // The name is written only while the window is open.
    {
        let mut ui = world.resource_mut::<MissionUi>();
        if ui.hud.editor.typing && ui.hud.panel != Some(Panel::Cheats) {
            ui.hud.editor.typing = false;
        }
    }
    let now = world.resource::<Time>().elapsed_secs();
    world.resource_scope(|world, mut session: Mut<EditorSession>| {
        world.resource_scope(|world, mut loaded: Mut<Loaded>| {
            let Some(scene) = loaded.scene.as_mut() else {
                return;
            };
            let mut trees_changed = Vec::new();
            for op in ops {
                let result = apply(world, &mut session, scene, op, &mut trees_changed);
                if let Err(e) = result
                    && !e.is_empty()
                {
                    let mut ui = world.resource_mut::<MissionUi>();
                    post(&mut ui, e, now);
                    world.resource_mut::<MenuState>().dirty = true;
                }
            }
            if !trees_changed.is_empty() {
                let assets = world.resource::<Game>().assets.clone();
                if let Err(e) = redraw_trees(world, &mut session, scene, &assets, &trees_changed) {
                    warn!("Editor: alberi: {e}");
                }
                if let Ok(cells) = session.terrain.minimap(&scene.grid) {
                    scene.cells = cells;
                }
            }
            if session.ground_dirty && (!painting || now - session.ground_at > 0.6) {
                session.ground_dirty = false;
                session.ground_at = now;
                let EditorSession { terrain, .. } = &mut *session;
                if let Err(e) = super::scene::redraw_ground(world, scene, terrain) {
                    warn!("Editor: terreno: {e}");
                }
                world.resource_mut::<MenuState>().dirty = true;
            }
        });
    });
}

/// Cells within the brush around a point.
fn brushed(at: [f32; 2], radius: f32, side: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let r = radius.max(0.5);
    let (x0, x1) = ((at[0] - r).floor() as i64, (at[0] + r).ceil() as i64);
    let (y0, y1) = ((at[1] - r).floor() as i64, (at[1] + r).ceil() as i64);
    for y in y0.max(0)..y1.min(side as i64) {
        for x in x0.max(0)..x1.min(side as i64) {
            let (dx, dy) = (x as f32 + 0.5 - at[0], y as f32 + 0.5 - at[1]);
            if dx * dx + dy * dy <= r * r {
                out.push(y as usize * side + x as usize);
            }
        }
    }
    out
}

fn apply(
    world: &mut World,
    session: &mut EditorSession,
    scene: &mut Scene,
    op: EditOp,
    trees: &mut Vec<usize>,
) -> Result<(), String> {
    let radius = world.resource::<MissionUi>().hud.editor.radius();
    match op {
        EditOp::Paint { at, kind } => {
            // The brush paints the corners: its centre is the cell's.
            let before = scene.grid.cells.clone();
            let changed = editor::paint(&mut scene.grid, &session.palette, at, radius, kind);
            if !changed.is_empty() {
                session.ground_dirty = true;
                if session.ground_at == 0. {
                    session.ground_at = world.resource::<Time>().elapsed_secs();
                }
                trees.extend(
                    changed
                        .iter()
                        .copied()
                        .filter(|&c| before[c] >> 11 != scene.grid.cells[c] >> 11),
                );
            }
        }
        EditOp::Trees { at, on } => {
            for c in brushed(at, radius, scene.side) {
                session.seed = session
                    .seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                if editor::set_tree(&mut scene.grid, &session.palette, c, on, session.seed >> 33) {
                    trees.push(c);
                }
            }
        }
        EditOp::Place {
            class,
            civ,
            owner,
            cell,
        } => {
            let Some(mut sim) = scene.mission.simulation.take() else {
                return Ok(());
            };
            let result = retzar::gameplay::cheats::editor_place(
                &mut sim,
                &mut scene.mission,
                &scene.grid,
                &scene.library,
                &world.resource::<Game>().gameplay,
                class,
                civ,
                owner,
                cell,
            );
            scene.mission.simulation = Some(sim);
            if result.is_err() {
                return Err(retzar::lang::t("Qui non c'è posto.").into());
            }
        }
        EditOp::Duplicate { from, cell } => {
            let Some(o) = scene.mission.objects.get(from).cloned() else {
                return Ok(());
            };
            let Some(mut sim) = scene.mission.simulation.take() else {
                return Ok(());
            };
            let facing = retzar::gameplay::cheats::direction(&sim, from);
            let result = retzar::gameplay::cheats::editor_place(
                &mut sim,
                &mut scene.mission,
                &scene.grid,
                &scene.library,
                &world.resource::<Game>().gameplay,
                o.class,
                o.civilization,
                o.owner,
                cell,
            );
            if let Ok(j) = result {
                retzar::gameplay::cheats::editor_turn(&mut sim, &mut scene.mission, j, facing);
            }
            scene.mission.simulation = Some(sim);
            if result.is_err() {
                return Err(retzar::lang::t("Qui non c'è posto.").into());
            }
        }
        EditOp::Rotate(step) => {
            let selected = world.resource::<MissionUi>().hud.selected.clone();
            if let Some(mut sim) = scene.mission.simulation.take() {
                for j in selected {
                    let d = retzar::gameplay::cheats::direction(&sim, j);
                    let d = (d as i8 + step).rem_euclid(8) as u8;
                    retzar::gameplay::cheats::editor_turn(&mut sim, &mut scene.mission, j, d);
                }
                scene.mission.simulation = Some(sim);
            }
        }
        EditOp::Rules(rc) => {
            session.script_edited = true;
            super::editor_rules::apply(world, scene, rc);
        }
        EditOp::Props(pc) => super::editor_rules::props_control(world, scene, pc),
        EditOp::Type(t) => {
            if world.resource::<MissionUi>().hud.panel == Some(Panel::Properties) {
                super::editor_rules::props_typed(world, scene, t);
            } else {
                session.script_edited = true;
                super::editor_rules::typed(world, scene, t);
            }
        }
        EditOp::Area(f, rect) => {
            session.script_edited = true;
            super::editor_rules::area(world, scene, f, rect);
        }
        EditOp::Erase(j) => remove(session, scene, j),
        EditOp::EraseSelected => {
            let selected = std::mem::take(&mut world.resource_mut::<MissionUi>().hud.selected);
            for j in selected {
                remove(session, scene, j);
            }
            world.resource_mut::<MissionUi>().hud.selection_changed();
        }
        EditOp::Clear => {
            for j in 0..scene.mission.objects.len() {
                remove(session, scene, j);
            }
            let start = session.palette.start;
            let name = scene.grid.name.clone();
            let cleared = editor::blank(scene.side, start, &name);
            trees.extend((0..scene.grid.cells.len()).filter(|&c| scene.grid.cells[c] >> 10 != 0));
            scene.grid = cleared;
            session.ground_dirty = true;
            // The cliffs go with the terrain they stood on.
            for (v, e) in scene.visuals.iter().zip(&scene.visual_entities) {
                if v.object == usize::MAX
                    && !v.tree
                    && let Some(mut vis) = world.get_mut::<Visibility>(*e)
                {
                    *vis = Visibility::Hidden;
                }
            }
            let mut ui = world.resource_mut::<MissionUi>();
            ui.hud.selected.clear();
            ui.hud.selection_changed();
        }
        EditOp::Save => save(world, session, scene)?,
    }
    Ok(())
}

/// An object taken off the map, if it is the map's.
fn remove(session: &mut EditorSession, scene: &mut Scene, j: usize) {
    let Some(o) = scene.mission.objects.get(j) else {
        return;
    };
    if session.deleted.contains(&j) || o.flags & world::FLAG_INACTIVE != 0 && o.health == 0 {
        return;
    }
    if let Some(mut sim) = scene.mission.simulation.take() {
        retzar::gameplay::cheats::editor_remove(&mut sim, &mut scene.mission, j);
        scene.mission.simulation = Some(sim);
    }
    session.deleted.insert(j);
}

/// The cell a tree's picture stands on.
fn tree_cell(v: &ObjectVisual, side: usize) -> usize {
    let x = (v.footprint[0] / 32.).floor().max(0.) as usize;
    let y = (-(v.footprint[1] + v.footprint[3]) / 32.).floor().max(0.) as usize;
    y * side + x
}

/// The pictures of the trees of `cells` as the grid now has them.
fn redraw_trees(
    world: &mut World,
    session: &mut EditorSession,
    scene: &mut Scene,
    assets: &retzar::assets::GameAssets,
    cells: &[usize],
) -> retzar::Result<()> {
    let side = scene.side;
    let index = session.trees.get_or_insert_with(|| {
        let mut map: HashMap<usize, Vec<usize>> = HashMap::new();
        for (k, v) in scene.visuals.iter().enumerate() {
            if v.object == usize::MAX && v.tree {
                map.entry(tree_cell(v, side)).or_default().push(k);
            }
        }
        map
    });
    let cells: BTreeSet<usize> = cells.iter().copied().collect();
    let transparent = world.resource::<MissionUi>().transparent_trees;
    let mut spawned = Vec::new();
    for &c in &cells {
        for k in index.remove(&c).unwrap_or_default() {
            if let Some(&e) = scene.visual_entities.get(k)
                && let Some(mut vis) = world.get_mut::<Visibility>(e)
            {
                *vis = Visibility::Hidden;
            }
        }
        let value = (scene.grid.cells[c] >> 11) as usize;
        if value == 0 {
            continue;
        }
        if !session.tree_art.contains_key(&value) {
            let (pictures, hd, anchors) = world::tree_pictures(assets, &scene.biome, value)?;
            let sizes = pictures
                .each_ref()
                .map(|b| Vec2::new(b.width as f32, b.height as f32));
            let mut images = world.resource_mut::<Assets<Image>>();
            let [body, shadow] = pictures;
            let images = [
                images.add(super::picture_image(body, hd)),
                images.add(super::gpu_image(shadow)),
            ];
            scene.images.extend(images.iter().cloned());
            session.tree_art.insert(
                value,
                TreeArt {
                    images,
                    sizes,
                    anchors,
                },
            );
        }
        let art = &session.tree_art[&value];
        let x = (c % side) as f32 * 32.;
        let y = -((c / side) as f32) * 32.;
        // As `add_trees` draws them: the shadow, then the tree.
        for (k, layer) in [(1, Layer::Shadow), (0, Layer::Body)] {
            let [ax, ay] = art.anchors[k];
            let size = art.sizes[k];
            let v = ObjectVisual {
                object: usize::MAX,
                image: 0,
                top_left: [x - ax, y + ay],
                bounds: [x, y - 32., 32., 32.],
                footprint: [x, y - 32., 32., 32.],
                ground: false,
                animation: None,
                phase_ms: 0,
                start_row: 0,
                layer,
                tree: true,
            };
            let mut sprite = Sprite {
                custom_size: Some(size),
                ..Sprite::from_image(art.images[k].clone())
            };
            if transparent {
                sprite.color.set_alpha(0.5);
            }
            let e = world
                .spawn((
                    sprite,
                    Transform::from_xyz(
                        v.top_left[0] + size.x / 2.,
                        v.top_left[1] - size.y / 2.,
                        1.,
                    ),
                    RenderLayers::layer(1),
                ))
                .id();
            scene.entities.push(e);
            scene.visual_entities.push(e);
            scene.visuals.push(v);
            let at = scene.visuals.len() - 1;
            index.entry(c).or_default().push(at);
            spawned.push(at);
        }
    }
    if !spawned.is_empty() {
        let depths = world::painter_depths(&scene.visuals, &scene.mission, side);
        for k in spawned {
            if let Some(mut t) = world.get_mut::<Transform>(scene.visual_entities[k]) {
                t.translation.z = depths[k];
            }
        }
    }
    Ok(())
}

/// Write the map into the `Maps` folder of the game's data, where the
/// lists of maps read it, and list it there at once.
fn save(world: &mut World, session: &mut EditorSession, scene: &Scene) -> Result<(), String> {
    let title = world
        .resource::<MissionUi>()
        .hud
        .editor
        .title
        .trim()
        .to_owned();
    let title = if title.is_empty() {
        retzar::lang::t("Nuova mappa").to_owned()
    } else {
        title
    };
    let source = world.resource::<MenuState>().source.clone();
    let dir = if source.is_file() {
        source.parent().map(|d| d.join("Maps")).unwrap_or_default()
    } else {
        source.join("Maps")
    };
    let stem = editor::stem_for(&title);
    // Another map of the same name is not overwritten: the new one takes
    // a number.
    let mut path = dir.join(format!("{stem}.wmp"));
    let mut n = 2;
    while path.exists() && session.saved.as_ref() != Some(&path) {
        path = dir.join(format!("{stem} ({n}).wmp"));
        n += 1;
    }
    let stem = path
        .file_stem()
        .map_or(stem.clone(), |s| s.to_string_lossy().into_owned());
    // Where each kingdom starts: its castle, if it has one.
    let mut mission = scene.mission.clone();
    mission.simulation = None;
    for (k, start) in mission.starting_positions.iter_mut().enumerate() {
        let castle = scene.mission.objects.iter().enumerate().find(|(i, o)| {
            o.class == world::class::CASTLE
                && o.owner as usize == k + 1
                && !session.deleted.contains(i)
                && o.flags & world::FLAG_INACTIVE == 0
        });
        match castle {
            Some((_, o)) => *start = Some([o.x, o.y]),
            None if matches!(scene.selection, retzar::menu::Selection::Random { .. }) => {
                *start = None
            }
            None => {}
        }
    }
    let source_entries = match scene.selection {
        retzar::menu::Selection::Scenario { .. } => Some(&scene.source_entries),
        _ => None,
    };
    let bytes = editor::write(&editor::MapFile {
        stem: &stem,
        title: &title,
        description: &session.description,
        biome: &scene.biome,
        grid: &scene.grid,
        mission: &mission,
        deleted: &session.deleted,
        source: source_entries,
        script_edited: session.script_edited,
    })
    .map_err(|e| e.to_string())?;
    retzar::write_atomic(&path, &bytes).map_err(|e| e.to_string())?;
    session.saved = Some(path.clone());
    let shown = format!("Maps/{stem}.wmp");
    let now = world.resource::<Time>().elapsed_secs();
    {
        let mut ui = world.resource_mut::<MissionUi>();
        ui.hud.editor.file = shown.clone();
        post(
            &mut ui,
            retzar::lang::fill("Mappa salvata: {}", &[&shown]),
            now,
        );
    }
    let mut menu = world.resource_mut::<MenuState>();
    match retzar::scenario::ScenarioCatalog::load(&source) {
        Ok(catalog) => menu.catalog = catalog,
        Err(e) => warn!("Editor: elenco delle mappe: {e}"),
    }
    menu.dirty = true;
    Ok(())
}
