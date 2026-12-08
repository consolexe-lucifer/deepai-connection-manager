//! Application icon: a "proxy hop" mark rendered from code and converted into
//! a GDI icon. Two saved .ico files serve as tray images for dark/light tiles.

use std::mem::size_of;

use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, GetDIBits,
    GetObjectW, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HDC,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, GetIconInfo, LoadImageW, HICON, ICONINFO, IMAGE_ICON,
    LR_DEFAULTSIZE,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    /// Bright-on-dark tile: dark taskbar / dark UI.
    Dark,
    /// Neutral light tile: light taskbar / light UI.
    Light,
}

pub fn lerp(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

pub fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

/// Renders the icon at "size" pixels as straight BGRA (alpha in 4th byte).
pub fn render(size: u32, tile: Tile) -> Vec<u8> {
    let n = size as f32;
    let mut out = vec![0u8; (size * size * 4) as usize];
    let (top, bottom): ([f32; 3], [f32; 3]) = match tile {
        Tile::Dark => (
            [0x3A as f32, 0x43 as f32, 0x52 as f32],
            [0x11 as f32, 0x15 as f32, 0x1B as f32],
        ),
        Tile::Light => (
            [255.0, 255.0, 255.0],
            [0xE7 as f32, 0xEB as f32, 0xF0 as f32],
        ),
    };
    let radius = n * 0.24;
    // Slightly deeper mint than the UI accent so tiny taskbar sizes stay legible.
    let ring_a = [0x4F as f32, 0xCE as f32, 0xB4 as f32];
    let ring_b = [0xF6 as f32, 0xF8 as f32, 0xFB as f32];
    let link_color = [0xE4 as f32, 0xF5 as f32, 0xF1 as f32];
    for y in 0..size {
        for x in 0..size {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let mut color = [0.0f32; 3];
            let mut alpha = 0.0f32;
            if inside_round_rect(px, py, n, radius) {
                // Gentle top highlight keeps the tile from reading as flat black.
                let t = (py / n).clamp(0.0, 1.0);
                color = lerp(top, bottom, t * t);
                color = lerp(
                    color,
                    top,
                    0.35 * (1.0 - (px / n * 2.0 - 1.0).abs()).max(0.0) * (1.0 - t),
                );
                alpha = 1.0;
            }
            let a_center = (n * 0.345, n * 0.345);
            let b_center = (n * 0.655, n * 0.655);
            let ring_r = n * 0.140;
            let ring_w = (n * 0.098).max(1.6);
            let hit_a = ring_distance(px, py, a_center, ring_r, ring_w);
            let hit_b = ring_distance(px, py, b_center, ring_r, ring_w);
            if hit_a > 0.0 {
                color = lerp(color, ring_a, hit_a);
            }
            if hit_b > 0.0 {
                color = lerp(color, ring_b, hit_b);
            }
            let link = link_coverage(px, py, a_center, b_center, (n * 0.050).max(1.2));
            if link > 0.0 {
                color = lerp(color, link_color, link);
            }
            alpha = clamp01(alpha.max(hit_a.max(hit_b)).max(link));
            let idx = ((y * size + x) * 4) as usize;
            out[idx] = color[2].clamp(0.0, 255.0) as u8;
            out[idx + 1] = color[1].clamp(0.0, 255.0) as u8;
            out[idx + 2] = color[0].clamp(0.0, 255.0) as u8;
            out[idx + 3] = (alpha * 255.0).round() as u8;
        }
    }
    out
}

fn inside_round_rect(px: f32, py: f32, n: f32, radius: f32) -> bool {
    if px < 0.0 || py < 0.0 || px > n || py > n {
        return false;
    }
    if (px >= radius && px <= n - radius) || (py >= radius && py <= n - radius) {
        return true;
    }
    let cx = px.clamp(radius, n - radius);
    let cy = py.clamp(radius, n - radius);
    let dx = px - cx;
    let dy = py - cy;
    dx * dx + dy * dy <= radius * radius
}

/// Soft coverage of a ring band, 0..1.
fn ring_distance(px: f32, py: f32, center: (f32, f32), radius: f32, width: f32) -> f32 {
    let dx = px - center.0;
    let dy = py - center.1;
    let dist = (dx * dx + dy * dy).sqrt();
    let band = (dist - radius).abs();
    clamp01(width * 0.5 + 0.5 - band)
}

fn link_coverage(px: f32, py: f32, a: (f32, f32), b: (f32, f32), width: f32) -> f32 {
    let vx = b.0 - a.0;
    let vy = b.1 - a.1;
    let len2 = (vx * vx + vy * vy).max(1e-6);
    let t = clamp01(((px - a.0) * vx + (py - a.1) * vy) / len2);
    let cx = a.0 + vx * t;
    let cy = a.1 + vy * t;
    let dist = ((px - cx) * (px - cx) + (py - cy) * (py - cy)).sqrt();
    clamp01(width * 0.5 + 0.5 - dist)
}

fn header_bytes(header: &BITMAPINFOHEADER) -> &[u8] {
    unsafe {
        std::slice::from_raw_parts(
            header as *const BITMAPINFOHEADER as *const u8,
            size_of::<BITMAPINFOHEADER>(),
        )
    }
}

pub fn write_ico(path: &std::path::Path, sizes: &[u32], tile: Tile) -> std::io::Result<()> {
    let mut images: Vec<(u32, Vec<u8>)> = Vec::new();
    for &size in sizes {
        let rgba = render(size, tile);
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size as i32,
            biHeight: (size * 2) as i32,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        let mut data = header_bytes(&header).to_vec();
        for y in (0..size).rev() {
            for x in 0..size {
                let idx = ((y * size + x) * 4) as usize;
                let a = rgba[idx + 3] as u32;
                let b = rgba[idx] as u32 * a / 255;
                let g = rgba[idx + 1] as u32 * a / 255;
                let r = rgba[idx + 2] as u32 * a / 255;
                data.push(b as u8);
                data.push(g as u8);
                data.push(r as u8);
                data.push(a as u8);
            }
        }
        let mask_row = ((size + 31) / 32 * 4) as usize;
        for y in (0..size).rev() {
            let mut row = vec![0u8; mask_row];
            for x in 0..size {
                let idx = ((y * size + x) * 4) as usize;
                if rgba[idx + 3] < 128 {
                    row[(x / 8) as usize] |= 0x80 >> (x % 8);
                }
            }
            data.extend_from_slice(&row);
        }
        images.push((size, data));
    }
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len() as u32;
    for (size, data) in &images {
        let dim = if *size >= 256 { 0 } else { *size as u8 };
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
        out.extend_from_slice(&data);
    }
    std::fs::write(path, out)
}

/// Converts straight BGRA pixels into an HICON.
pub fn icon_from_pixels(pixels: &[u8], size: u32) -> Option<HICON> {
    let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = size as i32;
    info.bmiHeader.biHeight = -(size as i32);
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = BI_RGB;
    let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
    let owner_dc = unsafe { CreateCompatibleDC(std::ptr::null_mut()) };
    let dc: HDC = if owner_dc.is_null() {
        unsafe { GetDC(std::ptr::null_mut()) }
    } else {
        owner_dc
    };
    let bitmap = unsafe {
        CreateDIBSection(
            dc,
            &info,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        )
    };
    if owner_dc.is_null() {
        unsafe { windows_sys::Win32::Graphics::Gdi::ReleaseDC(std::ptr::null_mut(), dc) };
    } else {
        unsafe { DeleteDC(owner_dc) };
    }
    if bitmap.is_null() || bits.is_null() {
        return None;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u8, pixels.len());
    }
    let mask_bits = vec![0u8; ((size + 31) / 32 * 4 * size) as usize];
    let mask = unsafe {
        CreateBitmap(
            size as i32,
            size as i32,
            1,
            1,
            mask_bits.as_ptr() as *const std::ffi::c_void,
        )
    };
    let icon_info = ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask,
        hbmColor: bitmap,
    };
    let icon = unsafe { CreateIconIndirect(&icon_info) };
    unsafe {
        DeleteObject(mask as *mut std::ffi::c_void);
        DeleteObject(bitmap as *mut std::ffi::c_void);
    }
    if icon.is_null() {
        None
    } else {
        Some(icon)
    }
}

#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn destroy(icon: HICON) {
    if !icon.is_null() {
        unsafe {
            DestroyIcon(icon);
        }
    }
}

/// Loads the embedded multi-size icon from the executable resources.
pub fn app_icon() -> HICON {
    let embedded = unsafe {
        LoadImageW(
            windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()),
            1usize as *const u16,
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE,
        ) as HICON
    };
    if !embedded.is_null() {
        embedded
    } else {
        icon_from_pixels(&render(32, Tile::Dark), 32).unwrap_or(std::ptr::null_mut())
    }
}

/// Reads back the pixels of a window icon (used for the header mark).
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn icon_pixels(icon: HICON) -> Option<(Vec<u8>, u32, u32)> {
    let mut info: ICONINFO = unsafe { std::mem::zeroed() };
    if unsafe { GetIconInfo(icon, &mut info) } == 0 {
        return None;
    }
    let result = unsafe {
        let mut bm: BITMAP = std::mem::zeroed();
        GetObjectW(
            info.hbmColor as *mut std::ffi::c_void,
            size_of::<BITMAP>() as i32,
            &mut bm as *mut BITMAP as *mut std::ffi::c_void,
        );
        let w = bm.bmWidth.max(0) as u32;
        let h = bm.bmHeight.max(0) as u32;
        if w == 0 || h == 0 || w > 512 || h > 512 {
            None
        } else {
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = w as i32;
            bi.bmiHeader.biHeight = -(h as i32);
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            bi.bmiHeader.biCompression = BI_RGB;
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            let mut pixels = vec![0u8; (w * h * 4) as usize];
            let lines = GetDIBits(
                dc,
                info.hbmColor,
                0,
                h,
                pixels.as_mut_ptr() as *mut std::ffi::c_void,
                &mut bi,
                DIB_RGB_COLORS,
            );
            DeleteDC(dc);
            if lines == 0 {
                None
            } else {
                Some((pixels, w, h))
            }
        }
    };
    unsafe {
        DeleteObject(info.hbmColor as *mut std::ffi::c_void);
        DeleteObject(info.hbmMask as *mut std::ffi::c_void);
    }
    result
}
