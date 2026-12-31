//! The interface over a game, in square pieces. Its picture is as large as
//! the screen and is drawn several times a second, while what changes of it
//! is a number or a bar: sending the whole to the graphics card each time
//! made the game miss a frame. Only the pieces that changed are sent, and
//! those the map shows through are not drawn at all.
use super::{renew_image, ui_image};
use bevy::{asset::RenderAssetUsages, camera::visibility::RenderLayers, prelude::*};
use retzar::bitmap::Bitmap;

/// Side of a piece, in pixels of the interface.
const SIDE: u32 = 128;

#[derive(Default)]
pub struct Tiles {
    /// The picture on the screen, and whether its pixels are sharp.
    shown: Option<(Bitmap, bool)>,
    /// The pieces by rows, and whether each shows something.
    pieces: Vec<(Entity, bool)>,
}

/// The piece at `x`, `y` with a border of one pixel of its neighbours, so
/// that a scaled interface shows no seams.
fn cut(b: &Bitmap, x: u32, y: u32) -> Bitmap {
    let (w, h) = (SIDE.min(b.width - x), SIDE.min(b.height - y));
    let mut rgba = Vec::with_capacity(((w + 2) * (h + 2) * 4) as usize);
    for row in 0..h + 2 {
        let v = (y + row).saturating_sub(1).min(b.height - 1);
        let at = |u: u32| ((v * b.width + u) * 4) as usize;
        rgba.extend_from_slice(&b.rgba[at(x.saturating_sub(1))..][..4]);
        rgba.extend_from_slice(&b.rgba[at(x)..at(x) + w as usize * 4]);
        rgba.extend_from_slice(&b.rgba[at((x + w).min(b.width - 1))..][..4]);
    }
    Bitmap {
        width: w + 2,
        height: h + 2,
        rgba,
    }
}

/// The rows of the piece at `x`, `y` with its border.
fn rows(b: &Bitmap, x: u32, y: u32) -> impl Iterator<Item = &[u8]> {
    let (l, r) = (x.saturating_sub(1), (x + SIDE + 1).min(b.width));
    let (t, f) = (y.saturating_sub(1), (y + SIDE + 1).min(b.height));
    (t..f).map(move |v| {
        let at = |u: u32| ((v * b.width + u) * 4) as usize;
        &b.rgba[at(l)..at(r)]
    })
}

impl Tiles {
    /// Shows `new`, as pieces laid over `parent`; how many were sent.
    pub fn show(
        &mut self,
        commands: &mut Commands,
        images: &mut Assets<Image>,
        items: &mut Query<(&mut Visibility, &mut Transform, &mut Sprite), Without<Camera>>,
        parent: Entity,
        new: Bitmap,
        crisp: bool,
    ) -> usize {
        let old = self.shown.take().filter(|(old, sharp)| {
            (old.width, old.height, *sharp) == (new.width, new.height, crisp)
        });
        let old = old.map(|(old, _)| old);
        if old.is_none() {
            for (e, _) in self.pieces.drain(..) {
                if let Ok((_, _, sprite)) = items.get(e) {
                    images.remove(sprite.image.id());
                }
                commands.entity(e).despawn();
            }
        }
        let (mut k, mut sent) = (0, 0);
        for y in (0..new.height).step_by(SIDE as usize) {
            for x in (0..new.width).step_by(SIDE as usize) {
                let piece = k;
                k += 1;
                if old
                    .as_ref()
                    .is_some_and(|old| rows(old, x, y).eq(rows(&new, x, y)))
                {
                    continue;
                }
                let seen = rows(&new, x, y).any(|row| row.chunks_exact(4).any(|p| p[3] != 0));
                let picture = |images: &mut Assets<Image>, sprite: &mut Sprite| {
                    let mut image = ui_image(cut(&new, x, y), crisp);
                    image.asset_usage = RenderAssetUsages::RENDER_WORLD;
                    renew_image(images, sprite, image);
                };
                let shown = if seen {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                sent += usize::from(seen);
                if let Some((e, was)) = self.pieces.get_mut(piece) {
                    if let Ok((mut v, _, mut sprite)) = items.get_mut(*e) {
                        if seen {
                            picture(images, &mut sprite);
                        }
                        v.set_if_neq(shown);
                        *was = seen;
                        continue;
                    }
                }
                let (w, h) = (SIDE.min(new.width - x) as f32, SIDE.min(new.height - y) as f32);
                let mut sprite = Sprite {
                    rect: Some(Rect::new(1., 1., 1. + w, 1. + h)),
                    ..default()
                };
                if seen {
                    picture(images, &mut sprite);
                }
                let at = Vec2::new(
                    x as f32 + w / 2. - new.width as f32 / 2.,
                    new.height as f32 / 2. - y as f32 - h / 2.,
                );
                let e = commands
                    .spawn((
                        sprite,
                        shown,
                        Transform::from_translation(at.extend(0.)),
                        RenderLayers::layer(2),
                        ChildOf(parent),
                    ))
                    .id();
                self.pieces.push((e, seen));
            }
        }
        self.shown = Some((new, crisp));
        sent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_takes_a_border_of_its_neighbours() {
        let (w, h) = (300u32, 140u32);
        let rgba = (0..w * h).flat_map(|i| i.to_le_bytes()).collect();
        let b = Bitmap {
            width: w,
            height: h,
            rgba,
        };
        let at = |c: &Bitmap, x: u32, y: u32| {
            let i = ((y * c.width + x) * 4) as usize;
            u32::from_le_bytes(c.rgba[i..i + 4].try_into().unwrap())
        };
        let c = cut(&b, 128, 0);
        assert_eq!((c.width, c.height), (130, 130));
        assert_eq!(at(&c, 0, 1), 127);
        assert_eq!(at(&c, 1, 1), 128);
        assert_eq!(at(&c, 129, 1), 256);
        // The edge of the picture repeats itself.
        assert_eq!(at(&c, 1, 0), 128);
        assert_eq!(at(&c, 1, 129), 128 * w + 128);
        let last = cut(&b, 256, 128);
        assert_eq!((last.width, last.height), (46, 14));
        assert_eq!(at(&last, 45, 13), w * h - 1);
        // A change beside a piece is a change of its border.
        let mut other = b.clone();
        other.rgba[(127 * 4) as usize] ^= 1;
        assert!(!rows(&b, 128, 0).eq(rows(&other, 128, 0)));
        assert!(rows(&b, 256, 0).eq(rows(&other, 256, 0)));
    }
}
