//! BC7, the texture compression every desktop graphics card since 2010
//! reads: a byte for each pixel instead of four. An HD pack has four times
//! the pixels of the original art, and so takes the same graphics memory.
//!
//! Only mode 6 is written: one line of sixteen shades, with alpha, for each
//! block of 4×4 pixels.
use crate::bitmap::Bitmap;

const WEIGHTS: [i32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];

/// The picture's blocks, row by row; its sides must be multiples of 4.
/// `None` for any other size.
pub fn encode(b: &Bitmap) -> Option<Vec<u8>> {
    if b.width == 0 || b.height == 0 || !b.width.is_multiple_of(4) || !b.height.is_multiple_of(4) {
        return None;
    }
    let (across, down) = ((b.width / 4) as usize, (b.height / 4) as usize);
    let mut out = vec![0u8; across * down * 16];
    let rows = |first: usize, part: &mut [u8]| {
        for (i, block) in part.chunks_exact_mut(16).enumerate() {
            let (x, y) = (i % across, first + i / across);
            let mut pixels = [[0u8; 4]; 16];
            for (k, row) in pixels.chunks_exact_mut(4).enumerate() {
                let at = ((y * 4 + k) * b.width as usize + x * 4) * 4;
                for (p, c) in row.iter_mut().zip(b.rgba[at..at + 16].chunks_exact(4)) {
                    p.copy_from_slice(c);
                }
            }
            block.copy_from_slice(&encode_block(&pixels).to_le_bytes());
        }
    };
    // A sprite's frame is quicker done here than on other threads; a page of
    // the ground is not.
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    if across * down < 1 << 14 || threads == 1 {
        rows(0, &mut out);
    } else {
        let each = down.div_ceil(threads);
        std::thread::scope(|s| {
            for (i, part) in out.chunks_mut(each * across * 16).enumerate() {
                let rows = &rows;
                s.spawn(move || rows(i * each, part));
            }
        });
    }
    Some(out)
}

/// The nearest end of the line to `v`: seven bits for each channel and the
/// low bit they share.
fn quantize(v: [f32; 4]) -> ([u8; 4], u8) {
    let mut best = ([0; 4], 0, f32::MAX);
    for p in 0..2u8 {
        let q = v.map(|c| (((c - p as f32) / 2.).round()).clamp(0., 127.) as u8);
        let error: f32 = (0..4)
            .map(|k| (v[k] - (q[k] * 2 + p) as f32).powi(2))
            .sum();
        if error < best.2 {
            best = (q, p, error);
        }
    }
    (best.0, best.1)
}

fn encode_block(pixels: &[[u8; 4]; 16]) -> u128 {
    if pixels.iter().all(|p| p[3] == 0) && pixels.iter().all(|p| *p == pixels[0]) {
        return pack(quantize(pixels[0].map(f32::from)), quantize(pixels[0].map(f32::from)), &[0; 16]);
    }
    // What cannot be seen weighs little.
    let weight = pixels.map(|p| if p[3] == 0 { 0.05f32 } else { 1. });
    let total: f32 = weight.iter().sum();
    let mut mean = [0f32; 4];
    for (p, w) in pixels.iter().zip(weight) {
        for k in 0..4 {
            mean[k] += p[k] as f32 * w / total;
        }
    }
    let mut cov = [[0f32; 4]; 4];
    for (p, w) in pixels.iter().zip(weight) {
        let d: [f32; 4] = std::array::from_fn(|k| p[k] as f32 - mean[k]);
        for i in 0..4 {
            for j in 0..4 {
                cov[i][j] += d[i] * d[j] * w;
            }
        }
    }
    // The direction in which the block's colours vary the most.
    let widest = (0..4).max_by(|&a, &b| cov[a][a].total_cmp(&cov[b][b])).unwrap_or(0);
    let mut axis = cov[widest];
    for _ in 0..6 {
        let next: [f32; 4] =
            std::array::from_fn(|i| (0..4).map(|j| cov[i][j] * axis[j]).sum::<f32>());
        let length = next.iter().map(|v| v * v).sum::<f32>().sqrt();
        if length < 1e-6 {
            break;
        }
        axis = next.map(|v| v / length);
    }
    let length = axis.iter().map(|v| v * v).sum::<f32>().sqrt();
    let axis = if length < 1e-6 { [0.; 4] } else { axis.map(|v| v / length) };
    let (mut low, mut high) = (0f32, 0f32);
    for p in pixels {
        let t: f32 = (0..4).map(|k| (p[k] as f32 - mean[k]) * axis[k]).sum();
        low = low.min(t);
        high = high.max(t);
    }
    let end = |t: f32| -> [f32; 4] { std::array::from_fn(|k| (mean[k] + axis[k] * t).clamp(0., 255.)) };
    let (a, b) = (quantize(end(low)), quantize(end(high)));
    let value = |e: ([u8; 4], u8), k: usize| (e.0[k] * 2 + e.1) as i32;
    let shades: [[i32; 4]; 16] = std::array::from_fn(|i| {
        std::array::from_fn(|k| ((64 - WEIGHTS[i]) * value(a, k) + WEIGHTS[i] * value(b, k) + 32) >> 6)
    });
    let mut indices = [0u8; 16];
    for (p, index) in pixels.iter().zip(&mut indices) {
        let far = |s: &[i32; 4]| -> i32 { (0..4).map(|k| (p[k] as i32 - s[k]).pow(2)).sum() };
        *index = (0..16).min_by_key(|&i| far(&shades[i])).unwrap_or(0) as u8;
    }
    pack(a, b, &indices)
}

/// The bits of a mode 6 block. The first index has only three, so its ends
/// are swapped when it needs the fourth.
fn pack(mut a: ([u8; 4], u8), mut b: ([u8; 4], u8), indices: &[u8; 16]) -> u128 {
    let mut indices = *indices;
    if indices[0] > 7 {
        std::mem::swap(&mut a, &mut b);
        indices = indices.map(|i| 15 - i);
    }
    let (mut out, mut at) = (1u128 << 6, 7);
    let mut put = |v: u8, bits: u32| {
        out |= (v as u128) << at;
        at += bits;
    };
    for k in 0..4 {
        put(a.0[k], 7);
        put(b.0[k], 7);
    }
    put(a.1, 1);
    put(b.1, 1);
    for (i, v) in indices.iter().enumerate() {
        put(*v, if i == 0 { 3 } else { 4 });
    }
    out
}

/// The picture with its sides brought up to multiples of 4, drawn a little
/// wider or taller: a sprite has the size its object says, whatever its
/// picture's.
pub fn fit(b: Bitmap) -> Bitmap {
    let (w, h) = (b.width.next_multiple_of(4), b.height.next_multiple_of(4));
    if (w, h) == (b.width, b.height) {
        return b;
    }
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    let places = |to: u32, from: u32| -> Vec<(usize, usize, f32)> {
        (0..to)
            .map(|i| {
                let v = ((i as f32 + 0.5) * from as f32 / to as f32 - 0.5).max(0.);
                let low = (v as usize).min(from as usize - 1);
                (low, (low + 1).min(from as usize - 1), v - low as f32)
            })
            .collect()
    };
    let (xs, ys) = (places(w, b.width), places(h, b.height));
    let pixel = |x: usize, y: usize| &b.rgba[(y * b.width as usize + x) * 4..][..4];
    for &(y0, y1, ty) in &ys {
        for &(x0, x1, tx) in &xs {
            let (p, q, r, s) = (pixel(x0, y0), pixel(x1, y0), pixel(x0, y1), pixel(x1, y1));
            for k in 0..4 {
                let top = p[k] as f32 * (1. - tx) + q[k] as f32 * tx;
                let bottom = r[k] as f32 * (1. - tx) + s[k] as f32 * tx;
                rgba.push((top * (1. - ty) + bottom * ty).round() as u8);
            }
        }
    }
    Bitmap { width: w, height: h, rgba }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The sixteen pixels of a mode 6 block, as a graphics card reads them.
    fn decode(block: &[u8]) -> [[u8; 4]; 16] {
        let bits = u128::from_le_bytes(block.try_into().unwrap());
        assert_eq!(bits & 0x7f, 64, "mode 6");
        let get = |at: u32, n: u32| ((bits >> at) & ((1 << n) - 1)) as i32;
        let (pa, pb) = (get(63, 1), get(64, 1));
        std::array::from_fn(|i| {
            let index = if i == 0 { get(65, 3) } else { get(68 + (i as u32 - 1) * 4, 4) };
            let w = WEIGHTS[index as usize];
            std::array::from_fn(|k| {
                let k = k as u32;
                let (a, b) = (get(7 + k * 14, 7) * 2 + pa, get(14 + k * 14, 7) * 2 + pb);
                (((64 - w) * a + w * b + 32) >> 6) as u8
            })
        })
    }
    #[test]
    fn a_block_keeps_its_colours_and_its_transparency() {
        // A shade from brown to sand, half of it fading out.
        let mut b = Bitmap { width: 8, height: 4, rgba: Vec::new() };
        for y in 0..4u32 {
            for x in 0..8u32 {
                let t = (x % 4 * 4 + y) as u8;
                b.rgba.extend(if x < 4 {
                    [90 + t * 8, 60 + t * 7, 30 + t * 5, 255]
                } else {
                    [200, 40, 30, t * 17]
                });
            }
        }
        let out = encode(&b).unwrap();
        assert_eq!(out.len(), 32);
        for (i, block) in out.chunks_exact(16).enumerate() {
            for (k, p) in decode(block).iter().enumerate() {
                let at = ((k / 4) * 8 + i * 4 + k % 4) * 4;
                for (v, o) in p.iter().zip(&b.rgba[at..at + 4]) {
                    assert!(v.abs_diff(*o) <= 5, "{p:?} {:?}", &b.rgba[at..at + 4]);
                }
            }
        }
        let empty = Bitmap { width: 4, height: 4, rgba: vec![0; 64] };
        assert!(decode(&encode(&empty).unwrap()).iter().all(|p| p[3] == 0));
        assert!(encode(&Bitmap { width: 6, height: 4, rgba: vec![0; 96] }).is_none());
    }
    #[test]
    fn an_odd_picture_is_drawn_to_whole_blocks() {
        let b = Bitmap { width: 6, height: 2, rgba: [9, 80, 200, 255].repeat(12) };
        let f = fit(b);
        assert_eq!((f.width, f.height), (8, 4));
        assert!(f.rgba.chunks_exact(4).all(|p| p == [9, 80, 200, 255]));
    }
}
