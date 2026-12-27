//! The full-window pictures of the high-definition menus: the one shown at
//! the start, before the first menu, and those of the loadings. They have a
//! camera of their own over everything else, like the movies.
use super::*;
use retzar::menu::definitive::{ADVICE, PROGRESS, Stage};

const LAYER: usize = 7;
/// The start: until the picture is whole, until it leaves by itself, and how
/// long it takes to give way to the menu, also when it is skipped.
const INTRO_IN: f32 = 0.8;
const INTRO_STAY: f32 = 4.2;
const INTRO_OUT: f32 = 1.;
const SKIP_OUT: f32 = 0.45;
const LOADING_IN: f32 = 0.2;
const LOADING_OUT: f32 = 0.5;
/// A loading is shown at least this long, not to flash by.
const LOADING_LEAST: Duration = Duration::from_millis(1100);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Intro,
    Loading,
}
struct Show {
    kind: Kind,
    since: Instant,
    /// When it began to leave, and for how long.
    leaving: Option<(Instant, f32)>,
    /// The window its picture was made for.
    stage: Option<Stage>,
    title: String,
    /// The part of the bar that is full.
    progress: f32,
}
#[derive(Resource, Default)]
pub struct Cover {
    /// The picture of the start is still to be shown.
    pub intro: bool,
    show: Option<Show>,
    /// The loadings shown, each with the next picture and advice.
    loadings: usize,
    block_input: bool,
}
impl Cover {
    /// Whether a load that is ready has to wait for its picture.
    pub fn holds(&self, started: Instant) -> bool {
        matches!(&self.show, Some(s) if s.kind == Kind::Loading && s.leaving.is_none())
            && started.elapsed() < LOADING_LEAST
    }
}
/// Whether the menus may take input: no picture of the start is over them.
pub fn open(cover: Res<Cover>) -> bool {
    !cover.block_input
}

#[derive(Component)]
pub(super) struct CoverCamera;
#[derive(Component, Clone, Copy, PartialEq)]
pub(super) enum Part {
    Black,
    Picture,
    Bar,
}

pub fn setup(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        bevy::core_pipeline::tonemapping::Tonemapping::None,
        Camera {
            order: 4,
            is_active: false,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        CoverCamera,
        Msaa::Off,
        CompositingSpace::Srgb,
        RenderLayers::layer(LAYER),
    ));
    for (part, z) in [(Part::Black, 0.), (Part::Picture, 1.), (Part::Bar, 2.)] {
        commands.spawn((
            Sprite::from_color(Color::BLACK, Vec2::ONE),
            Transform::from_xyz(0., 0., z),
            part,
            RenderLayers::layer(LAYER),
        ));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn update(
    mut cover: ResMut<Cover>,
    movie: Res<movie::Movie>,
    game: Res<Game>,
    menu: Res<MenuState>,
    job: Option<Res<LoadJob>>,
    time: Res<Time>,
    window: Single<&Window, With<PrimaryWindow>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut images: ResMut<Assets<Image>>,
    mut cameras: Query<(&mut Camera, &mut Projection), With<CoverCamera>>,
    mut parts: Query<(&Part, &mut Sprite, &mut Transform)>,
) {
    let cover = &mut *cover;
    // The click or key that skips is not the menu's too.
    cover.block_input = cover.intro
        || matches!(&cover.show, Some(s) if s.kind == Kind::Intro && s.leaving.is_none());
    let settings = &menu.settings;
    let Some(hd) = game
        .skin
        .definitive
        .as_ref()
        .filter(|_| !settings.original_menus)
    else {
        cover.intro = false;
        cover.show = None;
        for (mut camera, _) in &mut cameras {
            camera.is_active = false;
        }
        return;
    };
    let start = |kind, title: String| {
        Some(Show {
            kind,
            since: Instant::now(),
            leaving: None,
            stage: None,
            title,
            progress: 0.,
        })
    };
    if let Some(job) = &job {
        if !matches!(&cover.show, Some(s) if s.kind == Kind::Loading && s.leaving.is_none()) {
            cover.show = start(Kind::Loading, job.title.clone());
            if cover.loadings == 0 {
                // Another picture first each time the game is opened.
                cover.loadings = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |t| t.as_secs() as usize % 60);
            }
            cover.loadings += 1;
        }
        cover.intro = false;
    } else if cover.intro && !movie.active() && window.physical_width() > 0 {
        cover.show = start(Kind::Intro, String::new());
        cover.intro = false;
    }
    let Some(show) = &mut cover.show else {
        return;
    };
    let now = show.since.elapsed().as_secs_f32();
    let pressed = window.focused
        && (keys.get_just_pressed().next().is_some() || mouse.get_just_pressed().next().is_some());
    if show.leaving.is_none() {
        show.leaving = match show.kind {
            Kind::Intro if pressed => Some((Instant::now(), SKIP_OUT)),
            Kind::Intro if now > INTRO_STAY => Some((Instant::now(), INTRO_OUT)),
            Kind::Loading if job.is_none() => Some((Instant::now(), LOADING_OUT)),
            _ => None,
        };
    }
    // Slow at both ends.
    let smooth = |x: f32| {
        let x = x.clamp(0., 1.);
        x * x * (3. - 2. * x)
    };
    let appear = smooth(
        now / if show.kind == Kind::Intro {
            INTRO_IN
        } else {
            LOADING_IN
        },
    );
    let stay = show.leaving.map_or(1., |(at, long)| {
        1. - smooth(at.elapsed().as_secs_f32() / long)
    });
    let surface = Surface::of(&window);
    let stage = view::stage(surface);
    let stale = show.stage != Some(stage);
    if stale {
        show.stage = Some(stage);
    }
    let target = if job.is_some() { scene::progress() } else { 1. };
    show.progress += (target - show.progress) * (1. - (-time.delta_secs() * 7.).exp());
    let over = stay <= 0.;
    for (part, mut sprite, mut transform) in &mut parts {
        let alpha = match part {
            // Behind the picture of the start, so that it comes out of the
            // dark and not of the menu.
            Part::Black if show.kind == Kind::Intro => stay,
            Part::Black => 0.,
            Part::Bar if show.kind == Kind::Intro => 0.,
            _ => appear * stay,
        };
        match part {
            Part::Black => {
                sprite.color = Color::BLACK.with_alpha(alpha);
                sprite.custom_size = Some(surface.physical);
            }
            Part::Picture => {
                if over {
                    // The memory of the picture is free again.
                    *sprite = Sprite::from_color(Color::BLACK, Vec2::ONE);
                } else if stale {
                    let b = match show.kind {
                        Kind::Intro => hd.intro(stage),
                        Kind::Loading => {
                            let n = cover.loadings;
                            hd.loading(stage, n, &show.title, ADVICE[n % ADVICE.len()])
                        }
                    };
                    renew_image(&mut images, &mut sprite, ui_image(b, true));
                    sprite.custom_size = Some(surface.physical);
                }
                sprite.color = Color::WHITE.with_alpha(alpha);
            }
            Part::Bar => {
                let (f, [x, y]) = (stage.factor(), stage.origin());
                let size = Vec2::new(
                    PROGRESS.w as f32 * f * show.progress.clamp(0.01, 1.),
                    PROGRESS.h as f32 * f,
                );
                let left = x + PROGRESS.x as f32 * f - surface.physical.x / 2.;
                let top = surface.physical.y / 2. - y - PROGRESS.y as f32 * f;
                sprite.color = Color::srgba_u8(222, 166, 72, (alpha * 255.) as u8);
                sprite.custom_size = Some(size);
                transform.translation.x = left + size.x / 2.;
                transform.translation.y = top - size.y / 2.;
            }
        }
    }
    for (mut camera, mut projection) in &mut cameras {
        camera.is_active = !over;
        if let Projection::Orthographic(p) = &mut *projection {
            p.scale = window.scale_factor();
        }
    }
    if over {
        cover.show = None;
    }
}
