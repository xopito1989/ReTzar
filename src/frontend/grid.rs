//! Placement grid, an addition of this version that the player can turn off
//! (Opzioni → ALTRO, with three strengths): while a building is being placed
//! the cell edges show over the ground, under every object and the fog, and
//! the cells the building cannot cover are red (`gameplay::refused_cells`).
//!
//! It is drawn with plain coloured sprites, as the preview of the building
//! is: placing a building asks the graphics card for nothing that the map
//! has not already used, neither a shader of its own nor a texture that
//! changes while the game runs.
use bevy::{camera::visibility::RenderLayers, prelude::*};

/// Above the terrain and the ground pictures (1 and 2), below the shadows
/// of flyers (3) and every object (from 10).
const DEPTH: f32 = 2.5;

/// Each strength of the settings: the alpha of a line and of a cell the
/// building cannot cover.
const TONES: [[f32; 2]; 3] = [[0.18, 0.14], [0.3, 0.2], [0.42, 0.28]];

/// The cells of the map on screen: left, top, right and bottom, the last
/// two not included.
pub type Area = [i32; 4];

/// The sprites of the grid; those a frame does not need go.
#[derive(Default)]
pub struct Grid {
    sprites: Vec<Entity>,
    /// What they show.
    drawn: Option<(Area, f32, usize, Vec<bool>)>,
}
impl Grid {
    pub fn clear(&mut self, world: &mut World) {
        for e in self.sprites.drain(..) {
            world.despawn(e);
        }
        self.drawn = None;
    }
    /// Shows the grid over `area`, whose cells are `refused` row by row,
    /// with lines `width` map pixels wide and a strength of the settings.
    pub fn show(
        &mut self,
        world: &mut World,
        area: Area,
        width: f32,
        strength: usize,
        refused: Vec<bool>,
    ) {
        let state = (area, width, strength, refused);
        if self.drawn.as_ref() == Some(&state) {
            return;
        }
        let parts = parts(area, width, strength, &state.3);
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
    /// The area shown and its refused cells.
    #[cfg(test)]
    pub fn shown(&self) -> Option<(Area, &[bool])> {
        self.drawn.as_ref().map(|d| (d.0, d.3.as_slice()))
    }
}

/// Centre, size and colour of every line and of every run of refused cells.
fn parts(area: Area, width: f32, strength: usize, refused: &[bool]) -> Vec<(Vec2, Vec2, Color)> {
    let [x0, y0, x1, y1] = area;
    let (across, down) = (x1 - x0, y1 - y0);
    if across <= 0 || down <= 0 {
        return Vec::new();
    }
    let [line, fill] = TONES[strength % TONES.len()];
    // From corner to corner in map pixels, y down.
    let part = |left: f32, top: f32, right: f32, bottom: f32, color: Color| {
        (
            Vec2::new((left + right) / 2., -(top + bottom) / 2.),
            Vec2::new(right - left, bottom - top),
            color,
        )
    };
    let edge = |n: i32| n as f32 * 32.;
    let (dark, red) = (
        Color::srgba(0., 0., 0., line),
        Color::srgba(0.95, 0.12, 0.08, fill),
    );
    let mut all = Vec::new();
    for (y, row) in refused.chunks(across as usize).enumerate() {
        let y = y0 + y as i32;
        let mut x = 0;
        for run in row.chunk_by(|a, b| a == b) {
            if run[0] {
                let (from, to) = (x0 + x, x0 + x + run.len() as i32);
                all.push(part(edge(from), edge(y), edge(to), edge(y + 1), red));
            }
            x += run.len() as i32;
        }
    }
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
    fn the_grid_covers_its_area_and_joins_the_refused_cells_of_a_row() {
        let refused = [false, true, true, true, false, true];
        let all = parts([4, 2, 7, 4], 1., 0, &refused);
        // Three runs of cells, four upright lines and three level ones.
        assert_eq!(all.len(), 3 + 4 + 3);
        assert_eq!(all[0].0, Vec2::new(6. * 32., -2.5 * 32.));
        assert_eq!(all[0].1, Vec2::new(64., 32.));
        assert_eq!(all[2].0, Vec2::new(6.5 * 32., -3.5 * 32.));
        assert_eq!(all[3].0, Vec2::new(4. * 32., -3. * 32.));
        assert!(parts([4, 2, 4, 4], 1., 0, &[]).is_empty());
    }
    #[test]
    fn a_grid_shown_again_leaves_no_sprite_behind() {
        let mut world = World::new();
        let mut grid = Grid::default();
        let count = |w: &mut World| w.query::<&Sprite>().iter(w).count();
        grid.show(&mut world, [0, 0, 8, 8], 1., 1, vec![true; 64]);
        assert_eq!(count(&mut world), 8 + 9 + 9);
        grid.show(&mut world, [0, 0, 2, 2], 1., 1, vec![false; 4]);
        assert_eq!(count(&mut world), 6);
        grid.show(&mut world, [0, 0, 4, 4], 1., 1, vec![false; 16]);
        assert_eq!(count(&mut world), 10);
        grid.clear(&mut world);
        assert_eq!(count(&mut world), 0);
    }
}
