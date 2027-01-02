//! Drawing for the high-definition menus: pictures and texts at the size of
//! the screen's own pixels, from positions given on a 1920×1080 page.
use super::super::{Rect, r};
use crate::bitmap::Bitmap;
use ab_glyph::{Font, FontRef, GlyphId, ScaleFont};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};

/// The page the screens are laid out on.
pub const PAGE: [i32; 2] = [1920, 1080];

/// The window in physical pixels, and where the page lies in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    pub width: u32,
    pub height: u32,
}
impl Stage {
    /// Physical pixels to one of the page: the page keeps its shape.
    pub fn factor(self) -> f32 {
        (self.width as f32 / PAGE[0] as f32)
            .min(self.height as f32 / PAGE[1] as f32)
            .max(0.05)
    }
    /// The page's top-left corner, on a whole pixel.
    pub fn origin(self) -> [f32; 2] {
        let f = self.factor();
        [
            ((self.width as f32 - PAGE[0] as f32 * f) / 2.).round(),
            ((self.height as f32 - PAGE[1] as f32 * f) / 2.).round(),
        ]
    }
    /// The same two for a page over a game, a smaller one. A small window
    /// takes less from it: its texts have to be read.
    pub fn over(self) -> (f32, [f32; 2]) {
        let whole = self.factor();
        let f = (whole * 0.8).max(whole.min(0.7));
        let [w, h] = PAGE.map(|v| v as f32 * f);
        let at = [self.width as f32 - w, self.height as f32 - h];
        (f, at.map(|v| (v / 2.).round()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    /// Titles and buttons.
    Head,
    /// Lists, labels and texts.
    Body,
    /// The letters of the windows of a game, those of the original's Arial.
    Sans,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    /// The gold of the logo, light above and dark below.
    Gold,
    /// The same under the pointer.
    Bright,
    Flat([u8; 3]),
    /// From one colour above to another below.
    Fade([u8; 3], [u8; 3]),
}
pub const TEXT: Ink = Ink::Flat([222, 196, 142]);
pub const SOFT: Ink = Ink::Flat([184, 163, 122]);
pub const LIGHT: Ink = Ink::Flat([255, 244, 216]);
pub const FAINT: Ink = Ink::Flat([112, 102, 84]);
pub const RED: Ink = Ink::Flat([236, 92, 70]);
pub const GREEN: Ink = Ink::Flat([112, 214, 96]);
const RIM: [u8; 3] = [150, 112, 56];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Centre,
    Right,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Light {
    Plain,
    Lit,
    Down,
    Dim,
}

/// The fonts of the program: Alegreya for the titles, Alegreya Sans for the
/// rest, Liberation Sans for the windows of a game, and DejaVu Sans for the
/// characters none of them has.
fn fonts() -> &'static [FontRef<'static>; 4] {
    static FONTS: OnceLock<[FontRef<'static>; 4]> = OnceLock::new();
    FONTS.get_or_init(|| {
        [
            include_bytes!("../../../assets/fonts/Alegreya-Bold.ttf").as_slice(),
            include_bytes!("../../../assets/fonts/AlegreyaSans-Medium.ttf").as_slice(),
            include_bytes!("../../../assets/fonts/ReTzarSans-Bold.ttf").as_slice(),
            include_bytes!("../../../assets/fonts/DejaVuSans-subset.ttf").as_slice(),
        ]
        .map(|b| FontRef::try_from_slice(b).expect("the program's own font"))
    })
}
/// The font for what the others lack.
const SPARE: usize = 3;
/// The font that has `c`, and its glyph there.
fn glyph(face: Type, c: char) -> (usize, GlyphId) {
    let own = face as usize;
    let id = fonts()[own].glyph_id(c);
    if id.0 != 0 || c == ' ' {
        return (own, id);
    }
    (SPARE, fonts()[SPARE].glyph_id(c))
}
/// The scale at which a font's em is `size` pixels.
fn em(font: usize, size: f32) -> f32 {
    let f = &fonts()[font];
    let size = if font == SPARE { size * 0.86 } else { size };
    size * f.height_unscaled() / f.units_per_em().unwrap_or(1000.)
}
/// A label alone in the gold letters of the titles, in the middle of a clear
/// picture; `tall` is the height of its button in the picture's pixels.
pub fn title(text: &str, [width, height]: [u32; 2], tall: f32) -> Bitmap {
    static CACHE: OnceLock<Cache> = OnceLock::new();
    let out = Bitmap {
        width,
        height,
        rgba: vec![0; (width * height * 4) as usize],
    };
    let mut p = Painter::onto(out, 1., [0.; 2], CACHE.get_or_init(Cache::default));
    let a = Rect {
        x: 0,
        y: 0,
        w: width as i32,
        h: height as i32,
    };
    p.text(Type::Head, tall * TITLED, text, a, Ink::Gold, Align::Centre);
    p.out
}
/// The letters of such a label to the height of its button.
const TITLED: f32 = 0.8;
pub fn measure(face: Type, size: f32, text: &str) -> f32 {
    let mut x = 0.;
    let mut last = None;
    for c in text.chars() {
        let (font, id) = glyph(face, c);
        let scaled = fonts()[font].as_scaled(em(font, size));
        if let Some((f, p)) = last
            && f == font
        {
            x += scaled.kern(p, id);
        }
        x += scaled.h_advance(id);
        last = Some((font, id));
    }
    x
}
/// `text` in lines of at most `width`, in the language of the moment.
pub fn wrap(face: Type, size: f32, text: &str, width: f32) -> Vec<String> {
    let text = crate::lang::tr(text);
    let space = measure(face, size, " ");
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let (mut line, mut used) = (String::new(), 0.);
        for word in paragraph.split([' ', '\t']).filter(|w| !w.is_empty()) {
            let w = measure(face, size, word);
            if !line.is_empty() && used + space + w > width {
                lines.push(std::mem::take(&mut line));
                used = 0.;
            }
            if !line.is_empty() {
                line.push(' ');
                used += space;
            }
            line.push_str(word);
            used += w;
        }
        lines.push(line);
    }
    lines
}

/// `b` at another size, each pixel the weighted mean of those it covers.
pub fn resize(b: &Bitmap, width: u32, height: u32) -> Bitmap {
    let (width, height) = (width.max(1), height.max(1));
    if (b.width, b.height) == (width, height) {
        return b.clone();
    }
    // For each target pixel, the first source pixel and the weights.
    let weights = |from: u32, to: u32| -> Vec<(usize, Vec<f32>)> {
        let ratio = from as f32 / to as f32;
        let reach = ratio.max(1.);
        (0..to)
            .map(|i| {
                let centre = (i as f32 + 0.5) * ratio - 0.5;
                let first = (centre - reach).ceil().max(0.) as usize;
                let last = ((centre + reach).floor() as usize).min(from as usize - 1);
                let first = first.min(last);
                let mut w: Vec<f32> = (first..=last)
                    .map(|k| (1. - (k as f32 - centre).abs() / reach).max(0.))
                    .collect();
                let sum: f32 = w.iter().sum();
                if sum > 0. {
                    w.iter_mut().for_each(|v| *v /= sum);
                } else {
                    w[0] = 1.;
                }
                (first, w)
            })
            .collect()
    };
    let columns = weights(b.width, width);
    let rows = weights(b.height, height);
    let row_len = width as usize * 4;
    // The rows of the source already narrowed, their colours by their alpha.
    let mut narrow = vec![0f32; row_len * b.height as usize];
    for (y, out) in narrow.chunks_exact_mut(row_len).enumerate() {
        let source = &b.rgba[y * b.width as usize * 4..(y + 1) * b.width as usize * 4];
        for (out, (first, w)) in out.chunks_exact_mut(4).zip(&columns) {
            for (p, w) in source[first * 4..].chunks_exact(4).zip(w) {
                let a = p[3] as f32 * w;
                for k in 0..3 {
                    out[k] += p[k] as f32 * a / 255.;
                }
                out[3] += a;
            }
        }
    }
    let mut rgba = vec![0u8; row_len * height as usize];
    let mut line = vec![0f32; row_len];
    for (out, (first, w)) in rgba.chunks_exact_mut(row_len).zip(&rows) {
        line.fill(0.);
        for (k, w) in w.iter().enumerate() {
            let from = &narrow[(first + k) * row_len..(first + k + 1) * row_len];
            for (l, v) in line.iter_mut().zip(from) {
                *l += v * w;
            }
        }
        for (o, l) in out.chunks_exact_mut(4).zip(line.chunks_exact(4)) {
            if l[3] > 0.2 {
                for k in 0..3 {
                    o[k] = (l[k] * 255. / l[3] + 0.5) as u8;
                }
                o[3] = (l[3] + 0.5) as u8;
            }
        }
    }
    Bitmap {
        width,
        height,
        rgba,
    }
}
/// A page's picture whole in its place. Where the window has another shape,
/// its colours go on, blurred and dark, to the edges.
pub fn framed(b: &Bitmap, stage: Stage) -> Bitmap {
    let (f, [ox, oy]) = (stage.factor(), stage.origin());
    let width = ((PAGE[0] as f32 * f).round() as u32).min(stage.width);
    let height = ((PAGE[1] as f32 * f).round() as u32).min(stage.height);
    let page = resize(b, width, height);
    if (width, height) == (stage.width, stage.height) {
        return page;
    }
    let mut out = cover(&resize(b, 16, 9), stage.width, stage.height);
    for v in &mut out.rgba {
        *v = (*v as u32 * 2 / 5) as u8;
    }
    // The page fades into them on the sides where they are seen.
    let fade = (PAGE[1] as f32 * f * 0.05).max(1.);
    let near = |i: u32, length: u32, margin: bool| {
        if margin {
            ((i.min(length - 1 - i) as f32 + 0.5) / fade).min(1.)
        } else {
            1.
        }
    };
    let row = width as usize * 4;
    for y in 0..height {
        let v = near(y, height, height < stage.height);
        let at = ((oy as usize + y as usize) * stage.width as usize + ox as usize) * 4;
        let source = &page.rgba[y as usize * row..][..row];
        let target = &mut out.rgba[at..at + row];
        for x in 0..width {
            let a = v * near(x, width, width < stage.width);
            for k in x as usize * 4..x as usize * 4 + 3 {
                target[k] =
                    (target[k] as f32 + (source[k] as f32 - target[k] as f32) * a).round() as u8;
            }
        }
    }
    for p in out.rgba.chunks_exact_mut(4) {
        p[3] = 255;
    }
    out
}
/// `b` over the whole of a window, cut where its shape differs.
pub fn cover(b: &Bitmap, width: u32, height: u32) -> Bitmap {
    let f = (width as f32 / b.width as f32).max(height as f32 / b.height as f32);
    let w = ((width as f32 / f).round() as u32).clamp(1, b.width);
    let h = ((height as f32 / f).round() as u32).clamp(1, b.height);
    let cut = b.crop((b.width - w) / 2, (b.height - h) / 2, w, h);
    resize(cut.as_ref().unwrap_or(b), width, height)
}

/// How much a point covers once `a` of 256 has been laid over it.
fn covered(alpha: u8, a: u32) -> u8 {
    255 - ((255 - alpha as u32) * (256 - a) >> 8) as u8
}

struct Shape {
    x: i32,
    y: i32,
    width: usize,
    cover: Vec<u8>,
}
type ShapeKey = (usize, u16, u32, u8);
type SpriteKey = (String, u32, u32, Light);
/// Glyphs and pictures at the sizes already asked for.
#[derive(Default)]
pub struct Cache {
    shapes: Mutex<HashMap<ShapeKey, Option<Arc<Shape>>>>,
    sprites: Mutex<HashMap<SpriteKey, Arc<Bitmap>>>,
}
impl Cache {
    fn shape(&self, font: usize, id: GlyphId, size: f32, part: u8) -> Option<Arc<Shape>> {
        let mut shapes = self.shapes.lock().unwrap();
        if shapes.len() > 6000 {
            shapes.clear();
        }
        shapes
            .entry((font, id.0, (size * 16.) as u32, part))
            .or_insert_with(|| {
                let at = ab_glyph::point(part as f32 / 4., 0.);
                let outline =
                    fonts()[font].outline_glyph(id.with_scale_and_position(em(font, size), at))?;
                let b = outline.px_bounds();
                let (width, height) = (b.width() as usize, b.height() as usize);
                let mut cover = vec![0; width * height];
                outline.draw(|x, y, c| {
                    if let Some(p) = cover.get_mut(y as usize * width + x as usize) {
                        *p = (c.min(1.) * 255.) as u8;
                    }
                });
                Some(Arc::new(Shape {
                    x: b.min.x as i32,
                    y: b.min.y as i32,
                    width,
                    cover,
                }))
            })
            .clone()
    }
    /// The picture `name` at a size and in a light, made by `make` once.
    pub fn sprite(
        &self,
        name: &str,
        [w, h]: [u32; 2],
        light: Light,
        make: impl FnOnce() -> Bitmap,
    ) -> Arc<Bitmap> {
        let key = (name.to_owned(), w, h, light);
        if let Some(b) = self.sprites.lock().unwrap().get(&key) {
            return b.clone();
        }
        let mut b = make();
        if light != Light::Plain {
            for p in b.rgba.chunks_exact_mut(4) {
                let grey = (p[0] as u32 * 3 + p[1] as u32 * 5 + p[2] as u32) / 9;
                for v in &mut p[..3] {
                    *v = match light {
                        Light::Lit => (*v as u32 * 27 / 20 + 6).min(255) as u8,
                        Light::Down => (*v as u32 * 7 / 10) as u8,
                        _ => ((*v as u32 + grey * 3) / 9) as u8,
                    };
                }
            }
        }
        let b = Arc::new(b);
        let mut sprites = self.sprites.lock().unwrap();
        // Another window size leaves the old ones behind.
        if sprites.len() > 300 {
            sprites.clear();
        }
        sprites.insert(key, b.clone());
        b
    }
}

pub struct Painter<'a> {
    pub out: Bitmap,
    cache: &'a Cache,
    f: f32,
    origin: [f32; 2],
}
impl<'a> Painter<'a> {
    pub fn new(out: Bitmap, stage: Stage, cache: &'a Cache) -> Self {
        Self {
            out,
            cache,
            f: stage.factor(),
            origin: stage.origin(),
        }
    }
    /// On a picture of its own, where a point of the drawing lies `f` times
    /// as far from `origin`.
    pub fn onto(out: Bitmap, f: f32, origin: [f32; 2], cache: &'a Cache) -> Self {
        Self {
            out,
            cache,
            f,
            origin,
        }
    }
    /// A page over a game, clear where nothing is drawn.
    pub fn over(stage: Stage, cache: &'a Cache) -> Self {
        let (f, origin) = stage.over();
        let out = Bitmap {
            width: stage.width,
            height: stage.height,
            rgba: vec![0; (stage.width * stage.height * 4) as usize],
        };
        Self {
            out,
            cache,
            f,
            origin,
        }
    }
    /// The pixels of a place of the page: left, top, right, bottom.
    fn area(&self, a: Rect) -> [i32; 4] {
        let x = |v: i32| (self.origin[0] + v as f32 * self.f).round() as i32;
        let y = |v: i32| (self.origin[1] + v as f32 * self.f).round() as i32;
        [x(a.x), y(a.y), x(a.x + a.w), y(a.y + a.h)]
    }
    fn size(&self, a: Rect) -> [u32; 2] {
        let [x0, y0, x1, y1] = self.area(a);
        [(x1 - x0).max(1) as u32, (y1 - y0).max(1) as u32]
    }
    fn tint([x0, y0, x1, y1]: [i32; 4], out: &mut Bitmap, c: [u8; 3], alpha: f32) {
        let (w, h) = (out.width as i32, out.height as i32);
        let (x0, x1) = (x0.clamp(0, w) as usize, x1.clamp(0, w) as usize);
        let a = (alpha.clamp(0., 1.) * 256.) as u32;
        for y in y0.clamp(0, h)..y1.clamp(0, h) {
            let row = y as usize * w as usize;
            for p in out.rgba[(row + x0) * 4..(row + x1.max(x0)) * 4].chunks_exact_mut(4) {
                for k in 0..3 {
                    p[k] = ((p[k] as u32 * (256 - a) + c[k] as u32 * a) >> 8) as u8;
                }
                p[3] = covered(p[3], a);
            }
        }
    }
    pub fn fill(&mut self, a: Rect, c: [u8; 3], alpha: f32) {
        Self::tint(self.area(a), &mut self.out, c, alpha);
    }
    /// The whole window darkened.
    pub fn veil(&mut self, alpha: f32) {
        let all = [0, 0, self.out.width as i32, self.out.height as i32];
        Self::tint(all, &mut self.out, [0, 0, 0], alpha);
    }
    /// The line round a place.
    pub fn rim(&mut self, a: Rect, c: [u8; 3], alpha: f32) {
        let [x0, y0, x1, y1] = self.area(a);
        let t = (1.4 * self.f).round().max(1.) as i32;
        for side in [
            [x0, y0, x1, y0 + t],
            [x0, y1 - t, x1, y1],
            [x0, y0 + t, x0 + t, y1 - t],
            [x1 - t, y0 + t, x1, y1 - t],
        ] {
            Self::tint(side, &mut self.out, c, alpha);
        }
    }
    /// A sunken place for a value, a text or a light.
    pub fn groove(&mut self, a: Rect, lit: bool) {
        self.fill(a, [0, 0, 0], 0.5);
        self.fill(Rect { h: a.h / 2, ..a }, [70, 62, 48], 0.12);
        self.rim(
            a,
            if lit { [236, 190, 104] } else { RIM },
            if lit { 0.95 } else { 0.6 },
        );
    }
    /// The light of a row, fading to the right.
    pub fn glow(&mut self, a: Rect, alpha: f32) {
        const STEPS: i32 = 24;
        for i in 0..STEPS {
            let (x0, x1) = (a.w * i / STEPS, a.w * (i + 1) / STEPS);
            self.fill(
                r(a.x + x0, a.y, x1 - x0, a.h),
                [214, 158, 62],
                alpha * (1. - i as f32 / STEPS as f32 * 0.85),
            );
        }
    }
    fn draw(&mut self, b: &Bitmap, x: i32, y: i32, alpha: f32) {
        let (w, h) = (self.out.width as i32, self.out.height as i32);
        let (sx0, sx1) = ((-x).max(0), (w - x).min(b.width as i32));
        if sx1 <= sx0 {
            return;
        }
        let alpha = (alpha * 256.) as u32;
        for sy in (-y).max(0)..(h - y).min(b.height as i32) {
            let from = (sy * b.width as i32 + sx0) as usize * 4;
            let to = ((y + sy) * w + x + sx0) as usize * 4;
            let n = (sx1 - sx0) as usize * 4;
            for (d, s) in self.out.rgba[to..to + n]
                .chunks_exact_mut(4)
                .zip(b.rgba[from..from + n].chunks_exact(4))
            {
                let a = s[3] as u32 * alpha / 255;
                for k in 0..3 {
                    d[k] = ((d[k] as u32 * (256 - a) + s[k] as u32 * a) >> 8) as u8;
                }
                d[3] = covered(d[3], a);
            }
        }
    }
    /// A picture over a place, stretched to it.
    pub fn sprite(&mut self, name: &str, b: &Bitmap, a: Rect, light: Light) {
        let size = self.size(a);
        let scaled = self
            .cache
            .sprite(name, size, light, || resize(b, size[0], size[1]));
        let [x, y, ..] = self.area(a);
        self.draw(&scaled, x, y, 1.);
    }
    /// A picture over a place, read from its file only when it is new.
    pub fn file(&mut self, name: &str, a: Rect, read: impl FnOnce() -> Bitmap) {
        let size = self.size(a);
        let scaled = self.cache.sprite(name, size, Light::Plain, || {
            resize(&read(), size[0], size[1])
        });
        let [x, y, ..] = self.area(a);
        self.draw(&scaled, x, y, 1.);
    }
    /// A picture inside a place, in its own shape.
    pub fn picture(&mut self, name: &str, b: &Bitmap, a: Rect, light: Light) {
        let f = (a.w as f32 / b.width as f32).min(a.h as f32 / b.height as f32);
        let (w, h) = (
            (b.width as f32 * f).round() as i32,
            (b.height as f32 * f).round() as i32,
        );
        let at = r(a.x + (a.w - w) / 2, a.y + (a.h - h) / 2, w, h);
        self.sprite(name, b, at, light);
    }
    /// A plate: its ends in their own shape, its middle as long as needed.
    pub fn plate(&mut self, name: &str, b: &Bitmap, cap: u32, a: Rect, light: Light) {
        let size @ [w, h] = self.size(a);
        let scaled = self.cache.sprite(name, size, light, || {
            let end = ((cap * h) as f32 / b.height as f32).round() as u32;
            let end = end.min(w / 2).max(1);
            let part = |x: u32, from: u32, to: u32| {
                b.crop(x, 0, from.max(1), b.height)
                    .map(|p| resize(&p, to.max(1), h))
            };
            let mut out = Bitmap {
                width: w,
                height: h,
                rgba: vec![0; (w * h * 4) as usize],
            };
            let middle = b.width.saturating_sub(2 * cap);
            for (at, piece) in [
                (0, part(0, cap, end)),
                (end, part(cap, middle, w.saturating_sub(2 * end))),
                (w - end, part(b.width - cap, cap, end)),
            ] {
                let Ok(piece) = piece else { continue };
                let n = piece.width.min(w - at) as usize * 4;
                for y in 0..h as usize {
                    let to = (y * w as usize + at as usize) * 4;
                    let from = y * piece.width as usize * 4;
                    out.rgba[to..to + n].copy_from_slice(&piece.rgba[from..from + n]);
                }
            }
            out
        });
        let [x, y, ..] = self.area(a);
        self.draw(&scaled, x, y, 1.);
    }
    /// A panel at another size: its corners as they are, `edge` pixels wide
    /// on the page.
    pub fn panel(&mut self, name: &str, b: &Bitmap, to: Rect, edge: i32) {
        let size @ [w, h] = self.size(to);
        let e = (edge as f32 * self.f).round().max(1.) as u32;
        let scaled = self.cache.sprite(name, size, Light::Plain, || {
            // The pictures are drawn for a page of 2560×1440.
            let c = edge as u32 * 4 / 3;
            let cuts = |len: u32| [(0, c), (c, len - 2 * c), (len - c, c)];
            let spans = |len: u32| [(0, e), (e, len.saturating_sub(2 * e)), (len - e, e)];
            let mut out = Bitmap {
                width: w,
                height: h,
                rgba: vec![0; (w * h * 4) as usize],
            };
            for ((sy, sh), (dy, dh)) in cuts(b.height).into_iter().zip(spans(h)) {
                for ((sx, sw), (dx, dw)) in cuts(b.width).into_iter().zip(spans(w)) {
                    let Ok(piece) = b.crop(sx, sy, sw, sh) else {
                        continue;
                    };
                    if dw == 0 || dh == 0 {
                        continue;
                    }
                    let piece = resize(&piece, dw, dh);
                    for y in 0..dh as usize {
                        let at = ((dy as usize + y) * w as usize + dx as usize) * 4;
                        let n = dw as usize * 4;
                        out.rgba[at..at + n].copy_from_slice(&piece.rgba[y * n..(y + 1) * n]);
                    }
                }
            }
            out
        });
        let [x, y, ..] = self.area(to);
        self.draw(&scaled, x, y, 1.);
    }
    /// A round stone with a gold rim, in the middle of a place.
    pub fn disc(&mut self, a: Rect, inside: [u8; 3]) {
        let [x0, y0, x1, y1] = self.area(a);
        let (cx, cy) = ((x0 + x1) as f32 / 2., (y0 + y1) as f32 / 2.);
        let radius = (x1 - x0).min(y1 - y0) as f32 / 2.;
        let (w, h) = (self.out.width as i32, self.out.height as i32);
        for y in y0.max(0)..y1.min(h) {
            for x in x0.max(0)..x1.min(w) {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                let cover = (radius - d).clamp(0., 1.);
                let rim = (d - radius * 0.86 + 0.5).clamp(0., 1.);
                let shade = 1.15 - 0.4 * (y as f32 - y0 as f32) / (y1 - y0) as f32;
                let at = (y * w + x) as usize * 4;
                for k in 0..3 {
                    let c = inside[k] as f32 * (1. - rim) + [206., 158., 80.][k] * rim;
                    let p = &mut self.out.rgba[at + k];
                    *p = (*p as f32 * (1. - cover) + (c * shade).min(255.) * cover) as u8;
                }
            }
        }
    }
    /// One line of text in a place, centred on its height; one too long is
    /// written smaller and at last cut.
    pub fn text(&mut self, face: Type, size: f32, text: &str, a: Rect, ink: Ink, align: Align) {
        let text = crate::lang::tr(text);
        if text.trim().is_empty() {
            return;
        }
        let mut text = text.into_owned();
        let mut size = size;
        let mut width = measure(face, size, &text);
        let room = a.w.max(1) as f32;
        if width > room {
            size *= (room / width).max(0.72);
            width = measure(face, size, &text);
            while width > room && text.chars().count() > 2 {
                text = text.trim_end_matches('…').to_owned();
                text.pop();
                text = text.trim_end().to_owned() + "…";
                width = measure(face, size, &text);
            }
        }
        let x = a.x as f32
            + match align {
                Align::Left => 0.,
                Align::Centre => (room - width) / 2.,
                Align::Right => room - width,
            };
        // The capitals in the middle of the place.
        let base = a.y as f32 + a.h as f32 / 2. + size * 0.32;
        self.line(face, size, &text, [x, base], ink);
    }
    /// A line written on paper: one colour, without a shadow.
    pub fn ink(
        &mut self,
        face: Type,
        size: f32,
        text: &str,
        [x, base]: [f32; 2],
        ink: [u8; 3],
        alpha: f32,
    ) {
        if alpha <= 0. {
            return;
        }
        let y = (self.origin[1] + base * self.f).round() as i32;
        let at = self.origin[0] + x * self.f;
        for (x, s) in self.shapes(face, size * self.f, text, at) {
            self.shape(&s, x, y, alpha, |_| ink);
        }
    }
    /// The letters of a line `px` pixels high that begins at `at`.
    fn shapes(&self, face: Type, px: f32, text: &str, mut at: f32) -> Vec<(i32, Arc<Shape>)> {
        let mut last = None;
        let mut shapes = Vec::new();
        for c in text.chars() {
            let (font, id) = glyph(face, c);
            let scaled = fonts()[font].as_scaled(em(font, px));
            if let Some((f, p)) = last
                && f == font
            {
                at += scaled.kern(p, id);
            }
            let whole = at.floor();
            let part = ((at - whole) * 4.) as u8;
            if let Some(s) = self.cache.shape(font, id, px, part) {
                shapes.push((whole as i32, s));
            }
            at += scaled.h_advance(id);
            last = Some((font, id));
        }
        shapes
    }
    /// A line from a point of its base, over its shadow.
    fn line(&mut self, face: Type, size: f32, text: &str, [x, base]: [f32; 2], ink: Ink) {
        let px = size * self.f;
        let y = (self.origin[1] + base * self.f).round() as i32;
        let shapes = self.shapes(face, px, text, self.origin[0] + x * self.f);
        let off = (px / 17.).round().max(1.) as i32;
        let (top, foot) = (px * 0.66, px * 0.04);
        for (x, s) in &shapes {
            self.shape(s, x + off, y + off, 0.8, |_| [0, 0, 0]);
            if px > 26. {
                self.shape(s, x - off / 2, y - off / 2, 0.55, |_| [0, 0, 0]);
            }
        }
        for (x, s) in &shapes {
            self.shape(s, *x, y, 1., |dy| match ink {
                Ink::Flat(c) => c,
                Ink::Fade(a, b) => {
                    let v = ((dy as f32 + top) / (top + foot)).clamp(0., 1.);
                    [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * v) as u8)
                }
                gold => {
                    let v = ((dy as f32 + top) / (top + foot)).clamp(0., 1.);
                    let stops: [[f32; 3]; 3] = if gold == Ink::Bright {
                        [[255., 252., 226.], [255., 216., 128.], [224., 156., 70.]]
                    } else {
                        [[255., 232., 164.], [226., 172., 84.], [160., 102., 40.]]
                    };
                    let (a, b, k) = if v < 0.55 {
                        (stops[0], stops[1], v / 0.55)
                    } else {
                        (stops[1], stops[2], (v - 0.55) / 0.45)
                    };
                    [0, 1, 2].map(|i| (a[i] + (b[i] - a[i]) * k) as u8)
                }
            });
        }
    }
    fn shape(&mut self, s: &Shape, x: i32, y: i32, alpha: f32, ink: impl Fn(i32) -> [u8; 3]) {
        let (w, h) = (self.out.width as i32, self.out.height as i32);
        let alpha = (alpha * 256.) as u32;
        for (sy, row) in s.cover.chunks_exact(s.width.max(1)).enumerate() {
            let py = y + s.y + sy as i32;
            if !(0..h).contains(&py) {
                continue;
            }
            let c = ink(s.y + sy as i32);
            for (sx, &cover) in row.iter().enumerate() {
                let px = x + s.x + sx as i32;
                if cover == 0 || !(0..w).contains(&px) {
                    continue;
                }
                let a = cover as u32 * alpha / 255;
                let at = (py * w + px) as usize * 4;
                for (d, c) in self.out.rgba[at..at + 3].iter_mut().zip(c) {
                    *d = ((*d as u32 * (256 - a) + c as u32 * a) >> 8) as u8;
                }
                self.out.rgba[at + 3] = covered(self.out.rgba[at + 3], a);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_page_keeps_its_shape_in_every_window() {
        for (w, h, f) in [
            (1920, 1080, 1.),
            (2560, 1440, 4. / 3.),
            (1280, 1024, 2. / 3.),
            (3440, 1440, 4. / 3.),
            (1366, 768, 768. / 1080.),
        ] {
            let stage = Stage {
                width: w,
                height: h,
            };
            assert!((stage.factor() - f).abs() < 1e-3, "{w}×{h}");
            let [x, y] = stage.origin();
            assert!(x >= 0. && y >= 0. && (x < 2. || y < 2.));
        }
    }
    #[test]
    fn pictures_keep_their_colour_at_every_size() {
        let b = Bitmap {
            width: 8,
            height: 6,
            rgba: [90, 60, 30, 255].repeat(48),
        };
        for (w, h) in [(3, 2), (8, 6), (31, 17)] {
            let s = resize(&b, w, h);
            assert_eq!((s.width, s.height), (w, h));
            assert!(s.rgba.chunks_exact(4).all(|p| p == [90, 60, 30, 255]));
        }
        let c = cover(&b, 40, 10);
        assert_eq!((c.width, c.height), (40, 10));
    }
    #[test]
    fn every_language_of_these_menus_can_be_written() {
        for face in [Type::Head, Type::Body, Type::Sans] {
            for c in "ÀÉÎÕÜßñçąćęłńóśźżŁÿ¿¡«»…–×·☺♥ABCxyz019".chars()
            {
                assert_ne!(glyph(face, c).1.0, 0, "{c} {face:?}");
            }
        }
        let lines = wrap(Type::Body, 24., "uno dos tres cuatro cinco seis", 110.);
        assert!(lines.len() > 2);
        assert!(lines.iter().all(|l| measure(Type::Body, 24., l) <= 110.));
    }
}
