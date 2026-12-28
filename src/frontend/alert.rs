//! The alerts of Ctrl + Enter: a point of the map a player calls the allies'
//! attention to, blinking on the map and on the minimap, with its own sound.
use super::{
    MenuState, SoundPlayer,
    mission::{MissionUi, frame_pieces},
    scene::Loaded,
    view::{MapView, Surface, hud_layout},
};
use bevy::{camera::visibility::RenderLayers, prelude::*, window::PrimaryWindow};
use retzar::hud;

/// How long an alert shows, in seconds, and how often its frame closes in.
const SECONDS: f32 = 8.;
const BEAT: f32 = 1.;

/// The alerts that show, and their marks on the screen.
#[derive(Resource, Default)]
pub struct Alerts {
    shown: Vec<([u16; 2], f32)>,
    generation: u32,
    marks: Vec<Entity>,
}
impl Alerts {
    #[cfg(test)]
    pub fn cells(&self) -> Vec<[u16; 2]> {
        self.shown.iter().map(|(c, _)| *c).collect()
    }
}

/// An alert arrives for `cell`. One out of the map is ignored.
pub fn show(world: &mut World, cell: [u16; 2]) {
    let loaded = world.resource::<Loaded>();
    let side = loaded.scene.as_ref().map_or(0, |s| s.side);
    if cell.iter().any(|&v| v as usize >= side) {
        return;
    }
    let generation = loaded.generation;
    let now = world.resource::<Time>().elapsed_secs();
    let mut alerts = world.resource_mut::<Alerts>();
    if alerts.generation != generation {
        alerts.shown.clear();
        alerts.generation = generation;
    }
    // The same place again starts over.
    alerts.shown.retain(|(c, _)| *c != cell);
    alerts.shown.push((cell, now));
    if let Some(audio) = world.get_resource::<SoundPlayer>() {
        audio.player.alert();
    }
}

/// The sides, from the middle, of the two frames of an alert `age` seconds
/// old: one closes in on the point at each beat, the other stays.
fn frames(age: f32, near: f32, far: f32) -> [f32; 2] {
    let t = (age % BEAT) / BEAT;
    [far + (near - far) * t, near]
}

#[allow(clippy::too_many_arguments)]
pub fn update(
    mut commands: Commands,
    mut alerts: ResMut<Alerts>,
    loaded: Res<Loaded>,
    time: Res<Time>,
    menu: Res<MenuState>,
    ui: Res<MissionUi>,
    view: Res<MapView>,
    window: Single<&Window, With<PrimaryWindow>>,
) {
    if alerts.shown.is_empty() && alerts.marks.is_empty() {
        return;
    }
    for e in alerts.marks.drain(..) {
        commands.entity(e).despawn();
    }
    let now = time.elapsed_secs();
    let generation = loaded.generation;
    if alerts.generation != generation {
        alerts.shown.clear();
    }
    alerts.shown.retain(|(_, at)| now - at < SECONDS);
    let Some(scene) = &loaded.scene else {
        alerts.shown.clear();
        return;
    };
    let surface = Surface::of(&window);
    let settings = menu.current_settings();
    let layout = hud_layout(surface, settings);
    let line = view.line(surface) * 2.;
    let mut marks = Vec::new();
    let mut put = |r: [f32; 4], z: f32, color: Color, layer: usize| {
        marks.push(
            commands
                .spawn((
                    Sprite::from_color(color, Vec2::new(r[2], r[3])),
                    Transform::from_xyz(r[0] + r[2] / 2., r[1] + r[3] / 2., z),
                    RenderLayers::layer(layer),
                ))
                .id(),
        );
    };
    for &([x, y], at) in &alerts.shown {
        let age = now - at;
        let blink = if (age / 0.25) as u32 % 2 == 0 {
            Color::srgb(1., 0.1, 0.1)
        } else {
            Color::srgb(1., 1., 0.2)
        };
        let middle = [x as f32 * 32. + 16., -(y as f32 * 32. + 16.)];
        for half in frames(age, 20., 80.) {
            let r = [middle[0] - half, middle[1] - half, half * 2., half * 2.];
            for piece in frame_pieces(r, line) {
                put(
                    piece,
                    super::orders::OVER_FOG + 1.,
                    blink,
                    super::orders::LAYER,
                );
            }
        }
        if !ui.hud.frame().minimap() {
            continue;
        }
        let map = hud::map_rect(
            layout.size.x as i32,
            layout.size.y as i32,
            settings.layout == 1,
            ui.hud.frame(),
        );
        let side = scene.side as f32;
        let at = [
            map.x as f32 + (x as f32 + 0.5) / side * map.w as f32,
            map.y as f32 + (y as f32 + 0.5) / side * map.h as f32,
        ];
        for half in frames(age, 3., 14.) {
            // Whole pixels of the interface, inside the minimap.
            let lo = [
                (at[0] - half).max(map.x as f32).round(),
                (at[1] - half).max(map.y as f32).round(),
            ];
            let hi = [
                (at[0] + half).min((map.x + map.w) as f32).round(),
                (at[1] + half).min((map.y + map.h) as f32).round(),
            ];
            let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
            for [px, py, pw, ph] in [
                [lo[0], lo[1], w, 1.],
                [lo[0], hi[1] - 1., w, 1.],
                [lo[0], lo[1], 1., h],
                [hi[0] - 1., lo[1], 1., h],
            ] {
                let size = Vec2::new(pw, ph);
                let centre = layout.place(surface, Vec2::new(px, py), size);
                put(
                    [centre.x - pw / 2., centre.y - ph / 2., pw, ph],
                    0.7,
                    blink,
                    2,
                );
            }
        }
    }
    alerts.marks = marks;
}
