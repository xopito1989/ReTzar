//! The alerts of Ctrl + Enter: a point of the map a player calls the allies'
//! attention to, blinking on the map and on the minimap, with its own sound.
//!
//! And the attacks on what the player has, on the minimap alone: they are read
//! from the same events that sound the horn (`gameplay::event`, kind 1), so
//! the mark is where the blow fell and never shows what the fog hides. Each
//! place under attack has one mark, which stays while the blows go on and
//! fades out a few seconds after the last one.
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
/// How long the mark of an attack stays after the last blow, how long of that
/// it takes to fade out, in ticks of the game, and the cells between two
/// marks.
const ATTACK_TICKS: u64 = 120;
const FADE_TICKS: u64 = 60;
const ATTACKS_APART: u16 = 12;
/// Seconds between two rings of the mark of an attack.
const PULSE: f32 = 0.9;

/// A place of the player's under attack.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attack {
    pub cell: [u16; 2],
    /// The tick of the last blow.
    pub last: u64,
}
/// Takes the blows of the events into the marks shown at tick `now`.
fn gather(attacks: &mut Vec<Attack>, blows: impl Iterator<Item = ([u16; 2], u64)>, now: u64) {
    // A saved game loaded over this one may be earlier.
    attacks.retain(|a| a.last <= now && now - a.last < ATTACK_TICKS);
    for (cell, tick) in blows {
        if tick > now || now - tick >= ATTACK_TICKS {
            continue;
        }
        let near = (attacks.iter_mut()).find(|a| {
            a.cell[0].abs_diff(cell[0]).max(a.cell[1].abs_diff(cell[1])) <= ATTACKS_APART
        });
        match near {
            Some(a) => a.last = a.last.max(tick),
            None => attacks.push(Attack { cell, last: tick }),
        }
    }
}
/// How much of the mark is left: 1 while it is fought, then down to 0.
fn strength(a: &Attack, now: u64) -> f32 {
    let left = ATTACK_TICKS.saturating_sub(now.saturating_sub(a.last));
    (left as f32 / FADE_TICKS as f32).min(1.)
}

/// The alerts that show, and their marks on the screen.
#[derive(Resource, Default)]
pub struct Alerts {
    shown: Vec<([u16; 2], f32)>,
    attacks: Vec<Attack>,
    generation: u32,
    marks: Vec<Entity>,
}
impl Alerts {
    #[cfg(test)]
    pub fn attacks(&self) -> &[Attack] {
        &self.attacks
    }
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
        alerts.attacks.clear();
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
    let sim = (loaded.scene.as_ref()).and_then(|s| s.mission.simulation.as_ref());
    let tick = sim.map_or(0, |s| s.ticks);
    if let (Some(scene), Some(sim)) = (&loaded.scene, sim) {
        if alerts.generation != loaded.generation {
            alerts.shown.clear();
            alerts.attacks.clear();
            alerts.generation = loaded.generation;
        }
        let player = scene.mission.player();
        let blows = (sim.gameplay.events.iter())
            .filter(|e| e.kind == 1 && (e.owner == player || e.owner == 0))
            .map(|e| (e.cell, e.tick));
        gather(&mut alerts.attacks, blows, tick);
    } else {
        alerts.attacks.clear();
    }
    if alerts.shown.is_empty() && alerts.marks.is_empty() && alerts.attacks.is_empty() {
        return;
    }
    for e in alerts.marks.drain(..) {
        commands.entity(e).despawn();
    }
    let now = time.elapsed_secs();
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
            settings.layout.into(),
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
    if ui.hud.frame().minimap() {
        let map = hud::map_rect(
            layout.size.x as i32,
            layout.size.y as i32,
            settings.layout.into(),
            ui.hud.frame(),
        );
        let side = scene.side as f32;
        let (left, top) = (map.x as f32, map.y as f32);
        let (right, bottom) = (left + map.w as f32, top + map.h as f32);
        let beat = (now % PULSE) / PULSE;
        for a in &alerts.attacks {
            let whole = strength(a, tick);
            let at = [
                left + (a.cell[0] as f32 + 0.5) / side * map.w as f32,
                top + (a.cell[1] as f32 + 0.5) / side * map.h as f32,
            ];
            // [x, y, w, h] in the interface's pixels, kept in the minimap.
            let mut bit = |x0: f32, y0: f32, x1: f32, y1: f32, color: Color| {
                let (x0, y0) = (x0.max(left).round(), y0.max(top).round());
                let (x1, y1) = (x1.min(right).round(), y1.min(bottom).round());
                if x1 <= x0 || y1 <= y0 {
                    return;
                }
                let size = Vec2::new(x1 - x0, y1 - y0);
                let c = layout.place(surface, Vec2::new(x0, y0), size);
                put(
                    [c.x - size.x / 2., c.y - size.y / 2., size.x, size.y],
                    0.72,
                    color,
                    2,
                );
            };
            // A ring that opens and fades, round a red point edged in white.
            let (r, w) = (3. + 10. * beat, 2.);
            let ring = Color::srgba(1., 0.15, 0.05, whole * (1. - beat));
            bit(at[0] - r, at[1] - r, at[0] + r, at[1] - r + w, ring);
            bit(at[0] - r, at[1] + r - w, at[0] + r, at[1] + r, ring);
            bit(at[0] - r, at[1] - r + w, at[0] - r + w, at[1] + r - w, ring);
            bit(at[0] + r - w, at[1] - r + w, at[0] + r, at[1] + r - w, ring);
            let edge = Color::srgba(1., 1., 1., whole);
            bit(at[0] - 3., at[1] - 3., at[0] + 3., at[1] + 3., edge);
            let point = Color::srgba(0.95, 0.05, 0., whole);
            bit(at[0] - 2., at[1] - 2., at[0] + 2., at[1] + 2., point);
        }
    }
    alerts.marks = marks;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_under_attack_has_one_mark_that_fades_after_the_last_blow() {
        let mut marks = Vec::new();
        // Three blows in one fight, and one far away.
        let blows = [([10, 10], 5), ([14, 12], 8), ([60, 60], 9)];
        gather(&mut marks, blows.into_iter(), 10);
        assert_eq!(marks.len(), 2);
        assert_eq!(
            marks[0],
            Attack {
                cell: [10, 10],
                last: 8
            }
        );
        assert_eq!(strength(&marks[0], 10), 1.);
        // The fight goes on: the mark stays where it was.
        gather(&mut marks, [([12, 11], 70)].into_iter(), 70);
        assert_eq!(
            marks[0],
            Attack {
                cell: [10, 10],
                last: 70
            }
        );
        assert_eq!(marks.len(), 2);
        let late = strength(&marks[0], 70 + ATTACK_TICKS - FADE_TICKS / 2);
        assert!((late - 0.5).abs() < 0.01, "{late}");
        gather(&mut marks, std::iter::empty(), 70 + ATTACK_TICKS);
        assert!(marks.is_empty());
        // An earlier game loaded over this one keeps none.
        gather(&mut marks, [([1, 1], 500)].into_iter(), 500);
        gather(&mut marks, std::iter::empty(), 20);
        assert!(marks.is_empty());
    }
}
