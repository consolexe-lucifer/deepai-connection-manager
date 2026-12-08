//! Minimal GDI+ flat-API bindings and a small painter used for the whole UI.
//! Everything is drawn per pixel into a straight-alpha BGRA DIB that callers
//! premultiply before UpdateLayeredWindow (real shadow, rounded corners).
//! A GDI text pass runs first so small sizes use ClearType-quality grayscale.

use std::ffi::c_void;
use std::rc::Rc;

#[allow(non_camel_case_types)]
type Status = i32;

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w * 0.5, self.y + self.h * 0.5)
    }

    pub fn inset(&self, dx: f32, dy: f32) -> RectF {
        RectF::new(
            self.x + dx,
            self.y + dy,
            (self.w - 2.0 * dx).max(0.0),
            (self.h - 2.0 * dy).max(0.0),
        )
    }

    pub fn shrink(&self, d: f32) -> RectF {
        self.inset(d, d)
    }

    pub fn offset(&self, dx: f32, dy: f32) -> RectF {
        RectF::new(self.x + dx, self.y + dy, self.w, self.h)
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.right() && y < self.bottom()
    }

    pub fn union(&self, other: &RectF) -> RectF {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        let r = self.right().max(other.right());
        let b = self.bottom().max(other.bottom());
        RectF::new(x, y, r - x, b - y)
    }
}

type GpGraphics = *mut c_void;
type GpBrush = *mut c_void;
type GpPath = *mut c_void;
type GpPen = *mut c_void;
type GpFont = *mut c_void;
type GpFontFamily = *mut c_void;
type GpStringFormat = *mut c_void;

#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(
        token: *mut usize,
        input: *const GdiplusStartupInput,
        output: *mut c_void,
    ) -> Status;
    fn GdiplusShutdown(token: usize);
    fn GdipCreateFromHDC(hdc: *mut c_void, graphics: *mut GpGraphics) -> Status;
    fn GdipDeleteGraphics(graphics: GpGraphics) -> Status;
    fn GdipCreateSolidFill(argb: u32, brush: *mut GpBrush) -> Status;
    fn GdipDeleteBrush(brush: GpBrush) -> Status;
    fn GdipCreatePen1(argb: u32, width: f32, unit: i32, pen: *mut GpPen) -> Status;
    fn GdipDeletePen(pen: GpPen) -> Status;
    fn GdipSetPenLineCap197819(pen: GpPen, start_cap: i32, end_cap: i32, dash_cap: i32) -> Status;
    fn GdipCreatePath(fill_mode: i32, path: *mut GpPath) -> Status;
    fn GdipDeletePath(path: GpPath) -> Status;
    fn GdipStartPathFigure(path: GpPath) -> Status;
    fn GdipClosePathFigure(path: GpPath) -> Status;
    fn GdipAddPathLine(path: GpPath, x1: f32, y1: f32, x2: f32, y2: f32) -> Status;
    fn GdipAddPathArc(
        path: GpPath,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        start_angle: f32,
        sweep_angle: f32,
    ) -> Status;
    fn GdipAddPathRectangle(path: GpPath, x: f32, y: f32, width: f32, height: f32) -> Status;
    fn GdipFillEllipse(
        graphics: GpGraphics,
        brush: GpBrush,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) -> Status;
    fn GdipDrawLine(graphics: GpGraphics, pen: GpPen, x1: f32, y1: f32, x2: f32, y2: f32)
        -> Status;
    fn GdipDrawPath(graphics: GpGraphics, pen: GpPen, path: GpPath) -> Status;
    fn GdipCreateFontFamilyFromName(
        name: *const u16,
        collection: *mut c_void,
        family: *mut GpFontFamily,
    ) -> Status;
    fn GdipDeleteFontFamily(family: GpFontFamily) -> Status;
    fn GdipCreateFont(
        family: GpFontFamily,
        em_size: f32,
        style: i32,
        unit: i32,
        font: *mut GpFont,
    ) -> Status;
    fn GdipDeleteFont(font: GpFont) -> Status;
    fn GdipCreateStringFormat(flags: i32, language: u16, format: *mut GpStringFormat) -> Status;
    fn GdipDeleteStringFormat(format: GpStringFormat) -> Status;
    fn GdipSetStringFormatAlign(format: GpStringFormat, align: i32) -> Status;
    fn GdipSetStringFormatLineAlign(format: GpStringFormat, align: i32) -> Status;
    fn GdipSetStringFormatTrimming(format: GpStringFormat, trimming: i32) -> Status;
    fn GdipSetStringFormatFlags(format: GpStringFormat, flags: i32) -> Status;
    fn GdipDrawString(
        graphics: GpGraphics,
        string: *const u16,
        length: i32,
        font: GpFont,
        layout: *const RectF,
        format: GpStringFormat,
        brush: GpBrush,
    ) -> Status;
    fn GdipMeasureString(
        graphics: GpGraphics,
        string: *const u16,
        length: i32,
        font: GpFont,
        layout: *const RectF,
        format: GpStringFormat,
        bounding_box: *mut RectF,
        codepoints_fitted: *mut i32,
        lines_fitted: *mut i32,
    ) -> Status;
    fn GdipSetSmoothingMode(graphics: GpGraphics, mode: i32) -> Status;
    fn GdipSetTextRenderingHint(graphics: GpGraphics, hint: i32) -> Status;
    fn GdipSetPixelOffsetMode(graphics: GpGraphics, mode: i32) -> Status;
    fn GdipSetCompositingMode(graphics: GpGraphics, mode: i32) -> Status;
    fn GdipCreateRegionPath(path: GpPath, region: *mut *mut c_void) -> Status;
    fn GdipDeleteRegion(region: *mut c_void) -> Status;
    fn GdipFillRegion(graphics: GpGraphics, brush: GpBrush, region: *mut c_void) -> Status;
    fn GdipSetClipRegion(graphics: GpGraphics, region: *mut c_void, mode: i32) -> Status;
    fn GdipSaveGraphics(graphics: GpGraphics, state: *mut i32) -> Status;
    fn GdipRestoreGraphics(graphics: GpGraphics, state: i32) -> Status;
}

#[repr(C)]
struct GdiplusStartupInput {
    gdiplus_version: u32,
    debug_event_callback: *mut c_void,
    debug_event_callback_data: *mut c_void,
    suppress_background_thread: i32,
    suppress_external_codecs: i32,
}

const UNIT_PIXEL: i32 = 2;
const FILL_MODE_WINDING: i32 = 1;
const SMOOTHING_ANTIALIAS: i32 = 4;
const PIXEL_OFFSET_HALF: i32 = 3;
const COMPOSITING_OVER: i32 = 0;
const FORMAT_ALIGN_CENTER: i32 = 1;
const FORMAT_ALIGN_FAR: i32 = 2;
const LINE_ALIGN_NEAR: i32 = 0;
const TRIM_NONE: i32 = 0;
/// StringFormatFlags.NoWrap | NoClip
const FORMAT_FLAGS: i32 = 0x1000 | 0x4000;
const FONT_STYLE_REGULAR: i32 = 0;
const FONT_STYLE_BOLD: i32 = 1;
const LINE_CAP_ROUND: i32 = 2;
const LINE_CAP_FLAT: i32 = 0;
const DASH_CAP_ROUND: i32 = 3;
const CLIP_INTERSECT: i32 = 1;

/// Usable ClearType-capable text fonts, from the document-quality down to the
/// always-present legacy font so every Windows install has a working painter.
pub const UI_FONT_CHAIN: [&str; 6] = [
    "Segoe UI Variable Text",
    "Segoe UI",
    "Tahoma",
    "Verdana",
    "Arial",
    "Microsoft Sans Serif",
];
pub const MONO_FONT_CHAIN: [&str; 4] = ["Cascadia Mono", "Consolas", "Courier New", "Segoe UI"];

pub fn argb(r: u8, g: u8, b: u8, a: u8) -> u32 {
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}

pub struct GdiPlus {
    token: usize,
}

impl GdiPlus {
    pub fn start() -> Option<Self> {
        let input = GdiplusStartupInput {
            gdiplus_version: 1,
            debug_event_callback: std::ptr::null_mut(),
            debug_event_callback_data: std::ptr::null_mut(),
            suppress_background_thread: 1,
            suppress_external_codecs: 1,
        };
        let mut token = 0usize;
        let status = unsafe { GdiplusStartup(&mut token, &input, std::ptr::null_mut()) };
        if status != 0 {
            return None;
        }
        Some(Self { token })
    }

    fn family(name: &str) -> Option<GpFontFamily> {
        let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let mut family: GpFontFamily = std::ptr::null_mut();
        let status = unsafe {
            GdipCreateFontFamilyFromName(wide.as_ptr(), std::ptr::null_mut(), &mut family)
        };
        if status != 0 || family.is_null() {
            return None;
        }
        Some(family)
    }

    fn create_format(&self, align: i32, line_align: i32, flags: i32) -> Option<GpStringFormat> {
        let mut format: GpStringFormat = std::ptr::null_mut();
        if unsafe { GdipCreateStringFormat(flags, 0, &mut format) } != 0 || format.is_null() {
            return None;
        }
        unsafe {
            GdipSetStringFormatAlign(format, align);
            GdipSetStringFormatLineAlign(format, line_align);
            GdipSetStringFormatTrimming(format, TRIM_NONE);
            GdipSetStringFormatFlags(format, flags);
        }
        Some(format)
    }
}

impl Drop for GdiPlus {
    fn drop(&mut self) {
        unsafe { GdiplusShutdown(self.token) };
    }
}

/// Font families resolved once and shared by measurement and drawing.
pub struct Fonts {
    family: GpFontFamily,
    family_mono: GpFontFamily,
    pub ui_name: &'static str,
    pub mono_name: &'static str,
    sf_typographic: GpStringFormat,
    sf_center: GpStringFormat,
    sf_end: GpStringFormat,
    sf_measure: GpStringFormat,
}

impl Drop for Fonts {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteFontFamily(self.family);
            if !self.family_mono.is_null() {
                GdipDeleteFontFamily(self.family_mono);
            }
            for sf in [
                self.sf_typographic,
                self.sf_center,
                self.sf_end,
                self.sf_measure,
            ] {
                if !sf.is_null() {
                    GdipDeleteStringFormat(sf);
                }
            }
        }
    }
}

impl GdiPlus {
    pub fn fonts(&self) -> Option<Fonts> {
        let mut family = std::ptr::null_mut();
        let mut ui_name = "";
        for name in UI_FONT_CHAIN {
            if let Some(found) = Self::family(name) {
                family = found;
                ui_name = name;
                break;
            }
        }
        if family.is_null() {
            return None;
        }
        let mut family_mono = std::ptr::null_mut();
        let mut mono_name = ui_name;
        for name in MONO_FONT_CHAIN {
            if let Some(found) = Self::family(name) {
                family_mono = found;
                mono_name = name;
                break;
            }
        }
        let sf_typographic = self.create_format(0, LINE_ALIGN_NEAR, FORMAT_FLAGS)?;
        let sf_center = self.create_format(FORMAT_ALIGN_CENTER, LINE_ALIGN_NEAR, FORMAT_FLAGS)?;
        let sf_end = self.create_format(FORMAT_ALIGN_FAR, LINE_ALIGN_NEAR, FORMAT_FLAGS)?;
        let sf_measure = self.create_format(0, LINE_ALIGN_NEAR, 0)?;
        Some(Fonts {
            family,
            family_mono,
            ui_name,
            mono_name,
            sf_typographic,
            sf_center,
            sf_end,
            sf_measure,
        })
    }

    /// Creates a painter over an HDC whose pixels are straight-alpha BGRA.
    #[allow(clippy::not_unsafe_ptr_arg_deref)]
    pub fn ui_surface<'a>(
        &self,
        hdc: *mut c_void,
        width: f32,
        height: f32,
        fonts: &'a Fonts,
    ) -> Option<Painter<'a>> {
        let mut gfx: GpGraphics = std::ptr::null_mut();
        if unsafe { GdipCreateFromHDC(hdc, &mut gfx) } != 0 || gfx.is_null() {
            return None;
        }
        unsafe {
            GdipSetSmoothingMode(gfx, SMOOTHING_ANTIALIAS);
            GdipSetTextRenderingHint(gfx, 0);
            GdipSetPixelOffsetMode(gfx, PIXEL_OFFSET_HALF);
            GdipSetCompositingMode(gfx, COMPOSITING_OVER);
        }
        Some(Painter {
            gfx,
            fonts,
            width,
            height,
            font_cache: Vec::new(),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
}

#[derive(Clone, Copy, Debug)]
pub struct TextStyle {
    pub size: f32,
    pub bold: bool,
    pub color: u32,
    pub align: Align,
}

impl TextStyle {
    pub fn new(size: f32, bold: bool, color: u32) -> Self {
        Self {
            size,
            bold,
            color,
            align: Align::Start,
        }
    }

    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    pub fn color(mut self, color: u32) -> Self {
        self.color = color;
        self
    }
}

pub struct GradientStop {
    pub at: f32,
    pub color: [f32; 4],
}

pub struct Painter<'a> {
    gfx: GpGraphics,
    fonts: &'a Fonts,
    width: f32,
    height: f32,
    font_cache: Vec<(FontKey, Rc<FontRes>)>,
}

#[derive(PartialEq, Eq, Clone, Copy)]
struct FontKey {
    size_x16: u16,
    bold: bool,
    mono: bool,
}

struct FontRes {
    font: GpFont,
}

impl Drop for FontRes {
    fn drop(&mut self) {
        unsafe { GdipDeleteFont(self.font) };
    }
}

impl<'a> Painter<'a> {
    fn free_paths(paths: &mut Vec<GpPath>) {
        for path in paths.drain(..) {
            unsafe {
                GdipDeletePath(path);
            }
        }
    }

    fn with_brush<F: FnOnce(GpBrush)>(&self, color: u32, f: F) -> bool {
        let mut brush: GpBrush = std::ptr::null_mut();
        if unsafe { GdipCreateSolidFill(color, &mut brush) } != 0 || brush.is_null() {
            return false;
        }
        f(brush);
        unsafe {
            GdipDeleteBrush(brush);
        }
        true
    }

    pub fn size(&self) -> (f32, f32) {
        (self.width, self.height)
    }

    fn rounded_region(
        &self,
        rect: RectF,
        radius: f32,
        paths: &mut Vec<GpPath>,
        region: &mut *mut c_void,
    ) {
        let r = radius.min(rect.w * 0.5).min(rect.h * 0.5).max(0.0);
        let mut path: GpPath = std::ptr::null_mut();
        if unsafe { GdipCreatePath(FILL_MODE_WINDING, &mut path) } != 0 || path.is_null() {
            return;
        }
        if r <= 0.5 {
            unsafe {
                GdipAddPathRectangle(path, rect.x, rect.y, rect.w, rect.h);
            }
        } else {
            let d = r * 2.0;
            unsafe {
                GdipStartPathFigure(path);
                GdipAddPathLine(path, rect.x + r, rect.y, rect.x + rect.w - r, rect.y);
                GdipAddPathArc(path, rect.x + rect.w - d, rect.y, d, d, 270.0, 90.0);
                GdipAddPathLine(
                    path,
                    rect.right(),
                    rect.y + r,
                    rect.right(),
                    rect.bottom() - r,
                );
                GdipAddPathArc(
                    path,
                    rect.x + rect.w - d,
                    rect.bottom() - d,
                    d,
                    d,
                    0.0,
                    90.0,
                );
                GdipAddPathLine(
                    path,
                    rect.right() - r,
                    rect.bottom(),
                    rect.x + r,
                    rect.bottom(),
                );
                GdipAddPathArc(path, rect.x, rect.bottom() - d, d, d, 90.0, 90.0);
                GdipAddPathLine(path, rect.x, rect.bottom() - r, rect.x, rect.y + r);
                GdipAddPathArc(path, rect.x, rect.y, d, d, 180.0, 90.0);
                GdipClosePathFigure(path);
            }
        }
        unsafe { GdipCreateRegionPath(path, region) };
        paths.push(path);
    }

    pub fn fill_round_rect(&self, rect: RectF, radius: f32, color: u32) {
        if rect.w <= 0.0 || rect.h <= 0.0 || color >> 24 == 0 {
            return;
        }
        let mut paths = Vec::new();
        let mut region: *mut c_void = std::ptr::null_mut();
        self.rounded_region(rect, radius, &mut paths, &mut region);
        self.with_brush(color, |brush| unsafe {
            GdipFillRegion(self.gfx, brush, region);
        });
        unsafe { GdipDeleteRegion(region) };
        Self::free_paths(&mut paths);
    }

    pub fn fill_round_rect_gradient(&self, rect: RectF, radius: f32, stops: &[GradientStop]) {
        if stops.is_empty() {
            return;
        }
        if stops.len() == 1 {
            self.fill_round_rect(rect, radius, color_from(stops[0].color));
            return;
        }
        let bands = (rect.h / 2.0).ceil().max(1.0) as u32;
        let band_h = rect.h / bands as f32;
        let mut region: *mut c_void = std::ptr::null_mut();
        let mut paths = Vec::new();
        self.rounded_region(rect, radius, &mut paths, &mut region);
        if region.is_null() {
            Self::free_paths(&mut paths);
            return;
        }
        for i in 0..bands {
            let t = (i as f32 + 0.5) / bands as f32;
            let color = sample_stops(stops, t);
            if color >> 24 == 0 {
                continue;
            }
            let top = rect.y + band_h * i as f32;
            let bottom = (rect.y + band_h * (i + 1) as f32).min(rect.bottom()) + 0.5;
            let mut clip_paths = Vec::new();
            let mut clip: *mut c_void = std::ptr::null_mut();
            self.rounded_region(
                RectF::new(rect.x - 2.0, top, rect.w + 4.0, bottom - top),
                0.0,
                &mut clip_paths,
                &mut clip,
            );
            let state = self.save();
            unsafe {
                GdipSetClipRegion(self.gfx, clip, CLIP_INTERSECT);
            }
            self.with_brush(color, |brush| unsafe {
                GdipFillRegion(self.gfx, brush, region);
            });
            self.restore(state);
            unsafe { GdipDeleteRegion(clip) };
            Self::free_paths(&mut clip_paths);
        }
        unsafe { GdipDeleteRegion(region) };
        Self::free_paths(&mut paths);
    }

    fn save(&self) -> i32 {
        let mut state = 0i32;
        if unsafe { GdipSaveGraphics(self.gfx, &mut state) } != 0 {
            0
        } else {
            state
        }
    }

    fn restore(&self, state: i32) {
        if state != 0 {
            unsafe {
                GdipRestoreGraphics(self.gfx, state);
            }
        }
    }

    pub fn clip_rounded<F: FnOnce(&Painter<'a>)>(&self, rect: RectF, radius: f32, f: F) {
        let state = self.save();
        let mut paths = Vec::new();
        let mut region: *mut c_void = std::ptr::null_mut();
        self.rounded_region(rect, radius, &mut paths, &mut region);
        if !region.is_null() {
            unsafe {
                GdipSetClipRegion(self.gfx, region, CLIP_INTERSECT);
                GdipDeleteRegion(region);
            }
        }
        f(self);
        Self::free_paths(&mut paths);
        self.restore(state);
    }

    pub fn fill_rect(&self, rect: RectF, color: u32) {
        self.fill_round_rect(rect, 0.0, color);
    }

    /// Soft vertical gradient used for shadow falloff (band based).
    pub fn shadow(&self, rect: RectF, radius: f32, spread: f32, strength: f32) {
        let layers = 14u32;
        for i in 0..layers {
            let t = (i as f32 + 1.0) / layers as f32;
            let grow = spread * (1.0 - t);
            let alpha = strength * (t.powf(1.6)) * 0.06;
            let color = argb(0, 0, 0, (alpha * 255.0).clamp(0.0, 255.0) as u8);
            self.fill_round_rect(
                RectF::new(
                    rect.x - grow,
                    rect.y - grow * 0.55,
                    rect.w + grow * 2.0,
                    rect.h + grow * 1.65,
                ),
                radius + grow,
                color,
            );
        }
    }

    pub fn fill_ellipse(&self, rect: RectF, color: u32) {
        if color >> 24 == 0 {
            return;
        }
        self.with_brush(color, |brush| unsafe {
            GdipFillEllipse(self.gfx, brush, rect.x, rect.y, rect.w, rect.h);
        });
    }

    pub fn stroke_round_rect(&self, rect: RectF, radius: f32, width: f32, color: u32) {
        if color >> 24 == 0 {
            return;
        }
        let mut paths = Vec::new();
        let mut region: *mut c_void = std::ptr::null_mut();
        self.rounded_region(rect, radius, &mut paths, &mut region);
        if !region.is_null() {
            unsafe { GdipDeleteRegion(region) };
        }
        let mut pen: GpPen = std::ptr::null_mut();
        if unsafe { GdipCreatePen1(color, width, UNIT_PIXEL, &mut pen) } == 0 && !pen.is_null() {
            for path in &paths {
                unsafe {
                    GdipDrawPath(self.gfx, pen, *path);
                }
            }
            unsafe {
                GdipDeletePen(pen);
            }
        }
        Self::free_paths(&mut paths);
    }

    pub fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, color: u32, round: bool) {
        if color >> 24 == 0 {
            return;
        }
        let mut pen: GpPen = std::ptr::null_mut();
        if unsafe { GdipCreatePen1(color, width, UNIT_PIXEL, &mut pen) } == 0 && !pen.is_null() {
            let cap = if round { LINE_CAP_ROUND } else { LINE_CAP_FLAT };
            unsafe {
                GdipSetPenLineCap197819(pen, cap, cap, DASH_CAP_ROUND);
                GdipDrawLine(self.gfx, pen, x1, y1, x2, y2);
                GdipDeletePen(pen);
            }
        }
    }

    fn resolve_font(&mut self, size: f32, bold: bool, mono: bool) -> Option<GpFont> {
        let key = FontKey {
            size_x16: (size * 16.0).round().clamp(16.0, 900.0) as u16,
            bold,
            mono,
        };
        if let Some((_, res)) = self.font_cache.iter().find(|(k, _)| *k == key) {
            return Some(res.font);
        }
        let family = if mono && !self.fonts.family_mono.is_null() {
            self.fonts.family_mono
        } else {
            self.fonts.family
        };
        let mut font: GpFont = std::ptr::null_mut();
        let style = if bold {
            FONT_STYLE_BOLD
        } else {
            FONT_STYLE_REGULAR
        };
        let status = unsafe {
            GdipCreateFont(
                family,
                key.size_x16 as f32 / 16.0,
                style,
                UNIT_PIXEL,
                &mut font,
            )
        };
        if status != 0 || font.is_null() {
            return None;
        }
        self.font_cache.push((key, Rc::new(FontRes { font })));
        Some(font)
    }

    pub fn measure(
        &mut self,
        text: &str,
        size: f32,
        bold: bool,
        mono: bool,
        max_width: f32,
    ) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let Some(font) = self.resolve_font(size, bold, mono) else {
            return 0.0;
        };
        let units: Vec<u16> = text.encode_utf16().collect();
        let layout = RectF::new(0.0, 0.0, max_width.max(1.0), 10_000.0);
        let mut bounds = RectF::default();
        let mut fitted = 0i32;
        let mut lines = 0i32;
        let status = unsafe {
            GdipMeasureString(
                self.gfx,
                units.as_ptr(),
                units.len() as i32,
                font,
                &layout,
                self.fonts.sf_measure,
                &mut bounds,
                &mut fitted,
                &mut lines,
            )
        };
        if status != 0 {
            0.0
        } else {
            bounds.w.max(0.0)
        }
    }

    pub fn metrics(&mut self, text: &str, size: f32, bold: bool, mono: bool) -> (f32, f32) {
        let Some(font) = self.resolve_font(size, bold, mono) else {
            return (0.0, size * 1.25);
        };
        let units: Vec<u16> = text.encode_utf16().collect();
        let layout = RectF::new(0.0, 0.0, 2000.0, 2000.0);
        let mut bounds = RectF::default();
        let mut fitted = 0i32;
        let mut lines = 0i32;
        let status = unsafe {
            GdipMeasureString(
                self.gfx,
                units.as_ptr(),
                units.len() as i32,
                font,
                &layout,
                self.fonts.sf_measure,
                &mut bounds,
                &mut fitted,
                &mut lines,
            )
        };
        if status != 0 {
            (0.0, size * 1.25)
        } else {
            (bounds.w, bounds.h)
        }
    }

    pub fn debug_probe(&mut self, label: &str) {
        let mut bounds = RectF::default();
        let mut fitted = 0i32;
        let mut lines = 0i32;
        let layout = RectF::new(0.0, 0.0, 400.0, 100.0);
        let units: Vec<u16> = label.encode_utf16().collect();
        let font = self.resolve_font(13.0, true, false);
        let sf = self.fonts.sf_measure;
        let stroke = self.with_brush(0xFFFF0000, |brush| unsafe {
            GdipDrawString(
                self.gfx,
                units.as_ptr(),
                units.len() as i32,
                font.unwrap(),
                &layout,
                sf,
                brush,
            );
        });
        let status = unsafe {
            GdipMeasureString(
                self.gfx,
                units.as_ptr(),
                units.len() as i32,
                font.unwrap(),
                &layout,
                sf,
                &mut bounds,
                &mut fitted,
                &mut lines,
            )
        };
        eprintln!(
            "probe font={:?} draw={} measure={} w={} h={}",
            font.is_some(),
            stroke,
            status,
            bounds.w,
            bounds.h
        );
    }

    fn draw_text(&mut self, text: &str, rect: RectF, style: TextStyle, mono: bool) -> RectF {
        if text.is_empty() || style.color >> 24 == 0 {
            return RectF::default();
        }
        let Some(font) = self.resolve_font(style.size, style.bold, mono) else {
            return RectF::default();
        };
        let sf = match style.align {
            Align::Start => self.fonts.sf_measure,
            Align::Center => self.fonts.sf_center,
            Align::End => self.fonts.sf_end,
        };
        let units: Vec<u16> = text.encode_utf16().collect();
        let layout = RectF::new(rect.x, rect.y, rect.w.max(1.0), rect.h.max(1.0));
        self.with_brush(style.color, |brush| unsafe {
            GdipDrawString(
                self.gfx,
                units.as_ptr(),
                units.len() as i32,
                font,
                &layout,
                sf,
                brush,
            );
        });
        let mut bounds = RectF::default();
        let mut fitted = 0i32;
        let mut lines = 0i32;
        if unsafe {
            GdipMeasureString(
                self.gfx,
                units.as_ptr(),
                units.len() as i32,
                font,
                &layout,
                self.fonts.sf_measure,
                &mut bounds,
                &mut fitted,
                &mut lines,
            )
        } == 0
        {
            bounds
        } else {
            RectF::default()
        }
    }

    pub fn text(&mut self, text: &str, rect: RectF, style: TextStyle) -> RectF {
        self.draw_text(text, rect, style, false)
    }

    pub fn text_mono(&mut self, text: &str, rect: RectF, style: TextStyle) -> RectF {
        self.draw_text(text, rect, style, true)
    }
}

impl Drop for Painter<'_> {
    fn drop(&mut self) {
        self.font_cache.clear();
        unsafe { GdipDeleteGraphics(self.gfx) };
    }
}

pub fn color_from(c: [f32; 4]) -> u32 {
    argb(
        c[0].clamp(0.0, 255.0) as u8,
        c[1].clamp(0.0, 255.0) as u8,
        c[2].clamp(0.0, 255.0) as u8,
        (c[3].clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

fn sample_stops(stops: &[GradientStop], t: f32) -> u32 {
    if stops.is_empty() {
        return 0;
    }
    let t = t.clamp(0.0, 1.0);
    if t <= stops[0].at {
        return color_from(stops[0].color);
    }
    for pair in stops.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if t >= a.at && t <= b.at {
            let span = (b.at - a.at).max(1e-4);
            let k = (t - a.at) / span;
            let mut c = [0.0f32; 4];
            for i in 0..4 {
                c[i] = a.color[i] + (b.color[i] - a.color[i]) * k;
            }
            return color_from(c);
        }
    }
    color_from(stops[stops.len() - 1].color)
}
