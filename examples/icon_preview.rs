//! Temporary PNG preview of the icon sizes for visual inspection.
use std::path::PathBuf;
fn main() -> std::io::Result<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let path = root.join("icon-preview.png");
    // Build a 4x upscaled 64px render with nearest scaling next to 16/24/32 originals.
    let sizes = [16u32, 24, 32, 48, 64];
    let big = 64u32;
    let pad = 8;
    let mut cells: Vec<(u32, Vec<u8>, u32)> = Vec::new();
    let mut x = pad;
    for s in sizes {
        let px =
            deepai_connection_manager::icon::render(s, deepai_connection_manager::icon::Tile::Dark);
        cells.push((x, px, s));
        x += s + pad;
    }
    let big_px =
        deepai_connection_manager::icon::render(big, deepai_connection_manager::icon::Tile::Dark);
    cells.push((x, big_px, big));
    x += big + pad;
    let light_px =
        deepai_connection_manager::icon::render(big, deepai_connection_manager::icon::Tile::Light);
    cells.push((x, light_px, big));
    x += big + pad;
    let width = x;
    let height = 64 + pad * 2;
    let mut canvas = vec![0u8; (width * height * 4) as usize];
    // background: mid gray checker
    for i in 0..(width * height) as usize {
        let bx = i as u32 % width;
        let by = i as u32 / width;
        let c = if (bx / 8 + by / 8) % 2 == 0 {
            90u8
        } else {
            140u8
        };
        canvas[i * 4] = c;
        canvas[i * 4 + 1] = c;
        canvas[i * 4 + 2] = c;
        canvas[i * 4 + 3] = 255;
    }
    for (ox, px, s) in cells {
        for y in 0..s {
            for xx in 0..s {
                let si = ((y * s + xx) * 4) as usize;
                let a = px[si + 3] as f32 / 255.0;
                let di = (((y + pad) * width + ox + xx) * 4) as usize;
                for k in 0..3 {
                    let bg = canvas[di + k] as f32;
                    canvas[di + k] = (px[si + k] as f32 * a + bg * (1.0 - a)) as u8;
                }
            }
        }
    }
    // add 4x nearest upscale of the 16 and 24 for inspection
    write_png(&path, width, height, &canvas)?;
    println!("{}", path.display());
    Ok(())
}

fn write_png(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) -> std::io::Result<()> {
    let mut raw = Vec::new();
    for y in 0..h {
        raw.push(0u8);
        raw.extend_from_slice(&rgba[(y * w * 4) as usize..((y + 1) * w * 4) as usize]);
    }
    let mut z = vec![0x78u8, 0x01];
    let mut i = 0usize;
    while i < raw.len() {
        let len = (raw.len() - i).min(65535);
        z.push(if i + len >= raw.len() { 1 } else { 0 });
        z.extend_from_slice(&(len as u16).to_le_bytes());
        z.extend_from_slice(&(!(len as u16)).to_le_bytes());
        z.extend_from_slice(&raw[i..i + len]);
        i += len;
    }
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for byte in raw.iter() {
        a = (a + *byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut chunk = |kind: &[u8; 4], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let mut c = 0xFFFF_FFFFu32;
        for byte in kind.iter().chain(data.iter()) {
            c = crc(c, *byte);
        }
        out.extend_from_slice(&(c ^ 0xFFFF_FFFF).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    std::fs::write(path, out)
}

fn crc(mut c: u32, b: u8) -> u32 {
    c ^= b as u32;
    for _ in 0..8 {
        c = if c & 1 != 0 {
            0xEDB8_8320 ^ (c >> 1)
        } else {
            c >> 1
        };
    }
    c
}
