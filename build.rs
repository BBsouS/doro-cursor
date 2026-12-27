use std::env;
use std::fs;
use std::path::PathBuf;
use tiny_skia::Pixmap;

// Build the icon with the live head rig, without pulling Win32 registry
// or input code into the host build script.
#[allow(dead_code)]
mod config {
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum OutlineStyle { WhiteSticker, PinkSticker, InkOnly }
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum PixelStyle { Off, Retro, Soft }
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum CharacterPreset {
        Doro,
    }
}
#[allow(dead_code)]
#[path = "src/math.rs"]
mod math;
#[path = "src/outline.rs"]
mod outline;
#[allow(dead_code)]
#[path = "src/doro_model.rs"]
mod doro_model;

fn main() {
    for file in ["src/math.rs", "src/outline.rs", "src/doro_model.rs"] {
        println!("cargo:rerun-if-changed={file}");
    }
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let ico_path = out_dir.join("doro.ico");
    let res_path = out_dir.join("doro.res");

    // Generate 16, 32, 48 (32-bit BMP DIB for universal Win32/tray/explorer support)
    // and 256 (PNG-in-ICO for crisp HiDPI Explorer & Discord thumbnails).
    let sizes: &[(u32, bool)] = &[(16, false), (32, false), (48, false), (256, true)];
    let mut images: Vec<(u32, Vec<u8>)> = Vec::with_capacity(sizes.len());

    for &(size, use_png) in sizes {
        let pixmap = render_doro_icon(size);
        let payload = if use_png {
            pixmap.encode_png().expect("encode icon png")
        } else {
            encode_bmp_dib_for_ico(&pixmap)
        };
        images.push((size, payload));
    }

    let ico_bytes = build_ico(&images);
    fs::write(&ico_path, &ico_bytes).expect("write doro.ico");

    let res_bytes = build_win32_res(&images);
    fs::write(&res_path, &res_bytes).expect("write doro.res");

    // lld-link natively consumes .res files and embeds RT_ICON, RT_GROUP_ICON, RT_VERSION into PE .rsrc.
    println!("cargo:rustc-link-arg={}", res_path.display());
}

fn render_doro_icon(size: u32) -> Pixmap {
    let hi_size = size * (128u32.div_ceil(size));
    let mut hi = Pixmap::new(hi_size, hi_size).unwrap();
    doro_model::Renderer::new(hi_size).icon(&mut hi);
    if size == hi_size { hi } else { downsample_box(&hi, size) }
}

fn downsample_box(src: &Pixmap, dst_size: u32) -> Pixmap {
    let mut dst = Pixmap::new(dst_size, dst_size).unwrap();
    let sw = src.width() as f32;
    let dw = dst_size as f32;
    let src_data = src.data();
    let dst_data = dst.data_mut();

    for dy in 0..dst_size {
        let sy0 = ((dy as f32) * sw / dw).floor() as u32;
        let sy1 = (((dy + 1) as f32) * sw / dw).ceil().min(sw) as u32;
        for dx in 0..dst_size {
            let sx0 = ((dx as f32) * sw / dw).floor() as u32;
            let sx1 = (((dx + 1) as f32) * sw / dw).ceil().min(sw) as u32;
            let mut r = 0u32;
            let mut g = 0u32;
            let mut b = 0u32;
            let mut a = 0u32;
            let mut count = 0u32;
            for sy in sy0..sy1.max(sy0 + 1) {
                for sx in sx0..sx1.max(sx0 + 1) {
                    let idx = ((sy * src.width() + sx) * 4) as usize;
                    r += src_data[idx] as u32;
                    g += src_data[idx + 1] as u32;
                    b += src_data[idx + 2] as u32;
                    a += src_data[idx + 3] as u32;
                    count += 1;
                }
            }
            let out_idx = ((dy * dst_size + dx) * 4) as usize;
            dst_data[out_idx] = (r / count) as u8;
            dst_data[out_idx + 1] = (g / count) as u8;
            dst_data[out_idx + 2] = (b / count) as u8;
            dst_data[out_idx + 3] = (a / count) as u8;
        }
    }
    dst
}

fn encode_bmp_dib_for_ico(pm: &Pixmap) -> Vec<u8> {
    let w = pm.width();
    let h = pm.height();
    let and_stride = ((w + 31) / 32) * 4;
    let xor_size = w * h * 4;
    let and_size = and_stride * h;
    let mut buf = Vec::with_capacity(40 + (xor_size + and_size) as usize);

    buf.extend_from_slice(&40u32.to_le_bytes());
    buf.extend_from_slice(&(w as i32).to_le_bytes());
    buf.extend_from_slice(&((h * 2) as i32).to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&32u16.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&(xor_size + and_size).to_le_bytes());
    buf.extend_from_slice(&0i32.to_le_bytes());
    buf.extend_from_slice(&0i32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());

    let data = pm.data();
    for y in (0..h).rev() {
        for x in 0..w {
            let idx = ((y * w + x) * 4) as usize;
            let a = data[idx + 3];
            let (r, g, b) = if a == 0 {
                (0, 0, 0)
            } else if a == 255 {
                (data[idx], data[idx + 1], data[idx + 2])
            } else {
                let af = a as f32 / 255.0;
                (
                    ((data[idx] as f32 / af).round().clamp(0.0, 255.0)) as u8,
                    ((data[idx + 1] as f32 / af).round().clamp(0.0, 255.0)) as u8,
                    ((data[idx + 2] as f32 / af).round().clamp(0.0, 255.0)) as u8,
                )
            };
            buf.push(b);
            buf.push(g);
            buf.push(r);
            buf.push(a);
        }
    }

    for y in (0..h).rev() {
        let mut row = vec![0u8; and_stride as usize];
        for x in 0..w {
            let idx = ((y * w + x) * 4) as usize;
            if data[idx + 3] < 16 {
                row[(x / 8) as usize] |= 1 << (7 - (x % 8));
            }
        }
        buf.extend_from_slice(&row);
    }

    buf
}

fn build_ico(images: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let count = images.len() as u16;
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());

    let mut offset = 6u32 + (count as u32) * 16;
    for (size, data) in images {
        let dim = if *size >= 256 { 0u8 } else { *size as u8 };
        out.push(dim);
        out.push(dim);
        out.push(0);
        out.push(0);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }

    for (_, data) in images {
        out.extend_from_slice(data);
    }
    out
}

fn build_win32_res(images: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();

    let empty_hdr: [u8; 32] = [
        0x00, 0x00, 0x00, 0x00,
        0x20, 0x00, 0x00, 0x00,
        0xFF, 0xFF, 0x00, 0x00,
        0xFF, 0xFF, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00,
        0x00, 0x00,
        0x00, 0x00,
        0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00,
    ];
    out.extend_from_slice(&empty_hdr);

    for (idx, (_, data)) in images.iter().enumerate() {
        append_res_entry(&mut out, 3, (idx + 1) as u16, 0x0409, data);
    }

    let mut grp = Vec::new();
    grp.extend_from_slice(&0u16.to_le_bytes());
    grp.extend_from_slice(&1u16.to_le_bytes());
    grp.extend_from_slice(&(images.len() as u16).to_le_bytes());
    for (idx, (size, data)) in images.iter().enumerate() {
        let dim = if *size >= 256 { 0u8 } else { *size as u8 };
        grp.push(dim);
        grp.push(dim);
        grp.push(0);
        grp.push(0);
        grp.extend_from_slice(&1u16.to_le_bytes());
        grp.extend_from_slice(&32u16.to_le_bytes());
        grp.extend_from_slice(&(data.len() as u32).to_le_bytes());
        grp.extend_from_slice(&((idx + 1) as u16).to_le_bytes());
    }
    append_res_entry(&mut out, 14, 1, 0x0409, &grp);

    let ver = build_version_info();
    append_res_entry(&mut out, 16, 1, 0x0409, &ver);

    out
}

fn append_res_entry(out: &mut Vec<u8>, res_type: u16, res_id: u16, lang: u16, data: &[u8]) {
    let header_size: u32 = 32;
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&header_size.to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&res_type.to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&res_id.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0x1030u16.to_le_bytes());
    out.extend_from_slice(&lang.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(data);
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

fn push_utf16_null(buf: &mut Vec<u8>, s: &str) {
    for u in s.encode_utf16() {
        buf.extend_from_slice(&u.to_le_bytes());
    }
    buf.extend_from_slice(&0u16.to_le_bytes());
}

fn pad4(buf: &mut Vec<u8>) {
    while buf.len() % 4 != 0 {
        buf.push(0);
    }
}

fn make_ver_node(
    key: &str,
    value_type: u16,
    value_len: u16,
    value: &[u8],
    children: &[Vec<u8>],
) -> Vec<u8> {
    let mut node = Vec::new();
    node.extend_from_slice(&0u16.to_le_bytes());
    node.extend_from_slice(&value_len.to_le_bytes());
    node.extend_from_slice(&value_type.to_le_bytes());
    push_utf16_null(&mut node, key);
    pad4(&mut node);
    node.extend_from_slice(value);
    pad4(&mut node);
    for ch in children {
        node.extend_from_slice(ch);
        pad4(&mut node);
    }
    let total = node.len() as u16;
    node[0..2].copy_from_slice(&total.to_le_bytes());
    node
}

fn make_string_entry(k: &str, v: &str) -> Vec<u8> {
    let mut val_bytes = Vec::new();
    push_utf16_null(&mut val_bytes, v);
    let val_words = (val_bytes.len() / 2) as u16;
    make_ver_node(k, 1, val_words, &val_bytes, &[])
}

fn build_version_info() -> Vec<u8> {
    let major = env!("CARGO_PKG_VERSION_MAJOR").parse::<u16>().unwrap();
    let minor = env!("CARGO_PKG_VERSION_MINOR").parse::<u16>().unwrap();
    let patch = env!("CARGO_PKG_VERSION_PATCH").parse::<u16>().unwrap();
    let version = format!("{major}.{minor}.{patch}.0");
    let description = format!("DoroCursor v{major}.{minor} - Original Doro 2.5D Desktop Cursor");
    let mut ffi = Vec::with_capacity(52);
    ffi.extend_from_slice(&0xFEEF04BDu32.to_le_bytes());
    ffi.extend_from_slice(&0x00010000u32.to_le_bytes());
    for _ in 0..2 { // FileVersion and ProductVersion
        ffi.extend_from_slice(&((major as u32) << 16 | minor as u32).to_le_bytes());
        ffi.extend_from_slice(&((patch as u32) << 16).to_le_bytes());
    }
    ffi.extend_from_slice(&0x0000003Fu32.to_le_bytes());
    ffi.extend_from_slice(&0u32.to_le_bytes());
    ffi.extend_from_slice(&0x00040004u32.to_le_bytes());
    ffi.extend_from_slice(&0x00000001u32.to_le_bytes());
    ffi.extend_from_slice(&0u32.to_le_bytes());
    ffi.extend_from_slice(&0u32.to_le_bytes());
    ffi.extend_from_slice(&0u32.to_le_bytes());

    let strings = vec![
        make_string_entry("CompanyName", "BBsouS"),
        make_string_entry("FileDescription", &description),
        make_string_entry("FileVersion", &version),
        make_string_entry("InternalName", "doro-cursor"),
        make_string_entry("LegalCopyright", "Copyright (c) 2026 BBsouS (PolyForm-Noncommercial-1.0.0)"),
        make_string_entry("OriginalFilename", "doro-cursor.exe"),
        make_string_entry("ProductName", "DoroCursor"),
        make_string_entry("ProductVersion", &version),
    ];
    let str_table = make_ver_node("040904B0", 1, 0, &[], &strings);
    let str_file_info = make_ver_node("StringFileInfo", 1, 0, &[], &[str_table]);

    let translation: [u8; 4] = [0x09, 0x04, 0xB0, 0x04];
    let var_node = make_ver_node("Translation", 0, 4, &translation, &[]);
    let var_file_info = make_ver_node("VarFileInfo", 1, 0, &[], &[var_node]);

    make_ver_node(
        "VS_VERSION_INFO",
        0,
        ffi.len() as u16,
        &ffi,
        &[str_file_info, var_file_info],
    )
}
