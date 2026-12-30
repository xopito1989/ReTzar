//! The original's own demos on the whole window: the picture its program
//! draws ([`retzar::vintage::theatre`]) with the bar of the time under it.
use super::*;
use bevy::window::CursorOptions;
use retzar::{
    hud::{
        Watch,
        vintage_bar::{self, Bar, Control},
    },
    lang::{fill, t},
    vintage::theatre::{Ask, Phase, State as Play, Theatre},
};
use std::time::Duration;

const LAYER: usize = 9;
const PACES: [f64; 7] = [0.5, 1., 2., 4., 8., 16., 32.];
const NORMAL: usize = 1;
/// The way to the program's own menu, in its picture: a demo is left with
/// the bar.
const MENU: [f32; 2] = [172., 27.];
/// The arrows, by their codes of Windows: they move the view.
const ARROWS: [(KeyCode, u8); 4] = [
    (KeyCode::ArrowLeft, 0x25),
    (KeyCode::ArrowUp, 0x26),
    (KeyCode::ArrowRight, 0x27),
    (KeyCode::ArrowDown, 0x28),
];

struct Run {
    theatre: Theatre,
    pace: usize,
    stopped: bool,
    follow: bool,
    /// The picture's size, and where it is on the window.
    picture: Vec2,
    /// The button is held down in the picture.
    held: bool,
    /// The bar as it was last drawn.
    bar: Option<Bar>,
}
impl Run {
    fn hurry(&self) {
        let pace = if self.stopped { 0. } else { PACES[self.pace] };
        self.theatre.ask(Ask::Pace(pace));
    }
}

#[derive(Resource, Default)]
pub struct Vintage {
    run: Option<Run>,
    block_input: bool,
    cursor_visible: Option<bool>,
}
impl Vintage {
    pub fn active(&self) -> bool {
        self.run.is_some()
    }
    pub fn inactive(&self) -> bool {
        !self.block_input && !self.active()
    }
    /// Shows the demo at `path` with what is beside the data at `source`.
    pub fn open(&mut self, path: &std::path::Path, source: &std::path::Path) -> Result<()> {
        self.run = Some(Run {
            theatre: Theatre::open(path, source)?,
            pace: NORMAL,
            stopped: false,
            follow: false,
            picture: Vec2::ZERO,
            held: false,
            bar: None,
        });
        Ok(())
    }
    #[cfg(test)]
    pub fn state(&self) -> Option<Play> {
        Some(self.run.as_ref()?.theatre.state())
    }
}

#[derive(Component)]
pub struct VintageCamera;
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Part {
    Picture,
    Bar,
}

pub fn setup(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        bevy::core_pipeline::tonemapping::Tonemapping::None,
        Camera {
            order: 5,
            is_active: false,
            clear_color: ClearColorConfig::Custom(Color::BLACK),
            ..default()
        },
        VintageCamera,
        Msaa::Off,
        CompositingSpace::Srgb,
        RenderLayers::layer(LAYER),
    ));
    for part in [Part::Picture, Part::Bar] {
        commands.spawn((
            Sprite::from_color(Color::BLACK, Vec2::ONE),
            Transform::default(),
            part,
            RenderLayers::layer(LAYER),
        ));
    }
}

/// The colours of 5, 6 and 5 bits, in 8 each.
fn picture([width, height]: [u32; 2], pixels: &[u16]) -> Bitmap {
    let mut rgba = Vec::with_capacity(pixels.len() * 4);
    for &p in pixels {
        let (r, g, b) = (p >> 11, p >> 5 & 63, p & 31);
        rgba.extend([
            (r << 3 | r >> 2) as u8,
            (g << 2 | g >> 4) as u8,
            (b << 3 | b >> 2) as u8,
            255,
        ]);
    }
    Bitmap {
        width,
        height,
        rgba,
    }
}

fn describe(run: &Run, play: &Play, width: i32) -> Bar {
    let length = run.theatre.length.max(1);
    let share = |t: u64| (t * 1000 / length).min(1000) as u16;
    let clock = |ms| retzar::replay::clock(Duration::from_millis(ms));
    let loading = play.phase == Phase::Loading;
    let mut note = String::new();
    if let Some(why) = &play.failed {
        let why = why.lines().next().unwrap_or("");
        note = fill("La demo non può continuare: {}", &[&retzar::lang::tr(why)]);
    } else if loading {
        let done = play.loaded / 10;
        note = fill(
            "Caricamento della demo con lo Tzar originale… {}%",
            &[&done],
        );
    } else if let Some(at) = play.strayed {
        note = fill(
            "Da {} la partita non è più quella registrata: la demo è di un'altra versione di Tzar",
            &[&clock(at)],
        );
    } else if run.theatre.demo.cut {
        note = t("Il file della demo è incompleto: si vede fino a dove arriva").into();
    } else if play.phase == Phase::Ended {
        note = t("Fine della demo").into();
    }
    Bar {
        width,
        watch: Watch {
            at: if loading {
                play.loaded
            } else {
                share(play.time)
            },
            clock: clock(play.time),
            length: clock(length),
            stopped: run.stopped,
            seeking: match play.phase {
                Phase::Seeking(t) => Some(share(t)),
                _ => None,
            },
            ..Default::default()
        },
        pace: format!("x{}", PACES[run.pace]),
        follow: run.follow,
        version: match play.version {
            Some(v) => format!("Tzar {}", v.name()),
            None => "Tzar".into(),
        },
        note,
        hover: None,
        down: false,
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update(
    mut vintage: ResMut<Vintage>,
    game: Res<Game>,
    mut menu: ResMut<MenuState>,
    mut images: ResMut<Assets<Image>>,
    window: Single<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    keys: Res<ButtonInput<KeyCode>>,
    typed: Res<input::TypedKeys>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut cameras: Query<(&mut Camera, &mut Projection), With<VintageCamera>>,
    mut parts: Query<(&Part, &mut Sprite, &mut Transform)>,
) {
    let vintage = &mut *vintage;
    let (window, mut cursor) = window.into_inner();
    vintage.block_input = vintage.active();
    let mut leave = false;
    let mut over_picture = false;
    if let Some(run) = &mut vintage.run {
        let play = run.theatre.state();
        let surface = Surface::of(window);
        let factor = (surface.physical.y / 1080.).round().max(1.);
        let width = (surface.physical.x / factor).max(1.) as i32;
        let mut bar = describe(run, &play, width);
        let bar_height = bar.height() as f32 * factor;
        let free = Vec2::new(
            surface.physical.x,
            (surface.physical.y - bar_height).max(1.),
        );
        let scale = if run.picture == Vec2::ZERO {
            1.
        } else {
            (free.x / run.picture.x).min(free.y / run.picture.y)
        };
        let size = run.picture * scale;
        let corner = (free - size) / 2.;
        let at = window.physical_cursor_position();
        // The bar.
        let on_bar = at.map(|p| [p.x / factor, (p.y - free.y) / factor]);
        bar.hover = on_bar.filter(|p| p[1] >= 0.).and_then(|p| bar.at(p));
        bar.down = mouse.pressed(MouseButton::Left);
        let focused = window.focused;
        let clicked = focused && mouse.just_pressed(MouseButton::Left);
        let mut asked = bar.hover.filter(|_| clicked);
        let hit = |c: &str| focused && input::hit(&keys, &typed, c);
        let key = |k| focused && keys.just_pressed(k);
        if key(KeyCode::Escape) {
            asked = Some(Control::Leave);
        } else if key(KeyCode::KeyJ) {
            asked = Some(Control::Skip(-30));
        } else if key(KeyCode::KeyL) {
            asked = Some(Control::Skip(30));
        } else if key(KeyCode::KeyK) || key(KeyCode::Space) {
            asked = Some(Control::Stop);
        } else if key(KeyCode::KeyV) {
            asked = Some(Control::Follow);
        } else if hit("char:+") {
            asked = Some(Control::Faster);
        } else if hit("char:-") {
            asked = Some(Control::Slower);
        }
        let ready = play.phase != Phase::Loading && play.failed.is_none();
        match asked {
            Some(Control::Leave) => leave = true,
            Some(Control::Skip(n)) if ready => {
                // From where it is going, if it is on the way.
                let from = match play.phase {
                    Phase::Seeking(t) => t,
                    _ => play.time,
                };
                let to = from.saturating_add_signed(n as i64 * 1000);
                run.theatre.ask(Ask::Seek(to.min(run.theatre.length)));
            }
            Some(Control::To(share)) if ready => {
                let to = run.theatre.length * share as u64 / 1000;
                run.theatre.ask(Ask::Seek(to));
            }
            Some(Control::Stop) => {
                run.stopped = !run.stopped;
                run.hurry();
            }
            Some(Control::Faster) => {
                run.pace = (run.pace + 1).min(PACES.len() - 1);
                run.stopped = false;
                run.hurry();
            }
            Some(Control::Slower) => {
                run.pace = run.pace.saturating_sub(1);
                run.stopped = false;
                run.hurry();
            }
            Some(Control::Follow) => {
                run.follow = !run.follow;
                run.theatre.ask(Ask::Follow(run.follow));
            }
            _ => {}
        }
        // The picture: the pointer, its left button and the arrows are the
        // program's too, to look around.
        if ready && let Some(p) = at.filter(|p| p.y < free.y) {
            let to = ((p - corner) / scale).clamp(Vec2::ZERO, run.picture - 1.);
            over_picture = true;
            run.theatre.ask(Ask::Point([to.x as i32, to.y as i32]));
            let menu = to.x < MENU[0] && to.y < MENU[1];
            if clicked && !menu {
                run.held = true;
                run.theatre.ask(Ask::Click(true));
            }
        }
        if run.held && !(focused && mouse.pressed(MouseButton::Left)) {
            run.held = false;
            run.theatre.ask(Ask::Click(false));
        }
        for (key, code) in ARROWS {
            if key_changed(&keys, key) {
                run.theatre.ask(Ask::Key(code, keys.pressed(key)));
            }
        }
        // What is new on screen.
        let fresh = run.theatre.picture();
        if let Some((size, _)) = &fresh {
            run.picture = UVec2::from(*size).as_vec2();
        }
        let redraw = run.bar.as_ref() != Some(&bar);
        for (part, mut sprite, mut place) in &mut parts {
            // From the window's corner to the camera's middle.
            let centre = |corner: Vec2, size: Vec2| {
                let p = corner + size / 2. - surface.physical / 2.;
                Vec3::new(p.x, -p.y, 0.)
            };
            match part {
                Part::Picture => {
                    if let Some((size, pixels)) = &fresh {
                        let mut image = rgba_image(picture(*size, pixels));
                        image.sampler = ImageSampler::linear();
                        sprite.color = Color::WHITE;
                        renew_image(&mut images, &mut sprite, image);
                    }
                    sprite.custom_size = Some(size.max(Vec2::ONE));
                    place.translation = centre(corner, size);
                }
                Part::Bar => {
                    if redraw {
                        let mut image = rgba_image(vintage_bar::draw(&game.classic, &bar));
                        image.sampler = ImageSampler::nearest();
                        sprite.color = Color::WHITE;
                        renew_image(&mut images, &mut sprite, image);
                    }
                    let size = Vec2::new(width as f32 * factor, bar_height);
                    sprite.custom_size = Some(size);
                    place.translation = centre(Vec2::new(0., free.y), size);
                }
            }
        }
        if redraw {
            run.bar = Some(bar);
        }
    }
    if leave {
        vintage.run = None;
        for (part, mut sprite, _) in &mut parts {
            if *part == Part::Picture {
                // Not the last picture of this one before the next.
                sprite.color = Color::BLACK;
            }
        }
        menu.dirty = true;
    }
    // The program draws a pointer of its own.
    if over_picture && vintage.active() {
        vintage.cursor_visible.get_or_insert(cursor.visible);
        cursor.visible = false;
    } else if let Some(saved) = vintage.cursor_visible.take() {
        cursor.visible = saved;
    }
    for (mut camera, mut projection) in &mut cameras {
        camera.is_active = vintage.active();
        if let Projection::Orthographic(p) = &mut *projection {
            p.scale = window.scale_factor();
        }
    }
}
fn key_changed(keys: &ButtonInput<KeyCode>, key: KeyCode) -> bool {
    keys.just_pressed(key) || keys.just_released(key)
}
