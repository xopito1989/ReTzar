//! Building preview uses the same original sheets and footprint as construction.
use super::{
    Game, MenuState,
    grid::{self, Grid},
    journal,
    mission::MissionUi,
    picture_images,
    scene::Loaded,
    view::{MapView, Surface, hud_layout},
};
use bevy::{camera::visibility::RenderLayers, prelude::*, window::PrimaryWindow};
use retzar::{gameplay, hud, world::class};
use std::collections::BTreeSet;

#[derive(Resource, Default)]
pub struct Placement {
    pub valid: bool,
    pub cell: Option<[u16; 2]>,
    key: String,
    parts: Vec<(Entity, Vec2, Vec2)>,
    images: Vec<Handle<Image>>,
    /// The cells of a wall row being dragged (0x4fb850).
    row: Vec<Entity>,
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
impl Placement {
    #[cfg(test)]
    pub fn shown(&self) -> bool {
        !self.parts.is_empty()
    }
    /// The first frames of every building placed go in the journal.
    fn note(&self, what: &str) {
        if self.frames <= 2 {
            journal::note(&format!("placing: frame {}, {what}", self.frames));
        }
    }
    /// No building is being placed: the preview goes.
    fn clear(&mut self, world: &mut World) {
        if self.frames > 0 {
            journal::note("placing: over");
        }
        self.frames = 0;
        self.clear_preview(world);
    }
    fn clear_preview(&mut self, world: &mut World) {
        for (e, _, _) in self.parts.drain(..) {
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
    let gate_way = world.resource::<MissionUi>().gate_way;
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
                panel: settings.layout.into(),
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
            (preview.cells).show(world, area, width);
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
            let builders = gameplay::builders(&game.gameplay, &s.mission, &selected, order);
            let Some(worker) = builders.first().map(|&i| &s.mission.objects[i]) else {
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
            let Some(p) = on_map else {
                for (e, _, _) in &preview.parts {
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
                gate_way,
            ) else {
                preview.clear_preview(world);
                return;
            };
            let valid = site(s, &selected, &probe);
            let key = format!(
                "{}:{order}:{}:{}:{gate_way}",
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
                    &builders,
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

/// The object being placed at its place: its pictures, made again when
/// `key` changes, green where it can stand and red elsewhere.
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
        if let Ok(mut built) = s.library.build_indices(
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
            (preview.images, _) = picture_images(
                world,
                &mut built,
                &mut Default::default(),
                &Default::default(),
            );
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
                preview.parts.push((e, Vec2::from_array(v.top_left), size));
            }
        }
        preview.key = key;
    }
    for (e, at, size) in &preview.parts {
        if let Some(mut t) = world.get_mut::<Transform>(*e) {
            t.translation.x = probe.x as f32 * 32. + at.x + size.x / 2.;
            t.translation.y = -(probe.y as f32) * 32. + at.y - size.y / 2.;
        }
        if let Some(mut sprite) = world.get_mut::<Sprite>(*e) {
            sprite.color = if valid {
                Color::srgba(0.3, 1., 0.3, 0.6)
            } else {
                Color::srgba(1., 0.2, 0.2, 0.6)
            };
        }
        if let Some(mut v) = world.get_mut::<Visibility>(*e) {
            *v = Visibility::Visible;
        }
    }
}
