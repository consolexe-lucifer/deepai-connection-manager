
    fn font_for(&mut self, size: f32, bold: bool, mono: bool) -> Option<GpFont> {
        let key = FontKey {
            size_x16: (size * 16.0).round().clamp(16.0, 900.0) as u16,
            bold,
            mono,
        };
        if let Some((_, res)) = self.fonts.iter().find(|(k, _)| *k == key) {
            return Some(res.font);
        }
        let family = if mono && !self.family_mono.is_null() {
            self.family_mono
        } else {
            self.family
        };
        let mut font: GpFont = std::ptr::null_mut();
        let style = if bold { FONT_STYLE_BOLD } else { FONT_STYLE_REGULAR };
        let status = unsafe {
            GdipCreateFont(family, key.size_x16 as f32 / 16.0, style, UNIT_PIXEL, &mut font)
        };
        if status != 0 || font.is_null() {
            return None;
        }
        self.fonts.push((key, Rc::new(FontRes { font })));
        Some(font)
    }

    pub fn measure(&mut self, text: &str, size: f32, bold: bool, mono: bool, max_width: f32) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let Some(font) = self.font_for(size, bold, mono) else {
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
                &self.sf_measure,
                &mut bounds,
                &mut fitted,
                &mut lines,
            )
        };
        if status != 0 {
            return 0.0;
        }
        bounds.w.max(0.0)
    }

    pub fn line_height(&mut self, size: f32, bold: bool) -> f32 {
        let Some(font) = self.font_for(size, bold, false) else {
            return size * 1.35;
        };
        let units: Vec<u16> = "Ag".encode_utf16().collect();
        let layout = RectF::new(0.0, 0.0, 500.0, 500.0);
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
                &self.sf_measure,
                &mut bounds,
                &mut fitted,
                &mut lines,
            )
        };
        if status != 0 || bounds.h <= 0.0 {
            size * 1.35
        } else {
            bounds.h
        }
    }

    pub fn text(&mut self, text: &str, rect: RectF, style: TextStyle) -> RectF {
        self.decorate(text, rect, style, false, None)
    }

    pub fn text_mono(&mut self, text: &str, rect: RectF, style: TextStyle) -> RectF {
        self.decorate(text, rect, style, true, None)
    }

    pub fn text_outlined(&mut self, text: &str, rect: RectF, style: TextStyle) -> RectF {
        self.decorate(text, rect, style, false, Some((text, style, rect)))
    }

    fn decorate(
        &mut self,
        text: &str,
        rect: RectF,
        style: TextStyle,
        mono: bool,
        _outline: Option<(&str, TextStyle, RectF)>,
    ) -> RectF {
        if text.is_empty() || style.color >> 24 == 0 {
            return RectF::default();
        }
        let Some(font) = self.font_for(style.size, style.bold, mono) else {
            return RectF::default();
        };
        let sf = match style.align {
            Align::Start => self.sf_typographic,
            Align::Center => self.sf_center,
            Align::End => self.sf_end,
        };
        let units: Vec<u16> = text.encode_utf16().collect();
        let layout = RectF::new(rect.x, rect.y, rect.w.max(1.0), rect.h.max(1.0));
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
                sf,
                &mut bounds,
                &mut fitted,
                &mut lines,
            )
        } != 0
        {
            return RectF::default();
        }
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
        bounds
    }
}
