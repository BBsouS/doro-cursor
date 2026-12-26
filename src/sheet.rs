use crate::behavior::DoroController;
use crate::config::{CharacterPreset, OutlineStyle, PixelStyle, SpeedPreset};
use crate::doro_model::{canvas_size_for, DoroPose, Renderer};
use crate::math::Vec2;
use std::path::Path;
use tiny_skia::{Paint, Pixmap, PixmapPaint, Rect, Transform};

const WIDTH: u32 = 1664;
const DARK: [u8; 3] = [27, 26, 40];
const LIGHT: [u8; 3] = [255, 255, 255];

fn rect(pm: &mut Pixmap, x: u32, y: u32, w: u32, h: u32, rgb: [u8; 3]) {
    let mut paint = Paint::default();
    paint.set_color_rgba8(rgb[0], rgb[1], rgb[2], 255);
    pm.fill_rect(
        Rect::from_xywh(x as f32, y as f32, w as f32, h as f32).unwrap(),
        &paint,
        Transform::identity(),
        None,
    );
}

// Compact fixed-pitch proof labels, independent of installed fonts.
fn label(pm: &mut Pixmap, x: u32, y: u32, txt: &str, rgb: [u8; 3], k: u32) {
    const FONT: [[u8; 5]; 38] = [
        [14, 17, 17, 17, 14], [4, 12, 4, 4, 14], [30, 1, 14, 16, 31], [30, 1, 14, 1, 30],
        [18, 18, 31, 2, 2], [31, 16, 30, 1, 30], [14, 16, 30, 17, 14], [31, 1, 2, 4, 4],
        [14, 17, 14, 17, 14], [14, 17, 15, 1, 14], [14, 17, 31, 17, 17], [30, 17, 30, 17, 30],
        [15, 16, 16, 16, 15], [30, 17, 17, 17, 30], [31, 16, 30, 16, 31], [31, 16, 30, 16, 16],
        [15, 16, 23, 17, 14], [17, 17, 31, 17, 17], [14, 4, 4, 4, 14], [7, 2, 2, 18, 12],
        [17, 18, 28, 18, 17], [16, 16, 16, 16, 31], [17, 27, 21, 17, 17], [17, 25, 21, 19, 17],
        [14, 17, 17, 17, 14], [30, 17, 30, 16, 16], [14, 17, 17, 19, 15], [30, 17, 30, 18, 17],
        [15, 16, 14, 1, 30], [31, 4, 4, 4, 4], [17, 17, 17, 17, 14], [17, 17, 17, 10, 4],
        [17, 17, 21, 21, 10], [17, 10, 4, 10, 17], [17, 10, 4, 4, 4], [31, 2, 4, 8, 31],
        [0, 0, 14, 0, 0], [0, 0, 0, 0, 4],
    ];
    for (i, b) in txt.bytes().enumerate() {
        let idx = match b {
            b'0'..=b'9' => b - b'0',
            b'A'..=b'Z' => 10 + b - b'A',
            b'-' => 36,
            b'.' => 37,
            _ => continue,
        };
        for (v, bits) in FONT[idx as usize].iter().enumerate() {
            for u in 0..5 {
                if bits & (16 >> u) != 0 {
                    rect(pm, x + (i as u32 * 7 + u) * k, y + v as u32 * k, k, k, rgb);
                }
            }
        }
    }
}

fn turn(deg: f32) -> DoroPose {
    DoroPose {
        head_yaw: deg.to_radians(),
        body_yaw: deg.to_radians(),
        ..Default::default()
    }
}

fn reaction(trigger: fn(&mut DoroController), steps: usize) -> DoroPose {
    let mut ctrl = DoroController::new();
    trigger(&mut ctrl);
    let mut pose = DoroPose::default();
    for _ in 0..steps {
        pose = ctrl.update(Vec2::default(), 1. / 240., SpeedPreset::Normal, false, 1.).0;
    }
    pose
}

fn section(pm: &mut Pixmap, y: u32, title: &str) {
    rect(pm, 0, y, WIDTH, 34, [51, 46, 70]);
    rect(pm, 0, y, 6, 34, [255, 157, 194]);
    label(pm, 18, y + 12, title, [255, 210, 230], 2);
}

enum TileSpec {
    Doro { pose: DoroPose, pixel: PixelStyle },
}

fn render_tile_strip(
    pm: &mut Pixmap,
    y: u32,
    h: u32,
    scale: f32,
    tiles: &[(TileSpec, &str)],
    dual_bg_rows: bool,
) {
    let n_solo = canvas_size_for(CharacterPreset::Doro, scale);
    let mut r_solo = Renderer::new(n_solo);
    let mut icon_solo = Pixmap::new(n_solo, n_solo).unwrap();

    let count = tiles.len() as u32;
    let rows = if dual_bg_rows { 2 } else { 1 };
    let cell = WIDTH / count;
    for row in 0..rows {
        let top = y + row * h;
        let dark = row == 0;
        rect(pm, 0, top, WIDTH, h, if dark { DARK } else { LIGHT });
        for (i, (spec, name)) in tiles.iter().enumerate() {
            let x = i as u32 * cell;
            let cx = x + cell / 2;
            if i > 0 {
                rect(pm, x, top + 10, 1, h - 20, if dark { [50, 47, 68] } else { [230, 225, 236] });
            }
            let cy = top + (h - 18) / 2;
            match spec {
                TileSpec::Doro { pose, pixel } => {
                    let anchor = Vec2::new(n_solo as f32 * 0.5, n_solo as f32 * 0.5 + 31.0 * scale);
                    r_solo.render(&mut icon_solo, anchor, scale, *pose, OutlineStyle::WhiteSticker, *pixel);
                    pm.draw_pixmap(
                        cx as i32 - n_solo as i32 / 2,
                        cy as i32 - n_solo as i32 / 2,
                        icon_solo.as_ref(),
                        &PixmapPaint::default(),
                        Transform::identity(),
                        None,
                    );
                }
            }
            let lbl_w = name.len() as u32 * 7;
            let lx = cx.saturating_sub(lbl_w / 2);
            label(
                pm,
                lx,
                top + h - 14,
                name,
                if dark { [195, 185, 214] } else { [99, 89, 125] },
                1,
            );
        }
    }
}

pub fn dump_preview_sheet(path: &Path) -> Result<(), String> {
    let total_h = 34 + 440;
    let mut pm = Pixmap::new(WIDTH, total_h).ok_or("Sheet allocation failed")?;

    let bongo_doro = DoroPose {
        typing: 1.0,
        typing_left: 0.95,
        typing_fast: 0.85,
        ..Default::default()
    };
    let doro_hang = DoroPose {
        drag: 1.0,
        roll_tilt: 0.18,
        walk_phase: 1.0,
        ribbon_sway: 0.55,
        ..Default::default()
    };
    let cheer_pose = reaction(DoroController::trigger_right_click, 55);
    let roll_pose = reaction(|c| c.trigger_wheel(120), 104);

    let tiles = [
        (TileSpec::Doro { pose: turn(0.), pixel: PixelStyle::Off }, "FRONT"),
        (TileSpec::Doro { pose: bongo_doro, pixel: PixelStyle::Off }, "BONGO DORO"),
        (TileSpec::Doro { pose: doro_hang, pixel: PixelStyle::Off }, "DORO DRAG"),
        (TileSpec::Doro { pose: cheer_pose, pixel: PixelStyle::Off }, "CHEER"),
        (TileSpec::Doro { pose: roll_pose, pixel: PixelStyle::Off }, "ROLL"),
        (TileSpec::Doro { pose: bongo_doro, pixel: PixelStyle::Soft }, "SOFT PIXEL"),
        (TileSpec::Doro { pose: bongo_doro, pixel: PixelStyle::Retro }, "RETRO PIXEL"),
    ];

    section(&mut pm, 0, "DOROCURSOR V4.1 - STANDALONE PURE DORO VERIFICATION 2X");
    render_tile_strip(&mut pm, 34, 220, 1.50, &tiles, true);

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    pm.save_png(path).map_err(|e| e.to_string())
}
