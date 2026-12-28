//! The cells of the map, shown by the cheat «grid»: their edges over the
//! ground, under every object and the fog, drawn with plain coloured sprites.
use bevy::{camera::visibility::RenderLayers, prelude::*};

/// Above the terrain and the ground pictures (1 and 2), below the shadows
/// of flyers (3) and every object (from 10).
const DEPTH: f32 = 2.5;

/// The alpha of a line.
const TONE: f32 = 0.18;

/// The cells of the map on screen: left, top, right and bottom, the last
/// two not included.
pub type Area = [i32; 4];

/// The sprites of the grid; those a frame does not need go.
#[derive(Default)]
pub struct Grid {
    sprites: Vec<Entity>,
    /// What they show.
    drawn: Option<(Area, f32)>,
}
impl Grid {
    pub fn clear(&mut self, world: &mut World) {
        for e in self.sprites.drain(..) {
            world.despawn(e);
        }
        self.drawn = None;
    }
    /// Shows the grid over `area`, with lines `width` map pixels wide.
    pub fn show(&mut self, world: &mut World, area: Area, width: f32) {
        let state = (area, width);
        if self.drawn.as_ref() == Some(&state) {
            return;
        }
        let parts = parts(area, width);
        for e in self.sprites.drain(parts.len().min(self.sprites.len())..) {
            world.despawn(e);
        }
        for (k, (center, size, color)) in parts.into_iter().enumerate() {
            let look = (
                Sprite::from_color(color, size),
                Transform::from_translation(center.extend(DEPTH)),
            );
            match self.sprites.get(k) {
                Some(&e) => {
                    world.entity_mut(e).insert(look);
                }
                None => {
                    let e = world.spawn((look, RenderLayers::layer(1))).id();
                    self.sprites.push(e);
                }
            }
        }
        self.drawn = Some(state);
    }
}

/// Centre, size and colour of every line.
fn parts(area: Area, width: f32) -> Vec<(Vec2, Vec2, Color)> {
    let [x0, y0, x1, y1] = area;
    let (across, down) = (x1 - x0, y1 - y0);
    if across <= 0 || down <= 0 {
        return Vec::new();
    }
    // From corner to corner in map pixels, y down.
    let part = |left: f32, top: f32, right: f32, bottom: f32, color: Color| {
        (
            Vec2::new((left + right) / 2., -(top + bottom) / 2.),
            Vec2::new(right - left, bottom - top),
            color,
        )
    };
    let edge = |n: i32| n as f32 * 32.;
    let dark = Color::srgba(0., 0., 0., TONE);
    let mut all = Vec::new();
    let half = width / 2.;
    for x in x0..=x1 {
        all.push(part(
            edge(x) - half,
            edge(y0),
            edge(x) + half,
            edge(y1),
            dark,
        ));
    }
    for y in y0..=y1 {
        all.push(part(
            edge(x0),
            edge(y) - half,
            edge(x1),
            edge(y) + half,
            dark,
        ));
    }
    all
}

/// Line width in map pixels: one, never under one pixel of the screen.
pub fn line_width(magnification: f32) -> f32 {
    magnification.round().max(1.) / magnification
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grid_covers_its_area() {
        let all = parts([4, 2, 7, 4], 1.);
        // Four upright lines and three level ones.
        assert_eq!(all.len(), 4 + 3);
        assert_eq!(all[0].0, Vec2::new(4. * 32., -3. * 32.));
        assert!(parts([4, 2, 4, 4], 1.).is_empty());
    }
    #[test]
    fn a_grid_shown_again_leaves_no_sprite_behind() {
        let mut world = World::new();
        let mut grid = Grid::default();
        let count = |w: &mut World| w.query::<&Sprite>().iter(w).count();
        grid.show(&mut world, [0, 0, 8, 8], 1.);
        assert_eq!(count(&mut world), 9 + 9);
        grid.show(&mut world, [0, 0, 2, 2], 1.);
        assert_eq!(count(&mut world), 6);
        grid.show(&mut world, [0, 0, 4, 4], 1.);
        assert_eq!(count(&mut world), 10);
        grid.clear(&mut world);
        assert_eq!(count(&mut world), 0);
    }
}
