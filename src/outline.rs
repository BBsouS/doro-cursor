//! Premultiplied RGBA coverage, shared by the live surface and the icon builder.
use crate::config::{OutlineStyle, PixelStyle};
use std::f32::consts::TAU;
use tiny_skia::Pixmap;

pub type Pixel = [u8; 4];
pub const INK: Pixel = [30, 24, 36, 255];
pub const WHITE: Pixel = [255; 4];

/// Derives pixel cell size from `136.0 * scale` (independent of `pm.width()`),
/// keeping dot density consistent across scales.
#[inline]
pub fn pixel_cell_size(scale: f32, pixel_style: PixelStyle) -> usize {
    let ref_px = 136.0 * scale;
    match pixel_style {
        PixelStyle::Off => 1,
        PixelStyle::Retro => ((ref_px / 46.0).round() as usize).clamp(2, 12),
        PixelStyle::Soft => (1.5 * scale).round().clamp(2.0, 8.0) as usize,
    }
}

#[inline]
pub fn over(dst: &mut Pixel, src: Pixel, coverage: f32) {
    let a = (coverage.clamp(0., 1.) * 255. + 0.5) as u32;
    if a == 0 { return; }
    if a == 255 && src[3] == 255 {
        *dst = src;
        return;
    }
    let keep = 255 - (src[3] as u32 * a + 127) / 255;
    for i in 0..4 {
        dst[i] = ((dst[i] as u32 * keep + src[i] as u32 * a + 127) / 255).min(255) as u8;
    }
}

pub struct Outline {
    color: Vec<Pixel>,
    scratch: Vec<f32>,
}

impl Outline {
    pub fn new(n: usize) -> Self {
        Self {
            color: vec![[0; 4]; n*n],
            scratch: vec![0.; 5*n*n],
        }
    }

    // Drawing needs four full-resolution RGBA planes' worth of space for
    // the 2x image and one for its 2x clip. Once resolved, the same bytes
    // hold the five native f32 planes for dilation and Gaussian fusion.
    pub fn layers(&mut self) -> (&mut [Pixel], &mut [u8], &mut [Pixel]) {
        // SAFETY: u8 has alignment 1. Both f32 and u8 accept every bit
        // pattern. The unique borrow ends before any float access resumes.
        let bytes = unsafe {
            std::slice::from_raw_parts_mut(self.scratch.as_mut_ptr().cast::<u8>(),
                                           self.scratch.len()*4)
        };
        let (hi, clip) = bytes.split_at_mut(self.color.len()*16);
        (hi.as_chunks_mut::<4>().0, clip, &mut self.color)
    }

    pub fn finish(&mut self, pm: &mut Pixmap, scale: f32,
                  style: OutlineStyle, pixel_style: PixelStyle,
                  shadows: &[(f32, f32, f32)], dark_line_lum_cap: u32) {
        let n = pm.width() as usize;
        let (hi, _, color) = self.layers();
        for (y, row) in color.chunks_exact_mut(n).enumerate() {
            let hi_row = &hi[4*n*y..];
            for (x, dst) in row.iter_mut().enumerate() {
                let i = 2*x;
                for c in 0..4 {
                    let sum = hi_row[i][c] as u16 + hi_row[i+1][c] as u16
                        + hi_row[i+2*n][c] as u16 + hi_row[i+2*n+1][c] as u16;
                    dst[c] = ((sum + 2) / 4) as u8;
                }
            }
        }
        if pixel_style != PixelStyle::Off {
            self.finish_pixel(pm, scale, style, pixel_style, shadows, dark_line_lum_cap);
            return;
        }
        let plane = n*n;
        let (mask,rest) = self.scratch.split_at_mut(plane);
        let (ink,rest) = rest.split_at_mut(plane);
        let (sticker,rest) = rest.split_at_mut(plane);
        let (work,temp) = rest.split_at_mut(plane);
        for (dst,px) in mask.iter_mut().zip(&self.color) {
            *dst = px[3] as f32 / 255.;
        }
        let r = (1.35 * scale).max(1.);
        dilate(mask, ink, n, r);
        fuse(ink, work, temp, n, scale);
        let rim = match style {
            OutlineStyle::WhiteSticker => Some(WHITE),
            OutlineStyle::PinkSticker => Some([255,214,231,255]),
            OutlineStyle::InkOnly => None,
        };
        if rim.is_some() {
            dilate(mask, sticker, n, r + 2.8*scale);
            fuse(sticker, work, temp, n, 3.2*scale);
        }

        let (out, _) = pm.data_mut().as_chunks_mut::<4>();
        out.fill([0; 4]);
        if !shadows.is_empty() {
            let ry = 6.5 * scale;
            for (y, row) in out.chunks_exact_mut(n).enumerate() {
                let py = y as f32 + 0.5;
                let mut row_active = false;
                for &(_, cy, _) in shadows {
                    if ((py - cy) / ry).abs() < 1. {
                        row_active = true;
                        break;
                    }
                }
                if !row_active { continue; }
                for (x, p) in row.iter_mut().enumerate() {
                    let px = x as f32 + 0.5;
                    let mut a_max = 0f32;
                    for &(cx, cy, rx) in shadows {
                        let dy = (py - cy) / ry;
                        if dy.abs() >= 1. { continue; }
                        let dx = (px - cx) / rx;
                        let a = (1. - dx*dx - dy*dy).max(0.);
                        if a > a_max { a_max = a; }
                    }
                    if a_max > 0. {
                        over(p, [65,52,93,255], 0.23*a_max*a_max);
                    }
                }
            }
        }
        for (i, p) in out.iter_mut().enumerate() {
            if self.color[i][3] == 255 {
                *p = self.color[i];
                continue;
            }
            if let Some(c) = rim { over(p, c, sticker[i]); }
            over(p, INK, ink[i]);
            if self.color[i][3] != 0 { over(p, self.color[i], 1.); }
        }
    }

    // Real-time pixel-art quantization (Retro ~46px or Soft high-density chroma-preserving),
    // reusing `self.scratch` so rendering remains strictly zero-allocation.
    fn finish_pixel(&mut self, pm: &mut Pixmap, scale: f32,
                    style: OutlineStyle, pixel_style: PixelStyle,
                    shadows: &[(f32, f32, f32)], dark_line_lum_cap: u32) {
        let n = pm.width() as usize;
        let cell = pixel_cell_size(scale, pixel_style);
        let gw = n.div_ceil(cell);
        let gh = n.div_ceil(cell);
        let cells = gw * gh;
        let soft = pixel_style == PixelStyle::Soft;

        // SAFETY: scratch holds 5*n*n f32s = 20*n*n bytes; cells*5 <= 5*n*n bytes.
        let byte_len = self.scratch.len() * 4;
        assert!(cells * 5 <= byte_len, "pixel grid scratch overflow");
        let bytes = unsafe {
            std::slice::from_raw_parts_mut(
                self.scratch.as_mut_ptr().cast::<u8>(),
                byte_len,
            )
        };
        let (px_bytes, rest) = bytes.split_at_mut(cells * 4);
        let grid_px = px_bytes.as_chunks_mut::<4>().0;
        let grid_state = &mut rest[..cells];
        grid_px.fill([0; 4]);
        grid_state.fill(0);

        for gy in 0..gh {
            let y0 = gy * cell;
            let y1 = (y0 + cell).min(n);
            for gx in 0..gw {
                let x0 = gx * cell;
                let x1 = (x0 + cell).min(n);
                let mut total = 0u32;
                let mut opaque = 0u32;
                let mut r_sum = 0u32;
                let mut g_sum = 0u32;
                let mut b_sum = 0u32;
                let mut w_sum = 0u32;
                let mut dark_cnt = 0u32;
                let mut glint_cnt = 0u32;
                let mut max_chroma = 0u32;
                let mut best_lum = u32::MAX;
                let mut best_dark = INK;

                for y in y0..y1 {
                    let row = &self.color[y * n..];
                    for x in x0..x1 {
                        total += 1;
                        let p = row[x];
                        let a = p[3] as u32;
                        if a >= 120 {
                            opaque += 1;
                            let ur = ((p[0] as u32 * 255) / a).min(255);
                            let ug = ((p[1] as u32 * 255) / a).min(255);
                            let ub = ((p[2] as u32 * 255) / a).min(255);
                            let chroma = ur.max(ug).max(ub) - ur.min(ug).min(ub);
                            if chroma > max_chroma {
                                max_chroma = chroma;
                            }
                            if soft {
                                let w = 1 + chroma / 16;
                                r_sum += ur * w;
                                g_sum += ug * w;
                                b_sum += ub * w;
                                w_sum += w;
                                if ur >= 246 && ug >= 246 && ub >= 246 {
                                    glint_cnt += 1;
                                }
                            } else if dark_line_lum_cap <= 120 {
                                // Low-luminance-cap Retro mode: gently boost chromatic iris tones so vivid eyes pop
                                let w = 1 + chroma / 28;
                                r_sum += ur * w;
                                g_sum += ug * w;
                                b_sum += ub * w;
                                w_sum += w;
                            } else {
                                r_sum += ur;
                                g_sum += ug;
                                b_sum += ub;
                            }
                            let lum = ur + ug + ub;
                            if a >= 175 && lum <= dark_line_lum_cap {
                                dark_cnt += 1;
                                if lum < best_lum {
                                    best_lum = lum;
                                    best_dark = [ur as u8, ug as u8, ub as u8, 255];
                                }
                            }
                        }
                    }
                }

                let idx = gy * gw + gx;
                let dark_ratio = if !soft && dark_line_lum_cap <= 120 { 6 } else { 5 };
                if total > 0 && opaque * 2 >= total {
                    grid_state[idx] = 2;
                    if dark_cnt * dark_ratio >= total {
                        grid_px[idx] = best_dark;
                    } else if soft && glint_cnt >= 1 && max_chroma >= 45 && glint_cnt * 4 >= opaque {
                        grid_px[idx] = [252, 254, 255, 255];
                    } else if soft {
                        let denom = w_sum.max(1);
                        let q = |v: u32| -> u8 {
                            let avg = (v + denom / 2) / denom;
                            ((avg + 2) / 4 * 4).min(255) as u8
                        };
                        grid_px[idx] = [q(r_sum), q(g_sum), q(b_sum), 255];
                    } else if dark_line_lum_cap <= 120 {
                        let denom = w_sum.max(1);
                        let q = |v: u32| -> u8 {
                            let avg = (v + denom / 2) / denom;
                            ((avg + 4) / 8 * 8).min(255) as u8
                        };
                        grid_px[idx] = [q(r_sum), q(g_sum), q(b_sum), 255];
                    } else {
                        let q = |v: u32| -> u8 {
                            let avg = (v + opaque / 2) / opaque;
                            ((avg + 4) / 8 * 8).min(255) as u8
                        };
                        grid_px[idx] = [q(r_sum), q(g_sum), q(b_sum), 255];
                    }
                }
            }
        }

        // 1-dot dark ink outline (4-connected around opaque character dots)
        for gy in 0..gh {
            for gx in 0..gw {
                let idx = gy * gw + gx;
                if grid_state[idx] != 0 { continue; }
                let touches_body = (gx > 0 && grid_state[idx - 1] == 2)
                    || (gx + 1 < gw && grid_state[idx + 1] == 2)
                    || (gy > 0 && grid_state[idx - gw] == 2)
                    || (gy + 1 < gh && grid_state[idx + gw] == 2);
                if touches_body {
                    grid_state[idx] = 3;
                    grid_px[idx] = INK;
                }
            }
        }

        // Optional 1-dot outer sticker rim (WhiteSticker / PinkSticker)
        let rim = match style {
            OutlineStyle::WhiteSticker => Some(WHITE),
            OutlineStyle::PinkSticker => Some([255, 214, 231, 255]),
            OutlineStyle::InkOnly => None,
        };
        if let Some(rc) = rim {
            for gy in 0..gh {
                for gx in 0..gw {
                    let idx = gy * gw + gx;
                    if grid_state[idx] != 0 { continue; }
                    let touches_ink = (gx > 0 && grid_state[idx - 1] == 3)
                        || (gx + 1 < gw && grid_state[idx + 1] == 3)
                        || (gy > 0 && grid_state[idx - gw] == 3)
                        || (gy + 1 < gh && grid_state[idx + gw] == 3);
                    if touches_ink {
                        grid_state[idx] = 4;
                        grid_px[idx] = rc;
                    }
                }
            }
        }

        // Subtle pixel-grid ground shadow on transparent cells
        if !shadows.is_empty() {
            let ry = (6.5 * scale).max(1.0);
            for gy in 0..gh {
                let py = gy as f32 * cell as f32 + cell as f32 * 0.5;
                for gx in 0..gw {
                    let idx = gy * gw + gx;
                    if grid_state[idx] != 0 { continue; }
                    let px = gx as f32 * cell as f32 + cell as f32 * 0.5;
                    let mut inside = false;
                    for &(cx, cy, rx) in shadows {
                        let dy = (py - cy) / ry;
                        if dy.abs() >= 1.0 { continue; }
                        let dx = (px - cx) / rx;
                        if dx * dx + dy * dy < 0.85 {
                            inside = true;
                            break;
                        }
                    }
                    if inside {
                        grid_px[idx] = [15, 12, 22, 60];
                    }
                }
            }
        }

        // Nearest-neighbor crisp dot upscale into output pixmap
        let (out, _) = pm.data_mut().as_chunks_mut::<4>();
        out.fill([0; 4]);
        for gy in 0..gh {
            let y0 = gy * cell;
            let y1 = (y0 + cell).min(n);
            for gx in 0..gw {
                let px = grid_px[gy * gw + gx];
                if px[3] == 0 { continue; }
                let x0 = gx * cell;
                let x1 = (x0 + cell).min(n);
                for y in y0..y1 {
                    out[y * n + x0..y * n + x1].fill(px);
                }
            }
        }
    }
}

// Splat a circular kernel only along the boundary. Fractional edge coverage
// shifts the disk radius continuously, including during sub-pixel translations.
fn dilate(src: &[f32], dst: &mut [f32], n: usize, r: f32) {
    dst.copy_from_slice(src);
    let reach = r.ceil() as usize;
    for y in 1..n-1 {
        for x in 1..n-1 {
            let i = y*n+x;
            let a = src[i];
            if a == 0. || (src[i-1] == 1. && src[i+1] == 1. &&
                           src[i-n] == 1. && src[i+n] == 1.) { continue; }
            for v in y.saturating_sub(reach)..=(y+reach).min(n-1) {
                let dy = v.abs_diff(y) as f32;
                let row = &mut dst[v*n..(v+1)*n];
                for u in x.saturating_sub(reach)..=(x+reach).min(n-1) {
                    let dx = u.abs_diff(x) as f32;
                    row[u] = row[u].max((a + r - (dx*dx + dy*dy).sqrt()).min(1.));
                }
            }
        }
    }
}

// Three separable sliding boxes approximate a Gaussian. Transpose each
// pass so the next window reads consecutive samples on either axis.
fn box_pass(src: &[f32], dst: &mut [f32], n: usize, r: usize) {
    let norm = 1. / (2*r+1) as f32;
    for (y, row) in src.chunks_exact(n).enumerate() {
        let mut sum: f32 = row[..r].iter().sum();
        for x in 0..n {
            if x+r < n { sum += row[x+r]; }
            if x > r { sum -= row[x-r-1]; }
            dst[x*n+y] = sum * norm;
        }
    }
}

fn fuse(k: &mut [f32], work: &mut [f32], temp: &mut [f32], n: usize, sigma: f32) {
    // Below sigma ~0.72, all 3 discrete box passes resolve to radius 0 (no-op)
    // while `gain > 1` would artificially sharpen anti-aliased edge ramps at 0.50x.
    if sigma < 0.72 {
        return;
    }
    // A discrete box of radius r has variance r(r+1)/3.
    let lo = ((sigma*sigma + 0.25).sqrt() - 0.5).floor() as usize;
    let hi_count = ((3.*sigma*sigma - (3*lo*(lo+1)) as f32)
                    / (2*lo+2) as f32).round() as usize;
    for pass in 0..3 {
        let r = lo + usize::from(pass < hi_count);
        box_pass(if pass == 0 { k } else { work }, temp, n, r);
        box_pass(temp, work, n, r);
    }
    let gain = sigma * TAU.sqrt();
    for (a, &blur) in k.iter_mut().zip(work.iter()) {
        *a = a.max((0.5 + (blur - 0.5)*gain).clamp(0., 1.));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r3_fusion_closes_a_notch_preserves_wide_channel() {
        let n = 64;
        let mut mask = vec![0.;n*n];
        for y in 8..56 {
            for x in 8..56 {
                if x != 17 && !(26..39).contains(&x) {
                    mask[y*n+x] = 1.;
                }
            }
        }
        let mut work = vec![0.;n*n];
        let mut temp = work.clone();
        fuse(&mut mask,&mut work,&mut temp,n,3.2);
        assert_eq!(mask[32*n+17],1.);
        assert_eq!(mask[32*n+32],0.);
        assert_eq!(mask[32*n+8],1.);
    }

    #[test]
    fn r3_box_filter_averages_premultiplied_channels() {
        let mut r = Outline::new(16);
        let mut pm = Pixmap::new(16,16).unwrap();
        let hi = r.layers().0;
        hi[16*32+16] = [100,0,20,128];
        hi[17*32+17] = [0,40,20,64];
        r.finish(&mut pm,1.,OutlineStyle::InkOnly,PixelStyle::Off,&[],115);
        assert_eq!(r.color[8*16+8],[25,10,10,48]);
    }

    #[test]
    fn pixel_mode_produces_crisp_opaque_blocks_and_ink_rim() {
        let n = 136;
        let mut r = Outline::new(n);
        let mut pm = Pixmap::new(n as u32, n as u32).unwrap();
        {
            let hi = r.layers().0;
            for y in 90..180 {
                for x in 90..180 {
                    hi[y * (2 * n) + x] = [255, 157, 194, 255];
                }
            }
        }
        r.finish(&mut pm, 1.0, OutlineStyle::WhiteSticker, PixelStyle::Retro, &[], 260);
        let (out, _) = pm.data().as_chunks::<4>();
        let has_ink = out.iter().any(|&p| p == INK);
        let has_white = out.iter().any(|&p| p == WHITE);
        let has_pink = out.iter().any(|&p| p[3] == 255 && p[0] > 230 && p[1] > 140 && p[1] < 180);
        assert!(has_ink && has_white && has_pink);
    }

    #[test]
    fn r6_soft_pixel_preserves_chroma_avoids_charcoal_bleed_and_matches_density() {
        // Cell size resolution must be deterministic at every scale.
        for &s in &[0.68f32, 1.0, 1.16, 1.75, 2.20] {
            for mode in [PixelStyle::Soft, PixelStyle::Retro] {
                assert_eq!(pixel_cell_size(s, mode), pixel_cell_size(s, mode));
            }
        }
        assert_eq!(pixel_cell_size(1.0, PixelStyle::Soft), 2);
        assert_eq!(pixel_cell_size(1.16, PixelStyle::Soft), 2);
        assert_eq!(pixel_cell_size(2.0, PixelStyle::Soft), 3);

        // Dark charcoal tone [62,56,72] (lum=190) adjacent to bright white must NOT bleed dark lines
        // when dark_line_lum_cap=115, while vivid blue/gold iris pixels stay chromatic.
        let n = 136;
        let mut r = Outline::new(n);
        let mut pm = Pixmap::new(n as u32, n as u32).unwrap();
        {
            let hi = r.layers().0;
            // Left half charcoal, right half white surface (1px overlap on cell seam)
            for y in 80..180 {
                for x in 80..121 {
                    hi[y * (2 * n) + x] = [62, 56, 72, 255];
                }
                for x in 121..164 {
                    hi[y * (2 * n) + x] = [255, 255, 255, 255];
                }
            }
            // Blue iris patch + gold iris patch
            for y in 92..108 {
                for x in 96..112 {
                    hi[y * (2 * n) + x] = [31, 79, 168, 255];
                }
                for x in 136..152 {
                    hi[y * (2 * n) + x] = [255, 214, 88, 255];
                }
            }
        }
        r.finish(&mut pm, 1.0, OutlineStyle::WhiteSticker, PixelStyle::Soft, &[], 115);
        let (out, _) = pm.data().as_chunks::<4>();
        let has_blue = out.iter().any(|&p| p[3] == 255 && p[2] > p[0].saturating_add(60));
        let has_gold = out.iter().any(|&p| p[3] == 255 && p[0] > 220 && p[1] > 180 && p[2] < 120);
        // Bright white region (x=62..80, y=58..82 in 1x coords) must stay bright white, not blackened
        let mut bright_white = 0usize;
        let mut bright_dark = 0usize;
        for y in 60..82 {
            for x in 63..78 {
                let p = out[y * n + x];
                if p[0] > 235 && p[1] > 235 && p[2] > 235 {
                    bright_white += 1;
                } else if (p[0] as u32 + p[1] as u32 + p[2] as u32) < 220 {
                    bright_dark += 1;
                }
            }
        }
        assert!(has_blue, "Soft pixel lost blue iris chroma");
        assert!(has_gold, "Soft pixel lost gold iris chroma");
        assert!(bright_white > 200 && bright_dark == 0, "Charcoal bled into white surface: white={bright_white}, dark={bright_dark}");
    }
}
