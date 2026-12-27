//! Building preview uses the same original sheets and footprint as construction.
use super::{
    Game, MenuState, gpu_image,
    grid::{self, Grid},
    journal,
    mission::MissionUi,
    scene::Loaded,
    view::{MapView, Surface, hud_layout},
};
use bevy::{camera::visibility::RenderLayers, prelude::*, window::PrimaryWindow};
use retzar::{
    gameplay, hud,
    world::{FLAG_INACTIVE, class},
};
use std::collections::BTreeSet;

#[derive(Resource, Default)]
pub struct Placement {
    pub valid: bool,
    pub cell: Option<[u16; 2]>,
    key: String,
    parts: Vec<(Entity, Vec2, Vec2, bool)>,
    images: Vec<Handle<Image>>,
    /// The cells of a wall row being dragged (0x4fb850).
    row: Vec<Entity>,
    /// The placement grid of this version, and what its refused cells were
    /// last found for: tick, map, cell area, building kind and owner.
    grid: Grid,
    refused: Option<(Marked, Vec<bool>)>,
    /// The cells of the whole view, while the cheat «grid» shows them.
    cells: Grid,
    /// The frames drawn since the building was chosen, for the journal.
    frames: u32,
}
/// Whether `probe`, placed by `selected`, can stand where it is.
pub fn site(s: &super::scene::Scene, selected: &[usize], probe: &retzar::world::MapObject) -> bool {
    gameplay::can_place(&s.grid, &s.mission, &s.library, probe)
        && (probe.class != class::CRUSADEANCHOR
            || gameplay::crusade_reaches(&s.mission, &s.library, selected, probe))
}
type Marked = (u64, u32, grid::Area, usize, u8);
impl Placement {
    /// The first frames of every building placed go in the journal.
    fn note(&self, what: &str) {
        if self.frames <= 2 {
            journal::note(&format!("placing: frame {}, {what}", self.frames));
        }
    }
    /// The area the grid covers and its refused cells.
    #[cfg(test)]
    pub fn grid_shown(&self) -> Option<(grid::Area, &[bool])> {
        self.grid.shown()
    }
    /// No building is being placed: the preview and the grid go.
    fn clear(&mut self, world: &mut World) {
        if self.frames > 0 {
            journal::note("placing: over");
        }
        self.frames = 0;
        self.clear_preview(world);
        self.hide_grid(world);
    }
    fn hide_grid(&mut self, world: &mut World) {
        self.grid.clear(world);
        self.refused = None;
    }
    /// The cells of `area` that a building like `probe` could not cover, as
    /// the player knows them; found again only when the game, the area or
    /// the building changed.
    fn refused(
        &mut self,
        s: &super::scene::Scene,
        generation: u32,
        probe: &retzar::world::MapObject,
        area: grid::Area,
        selected: &[usize],
    ) -> Vec<bool> {
        let ticks = s.mission.simulation.as_ref().map_or(0, |sim| sim.ticks);
        let key = (ticks, generation, area, probe.class, probe.owner);
        if let Some((k, cells)) = &self.refused
            && *k == key
        {
            return cells.clone();
        }
        let mut cells = gameplay::refused_cells(&s.grid, &s.mission, &s.library, probe, area);
        // A crusade's banner stays by its cathedral.
        if probe.class == class::CRUSADEANCHOR {
            let [x0, y0, x1, _] = area;
            let mut at = probe.clone();
            for (i, refused) in cells.iter_mut().enumerate() {
                let i = i as i32;
                at.x = (x0 + i % (x1 - x0)) as u16;
                at.y = (y0 + i / (x1 - x0)) as u16;
                *refused |= !gameplay::crusade_reaches(&s.mission, &s.library, selected, &at);
            }
        }
        self.refused = Some((key, cells.clone()));
        cells
    }
    fn clear_preview(&mut self, world: &mut World) {
        for (e, _, _, _) in self.parts.drain(..) {
            world.despawn(e);
        }
        for e in self.row.drain(..) {
            world.despawn(e);
        }
        self.images.clear();
        self.key.clear();
        self.cell = None;
        self.valid = false;
    }
}
pub fn update(world: &mut World) {
    let mut preview = world.remove_resource::<Placement>().unwrap_or_default();
    let order = world.resource::<MissionUi>().target_order.clone();
    let wall_from = world.resource::<MissionUi>().wall_from;
    let alt = {
        let keys = world.resource::<ButtonInput<KeyCode>>();
        keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight)
    };
    let selected = world.resource::<MissionUi>().hud.selected.clone();
    let spawning = world.resource::<MissionUi>().spawning;
    let window = {
        let mut q = world.query_filtered::<&Window, With<PrimaryWindow>>();
        q.iter(world).next().cloned()
    };
    let Some(window) = window else {
        preview.clear(world);
        world.insert_resource(preview);
        return;
    };
    let surface = Surface::of(&window);
    let cursor = window.cursor_position();
    let settings = world.resource::<MenuState>().current_settings().clone();
    let layout = hud_layout(surface, &settings);
    let panel = world.resource::<MissionUi>().hud.panel.is_some();
    let pointer = cursor.map(|p| world.resource::<MapView>().world(surface, p));
    let magnification = world.resource::<MapView>().magnification(surface);
    // The map points at the top left and bottom right of the window.
    let screen = {
        let view = world.resource::<MapView>();
        [
            view.world(surface, Vec2::ZERO),
            view.world(surface, surface.physical / surface.dpi),
        ]
    };
    let over_map = cursor.is_some_and(|p| {
        let p = layout.point(surface, p);
        !hud::blocks_map(
            &world.resource::<MissionUi>().hud,
            [p.x, p.y],
            hud::Layout {
                width: layout.size.x as i32,
                height: layout.size.y as i32,
                left: settings.layout == 1,
            },
        )
    });
    let cell_grid = world.resource::<MissionUi>().cell_grid;
    world.resource_scope(|world, loaded: Mut<Loaded>| {
        let Some(s) = &loaded.scene else {
            preview.clear(world);
            preview.cells.clear(world);
            return;
        };
        // The cells on screen, those cut by its edges included.
        let side = s.side as f32;
        let area = [
            (screen[0].x / 32.).floor().clamp(0., side),
            (-screen[0].y / 32.).floor().clamp(0., side),
            (screen[1].x / 32.).ceil().clamp(0., side),
            (-screen[1].y / 32.).ceil().clamp(0., side),
        ]
        .map(|n| n as i32);
        if cell_grid {
            let width = grid::line_width(magnification);
            let strength = settings.grid_strength;
            (preview.cells).show(world, area, width, strength, Vec::new());
        } else {
            preview.cells.clear(world);
        }
        world.resource_scope(|world, game: Mut<Game>| {
            let inside = |p: &Vec2| {
                over_map
                    && !panel
                    && p.x >= 0.
                    && p.y <= 0.
                    && p.x < s.side as f32 * 32.
                    && -p.y < s.side as f32 * 32.
            };
            // The cheat panel's «spawn»: the object at the pointer, green
            // where its site test passes (vt+0x28c).
            if let Some((class, civ, owner)) = spawning {
                preview.hide_grid(world);
                let probe = pointer.filter(inside).and_then(|p| {
                    let cell = [(p.x / 32.) as u16, (-p.y / 32.) as u16];
                    gameplay::cheats::spawn_probe(&s.library, class, civ, owner, cell)
                });
                let Some(probe) = probe else {
                    preview.clear_preview(world);
                    return;
                };
                let valid = s.mission.simulation.as_ref().is_some_and(|sim| {
                    gameplay::cheats::spawn_site(sim, &s.mission, &s.grid, &s.library, &probe)
                });
                let key = format!("{}:spawn:{class}:{civ}:{owner}", loaded.generation);
                show_preview(&mut preview, world, s, &game, &probe, valid, key);
                preview.valid = valid;
                preview.cell = Some([probe.x, probe.y]);
                return;
            }
            // Buildings, and the crusade anchor a cathedral places.
            let Some(order) = order.as_ref().filter(|o| {
                let a = game.gameplay.action(o);
                a.starts_with("build ") || a.eq_ignore_ascii_case("create crusadeanchor")
            }) else {
                preview.clear(world);
                return;
            };
            let builder = if game.gameplay.action(order).starts_with("build ") {
                class::PEON
            } else {
                class::CATHEDRAL
            };
            let Some(worker) = selected
                .iter()
                .filter_map(|&i| s.mission.objects.get(i))
                .find(|o| {
                    o.owner == s.mission.player()
                        && o.class == builder
                        && o.flags & FLAG_INACTIVE == 0
                })
            else {
                preview.clear(world);
                return;
            };
            preview.frames = preview.frames.saturating_add(1);
            preview.note(order);
            let on_map = pointer.filter(|p| {
                over_map
                    && !panel
                    && p.x >= 0.
                    && p.y <= 0.
                    && p.x < s.side as f32 * 32.
                    && -p.y < s.side as f32 * 32.
            });
            if settings.placement_grid {
                // Only the kind and owner of the building matter, not where.
                if let Some(probe) =
                    gameplay::building_at(&s.library, &game.gameplay, worker, order, [16, 16])
                {
                    let refused = preview.refused(s, loaded.generation, &probe, area, &selected);
                    let width = grid::line_width(magnification);
                    (preview.grid).show(world, area, width, settings.grid_strength, refused);
                }
            } else {
                preview.hide_grid(world);
            }
            preview.note("grid ready");
            let Some(p) = on_map else {
                for (e, _, _, _) in &preview.parts {
                    if let Some(mut v) = world.get_mut::<Visibility>(*e) {
                        *v = Visibility::Hidden;
                    }
                }
                preview.cell = None;
                return;
            };
            let Some(probe) = gameplay::building_at(
                &s.library,
                &game.gameplay,
                worker,
                order,
                [(p.x / 32.) as u16, (-p.y / 32.) as u16],
            ) else {
                preview.clear_preview(world);
                return;
            };
            let valid = site(s, &selected, &probe);
            let key = format!(
                "{}:{order}:{}:{}",
                loaded.generation, worker.civilization, worker.owner
            );
            show_preview(&mut preview, world, s, &game, &probe, valid, key);
            preview.note("building ready");
            // A wall row being dragged shows each of its cells (0x4fb850).
            let row = match wall_from {
                Some(from) => super::mission::wall_preview(
                    s,
                    &game,
                    order,
                    &selected,
                    from,
                    [probe.x, probe.y],
                    alt,
                ),
                None => Vec::new(),
            };
            while preview.row.len() < row.len() {
                let e = world
                    .spawn((
                        Sprite::from_color(Color::WHITE, Vec2::splat(30.)),
                        Transform::from_xyz(0., 0., 404.),
                        RenderLayers::layer(1),
                    ))
                    .id();
                preview.row.push(e);
            }
            let extra: Vec<Entity> = preview.row.drain(row.len()..).collect();
            for e in extra {
                world.despawn(e);
            }
            for (&e, &(p, ok)) in preview.row.iter().zip(&row) {
                if let Some(mut t) = world.get_mut::<Transform>(e) {
                    t.translation.x = p[0] as f32 * 32. + 16.;
                    t.translation.y = -(p[1] as f32) * 32. - 16.;
                }
                if let Some(mut sprite) = world.get_mut::<Sprite>(e) {
                    sprite.color = if ok {
                        Color::srgba(0.3, 1., 0.3, 0.35)
                    } else {
                        Color::srgba(1., 0.2, 0.2, 0.4)
                    };
                }
            }
            preview.valid = valid;
            preview.cell = Some([probe.x, probe.y]);
        });
    });
    world.insert_resource(preview);
}

/// The object being placed at its place: its pictures and its cells, made
/// again when `key` changes, green where it can stand and red elsewhere.
fn show_preview(
    preview: &mut Placement,
    world: &mut World,
    s: &super::scene::Scene,
    game: &Game,
    probe: &retzar::world::MapObject,
    valid: bool,
    key: String,
) {
    if preview.key != key {
        preview.clear_preview(world);
        let mut mission = s.mission.clone();
        mission.simulation = None;
        let index = mission.objects.len();
        let mut art = probe.clone();
        art.x = 0;
        art.y = 0;
        mission.objects.push(art);
        if let Ok(built) = s.library.build_indices(
            &game.assets,
            &mission,
            s.side,
            Some(&BTreeSet::from([index])),
        ) {
            let sizes: Vec<_> = built
                .images
                .iter()
                .map(|b| Vec2::new(b.width as f32, b.height as f32))
                .collect();
            preview.images = built
                .images
                .into_iter()
                .map(|b| world.resource_mut::<Assets<Image>>().add(gpu_image(b)))
                .collect();
            for v in built.visuals {
                let size = sizes[v.image];
                let e = world
                    .spawn((
                        Sprite {
                            custom_size: Some(size),
                            ..Sprite::from_image(preview.images[v.image].clone())
                        },
                        Transform::from_xyz(0., 0., 405.),
                        RenderLayers::layer(1),
                    ))
                    .id();
                preview
                    .parts
                    .push((e, Vec2::from_array(v.top_left), size, false));
            }
        }
        let size = s.library.cell_footprint(probe);
        for y in 0..size[1] {
            for x in 0..size[0] {
                let e = world
                    .spawn((
                        Sprite::from_color(Color::WHITE, Vec2::splat(30.)),
                        Transform::from_xyz(0., 0., 404.),
                        RenderLayers::layer(1),
                    ))
                    .id();
                preview.parts.push((
                    e,
                    Vec2::new(x as f32 * 32., -(y as f32) * 32.),
                    Vec2::splat(30.),
                    true,
                ));
            }
        }
        preview.key = key;
    }
    for (e, at, size, tile) in &preview.parts {
        if let Some(mut t) = world.get_mut::<Transform>(*e) {
            t.translation.x = probe.x as f32 * 32. + at.x + size.x / 2.;
            t.translation.y = -(probe.y as f32) * 32. + at.y - size.y / 2.;
        }
        if let Some(mut sprite) = world.get_mut::<Sprite>(*e) {
            sprite.color = if valid {
                Color::srgba(0.3, 1., 0.3, if *tile { 0.25 } else { 0.6 })
            } else {
                Color::srgba(1., 0.2, 0.2, if *tile { 0.3 } else { 0.6 })
            };
        }
        if let Some(mut v) = world.get_mut::<Visibility>(*e) {
            *v = Visibility::Visible;
        }
    }
}
