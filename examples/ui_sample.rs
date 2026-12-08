//! Temporary visual sample of the main surface (validates text rendering).
#![allow(dead_code)]
use std::path::PathBuf;

use deepai_connection_manager::ui::paint::{argb, Align, GdiPlus, GradientStop, RectF, TextStyle};
use deepai_connection_manager::ui::theme::{dark, light, Palette};

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    fn CreateDIBSection(
        hdc: *mut core::ffi::c_void,
        bmi: *const Bmi,
        usage: u32,
        bits: *mut *mut core::ffi::c_void,
        section: *mut core::ffi::c_void,
        offset: u32,
    ) -> *mut core::ffi::c_void;
    fn SelectObject(
        hdc: *mut core::ffi::c_void,
        obj: *mut core::ffi::c_void,
    ) -> *mut core::ffi::c_void;
    fn DeleteObject(obj: *mut core::ffi::c_void) -> i32;
    fn DeleteDC(hdc: *mut core::ffi::c_void) -> i32;
    fn SetBkMode(hdc: *mut core::ffi::c_void, mode: i32) -> i32;
}

#[repr(C)]
struct Size {
    cx: i32,
    cy: i32,
}
#[repr(C)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateFontW(
        h: i32,
        w: i32,
        esc: i32,
        ori: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike: u32,
        charset: u32,
        outprec: u32,
        clipprec: u32,
        quality: u32,
        pitch: u32,
        face: *const u16,
    ) -> *mut core::ffi::c_void;
    fn SetTextColor(hdc: *mut core::ffi::c_void, color: u32) -> u32;
    fn ExtTextOutW(
        hdc: *mut core::ffi::c_void,
        x: i32,
        y: i32,
        options: u32,
        rect: *const Rect,
        text: *const u16,
        count: u32,
        dx: *const i32,
    ) -> i32;
}

#[repr(C)]
struct Bmi {
    header: [u32; 10],
    colors: [u32; 3],
}

fn main() -> std::io::Result<()> {
    eprintln!("start");
    let gp = GdiPlus::start().expect("gdiplus");
    eprintln!("started");
    let fonts = gp.fonts().expect("fonts");
    eprintln!("fonts {}", fonts.ui_name);
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for (mode, name) in [(light(), "preview-light.png"), (dark(), "preview-dark.png")] {
        let w = 480u32;
        let h = 528u32;
        let mut bmi = Bmi {
            header: [0; 10],
            colors: [0; 3],
        };
        bmi.header[0] = 40;
        bmi.header[1] = w;
        bmi.header[2] = h;
        bmi.header[3] = 1 | (32 << 16);
        bmi.header[5] = 1;
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let dc = unsafe { CreateCompatibleDC(std::ptr::null_mut()) };
        let bmp = unsafe { CreateDIBSection(dc, &bmi, 0, &mut bits, std::ptr::null_mut(), 0) };
        eprintln!("dib {:?}", bits);
        unsafe {
            SelectObject(dc, bmp);
            SetBkMode(dc, 1)
        };
        let pixels =
            unsafe { std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize) };
        for y in 0..h {
            for x in 0..w {
                if ((y * w + x) * 4 + 3) as usize >= (w * h * 4) as usize {
                    panic!("overflow at {} {} {}", x, y, w * h * 4);
                }
                let c: u8 = if ((x / 12) + (y / 12)) % 2 == 0 {
                    205
                } else {
                    235
                };
                let i = ((y * w + x) * 4) as usize;
                pixels[i] = c;
                pixels[i + 1] = c;
                pixels[i + 2] = c;
                pixels[i + 3] = 255;
            }
        }
        eprintln!("surface");
        {
            let mut p = gp
                .ui_surface(dc, w as f32, h as f32, &fonts)
                .expect("surface");
            eprintln!("painter");
            p.debug_probe("Проверка Probe 13px");
            let t0 = "Подключено";
            let t1 = "проверка текста GDI+ 13px";
            eprintln!(
                "gdiplus {:?} {:?}",
                &p.text(
                    t0,
                    RectF::new(120.0, 180.0, 300.0, 24.0),
                    TextStyle::new(13.0, true, argb(0, 0, 0, 255))
                ),
                p.text(
                    t1,
                    RectF::new(120.0, 200.0, 300.0, 24.0),
                    TextStyle::new(13.0, false, argb(0, 0, 255, 255))
                )
            );
            p.text(
                t1,
                RectF::new(120.0, 220.0, 300.0, 24.0),
                TextStyle::new(13.0, true, argb(0, 0, 0, 255)),
            );
            p.text(
                "Проверка текста GDI+ 13px",
                RectF::new(40.0, 320.0, 400.0, 24.0),
                TextStyle::new(13.0, true, 0xFF0000),
            );
            p.text(
                "проверка текста GDI+ 13px",
                RectF::new(40.0, 340.0, 400.0, 24.0),
                TextStyle::new(13.0, false, 0x0000FF),
            );
            draw(&mut p, &mode);
            p.text(
                "Проверка текста GDI+ 13px",
                RectF::new(40.0, 320.0, 400.0, 24.0),
                TextStyle::new(13.0, true, 0xFF0000),
            );
            p.text(
                "проверка текста GDI+ 13px",
                RectF::new(40.0, 340.0, 400.0, 24.0),
                TextStyle::new(13.0, false, 0x0000FF),
            );
            match mode.mode {
                deepai_connection_manager::ui::theme::Mode::Light => {
                    let text: Vec<u16> = "Тест текста 13px Полужирный".encode_utf16().collect();
                    let hfont = unsafe {
                        CreateFontW(
                            -17,
                            0,
                            0,
                            0,
                            700,
                            0,
                            0,
                            0,
                            1,
                            0,
                            0,
                            5,
                            0,
                            wide("Segoe UI").as_ptr(),
                        )
                    };
                    unsafe {
                        let old = SelectObject(dc, hfont);
                        SetBkMode(dc, 1);
                        SetTextColor(dc, 0x00000000);
                        ExtTextOutW(
                            dc,
                            40,
                            300,
                            0,
                            std::ptr::null(),
                            text.as_ptr(),
                            text.len() as u32,
                            std::ptr::null(),
                        );
                        SelectObject(dc, old);
                        DeleteObject(hfont);
                    };
                }
                _ => {}
            }
            eprintln!("drawn");
        }
        let tmp: Vec<u8> = pixels.to_vec();
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
            }
        }
        eprintln!("alpha-sample {}", tmp[3]);
        for (i, c) in pixels.iter_mut().enumerate() {
            *c = vflip(&tmp, i, w, h);
        }
        png::write(&root.join(name), w, h, pixels)?;
        unsafe {
            DeleteObject(bmp);
            DeleteDC(dc);
        }
    }
    let _ = (
        argb(0, 0, 0, 0),
        Align::Start,
        GradientStop {
            at: 0.0,
            color: [0.0; 4],
        },
    );
    Ok(())
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn text(
    p: &mut deepai_connection_manager::ui::paint::Painter,
    s: &str,
    x: f32,
    y: f32,
    size: f32,
    bold: bool,
    color: u32,
    align: Align,
    width: f32,
) {
    p.text(
        s,
        RectF::new(x, y, width, size * 2.0),
        TextStyle::new(size, bold, color).align(align),
    );
}

fn draw(p: &mut deepai_connection_manager::ui::paint::Painter, t: &Palette) {
    let panel = RectF::new(16.0, 16.0, 448.0, 496.0);
    eprintln!("a");
    p.fill_round_rect(panel, 26.0, argb(10, 20, 30, 255));
    eprintln!("b");
    p.fill_round_rect_gradient(
        panel,
        26.0,
        &[
            GradientStop {
                at: 0.0,
                color: t.panel_top,
            },
            GradientStop {
                at: 1.0,
                color: t.panel_bottom,
            },
        ],
    );
    eprintln!("c");
    p.stroke_round_rect(panel.inset(0.5, 0.5), 26.0, 1.0, t.panel_border);
    eprintln!("d");
    p.shadow(
        RectF::new(panel.x, panel.y + 6.0, panel.w, panel.h),
        26.0,
        18.0,
        t.shadow,
    );
    p.fill_round_rect_gradient(
        panel,
        26.0,
        &[
            GradientStop {
                at: 0.0,
                color: t.panel_top,
            },
            GradientStop {
                at: 1.0,
                color: t.panel_bottom,
            },
        ],
    );
    p.stroke_round_rect(panel.inset(0.5, 0.5), 26.0, 1.0, t.panel_border);
    eprintln!("e");
    // header
    p.fill_round_rect(
        RectF::new(40.0, 34.0, 26.0, 26.0),
        7.0,
        if t.is_dark() {
            argb(0x2A, 0x31, 0x3C, 255)
        } else {
            argb(0x22, 0x27, 0x2F, 255)
        },
    );
    p.fill_ellipse(
        RectF::new(46.0, 40.0, 7.0, 7.0),
        argb(0x4F, 0xCE, 0xB4, 255),
    );
    p.fill_ellipse(
        RectF::new(55.0, 49.0, 7.0, 7.0),
        argb(0xF6, 0xF8, 0xFB, 255),
    );
    p.line(
        51.0,
        45.0,
        57.0,
        51.0,
        2.0,
        argb(0xE4, 0xF5, 0xF1, 255),
        true,
    );
    eprintln!("f");
    text(
        p,
        "DeepAI Connection Manager",
        74.0,
        38.0,
        13.0,
        true,
        t.text,
        Align::Start,
        300.0,
    );
    eprintln!("g");
    p.fill_round_rect(RectF::new(412.0, 34.0, 28.0, 28.0), 14.0, t.icon_button);
    text(
        p,
        "6",
        419.0,
        38.0,
        12.0,
        false,
        t.text_secondary,
        Align::Start,
        20.0,
    );

    // status row
    p.fill_ellipse(RectF::new(41.0, 75.0, 7.0, 7.0), t.success);
    text(
        p,
        "Подключено",
        56.0,
        72.0,
        11.5,
        true,
        t.text,
        Align::Start,
        200.0,
    );
    text(
        p,
        "ранее в 12:40",
        416.0,
        72.0,
        10.5,
        false,
        t.text_tertiary,
        Align::End,
        200.0,
    );

    // profile card
    let card = RectF::new(40.0, 106.0, 400.0, 92.0);
    p.fill_round_rect(card, 18.0, t.card);
    p.stroke_round_rect(card.inset(0.5, 0.5), 18.0, 1.0, t.card_border);
    text(
        p,
        "АКТИВНЫЙ ПРОФИЛЬ",
        60.0,
        122.0,
        9.5,
        true,
        t.text_tertiary,
        Align::Start,
        240.0,
    );
    text(
        p,
        "Япония · Node Proxy",
        60.0,
        140.0,
        16.0,
        true,
        t.text,
        Align::Start,
        300.0,
    );
    let mono = t.text_secondary;
    p.text_mono(
        "198.51.100.42:8080",
        RectF::new(60.0, 166.0, 300.0, 20.0),
        TextStyle::new(11.5, false, mono),
    );
    text(
        p,
        "9",
        410.0,
        148.0,
        12.0,
        false,
        t.text_tertiary,
        Align::Start,
        20.0,
    );

    // divider
    p.fill_rect(RectF::new(40.0, 210.0, 400.0, 1.0), t.hairline);

    // metrics
    let cols = [40.0, 173.0, 306.0];
    let labels = ["ВЫХОДНОЙ IP", "ЛОКАЦИЯ", "ЗАДЕРЖКА"];
    let values = ["198.51.100.42", "Токио", "184 мс"];
    for i in 0..3 {
        text(
            p,
            labels[i],
            cols[i],
            222.0,
            9.5,
            true,
            t.text_tertiary,
            Align::Start,
            130.0,
        );
        text(
            p,
            values[i],
            cols[i],
            239.0,
            13.5,
            true,
            t.text,
            Align::Start,
            130.0,
        );
    }
    text(
        p,
        "NTT Communications · AS4713",
        40.0,
        268.0,
        11.0,
        false,
        t.text_secondary,
        Align::Start,
        400.0,
    );

    // primary + secondary buttons
    let primary = RectF::new(40.0, 320.0, 400.0, 46.0);
    p.fill_round_rect_gradient(
        primary,
        14.0,
        &[
            GradientStop {
                at: 0.0,
                color: crate::rgba(t.primary_from),
            },
            GradientStop {
                at: 1.0,
                color: crate::rgba(t.primary_to),
            },
        ],
    );
    text(
        p,
        "Запустить DeepAI Code",
        40.0,
        335.0,
        13.5,
        true,
        t.primary_text,
        Align::Center,
        400.0,
    );
    let secondary = RectF::new(40.0, 372.0, 400.0, 34.0);
    p.fill_round_rect(secondary, 12.0, t.hover_ghost);
    text(
        p,
        "Проверить прокси",
        40.0,
        381.0,
        12.0,
        false,
        t.ghost_text,
        Align::Center,
        400.0,
    );

    p.fill_rect(RectF::new(40.0, 436.0, 400.0, 1.0), t.hairline);
    p.fill_ellipse(RectF::new(41.0, 454.0, 6.0, 6.0), t.success);
    text(
        p,
        "DeepAI Code запущен",
        55.0,
        450.0,
        11.5,
        false,
        t.text_secondary,
        Align::Start,
        300.0,
    );
    text(
        p,
        "v1.0.0",
        440.0,
        451.0,
        10.0,
        false,
        t.text_tertiary,
        Align::End,
        60.0,
    );
}

fn rgba(c: u32) -> [f32; 4] {
    [
        ((c >> 16) & 0xFF) as f32,
        ((c >> 8) & 0xFF) as f32,
        (c & 0xFF) as f32,
        ((c >> 24) & 0xFF) as f32 / 255.0,
    ]
}

fn vflip(src: &[u8], i: usize, w: u32, h: u32) -> u8 {
    let p = i / 4;
    let c = i % 4;
    let x = p as u32 % w;
    let y = p as u32 / w;
    src[(((h - 1 - y) * w + x) * 4 + c as u32) as usize]
}

mod png {
    pub fn write(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) -> std::io::Result<()> {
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
        let mut chunk = |kind: &[u8; 4], data: &[u8], out: &mut Vec<u8>| {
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
        chunk(b"IHDR", &ihdr, &mut out);
        chunk(b"IDAT", &z, &mut out);
        chunk(b"IEND", &[], &mut out);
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
}
