use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShadowStyle {
    pub dpi: i32,
    pub nav_w: i32,
    pub base: u32,
    pub rail: u32,
    pub line: u32,
    pub light: bool,
    pub rtl: bool,
    pub draw_edge: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct ShadowKey {
    w: i32,
    h: i32,
    style: ShadowStyle,
}

pub(crate) struct Shadow {
    hwnd: HWND,
    pad: i32,
    key: Option<ShadowKey>,
}

fn rounded_sdf(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let cx = x - w * 0.5;
    let cy = y - h * 0.5;
    let hx = w * 0.5 - r;
    let hy = h * 0.5 - r;
    let qx = cx.abs() - hx;
    let qy = cy.abs() - hy;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

fn corner_coverage(rx: i32, ry: i32, w: f32, h: f32, r: f32) -> f32 {
    let mut hits = 0u32;
    for sy in [0.125, 0.375, 0.625, 0.875] {
        for sx in [0.125, 0.375, 0.625, 0.875] {
            if rounded_sdf(rx as f32 + sx, ry as f32 + sy, w, h, r) <= 0.0 {
                hits += 1;
            }
        }
    }
    hits as f32 / 16.0
}

fn blend_channel(a: u32, b: u32, pct: u32, shift: u32) -> u8 {
    let x = (a >> shift) & 255;
    let y = (b >> shift) & 255;
    ((x * (100 - pct) + y * pct + 50) / 100) as u8
}

impl Drop for Shadow {
    fn drop(&mut self) {
        unsafe {
            if !self.hwnd.is_null() {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

impl Shadow {
    pub(crate) unsafe fn new() -> Result<Self, String> {
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            CLASS,
            null_mut(),
            WS_POPUP | WS_DISABLED,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null_mut()),
            null_mut(),
        );
        if hwnd.is_null() {
            return Err(last());
        }
        Ok(Self {
            hwnd,
            pad: 28,
            key: None,
        })
    }

    pub(crate) unsafe fn show(&self, visible: bool) {
        if !self.hwnd.is_null() {
            ShowWindow(self.hwnd, if visible { SW_SHOWNA } else { SW_HIDE });
        }
    }

    pub(crate) unsafe fn move_behind(&self, owner: HWND, x: i32, y: i32) {
        if !self.hwnd.is_null() {
            SetWindowPos(
                self.hwnd,
                owner,
                x - self.pad,
                y - self.pad,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    pub(crate) unsafe fn sync(&mut self, owner: HWND, style: ShadowStyle) {
        let ShadowStyle {
            dpi,
            nav_w,
            base,
            rail,
            line,
            light,
            rtl,
            draw_edge,
        } = style;
        let mut rect = RECT::default();
        if GetWindowRect(owner, &mut rect) == 0 {
            return;
        }
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        if w <= 0 || h <= 0 {
            return;
        }
        let pad = 28 * dpi / 96;
        self.pad = pad;
        let key = ShadowKey { w, h, style };
        if self.key == Some(key) {
            self.move_behind(owner, rect.left, rect.top);
            return;
        }

        let sw = w + pad * 2;
        let sh = h + pad * 2;
        let Ok(mut surface) = screen::Surface::new(sw, sh) else {
            return;
        };
        let scale = dpi as f32 / 96.0;
        let radius = (12 * dpi / 96).max(4);
        let r = radius as f32;
        let nav_w = nav_w * dpi / 96;
        let offset_y = 6.0 * scale;
        let wf = w as f32;
        let hf = h as f32;

        let opposite = if light { 0 } else { 0x00FF_FFFF };
        let sheen = |color: u32| {
            let pct = 4u32;
            let ch = |shift: u32| {
                let a = (color >> shift) & 255;
                let b = (opposite >> shift) & 255;
                ((a * (100 - pct) + b * pct + 50) / 100) << shift
            };
            ch(0) | ch(8) | ch(16)
        };
        let (base_top, base_bot) = if light {
            (base, sheen(base))
        } else {
            (sheen(base), base)
        };
        let (rail_top, rail_bot) = if light {
            (rail, sheen(rail))
        } else {
            (sheen(rail), rail)
        };

        let pixels = surface.pixels_mut();
        for py in 0..sh {
            let ry = py - pad;
            let row = (py * sw) as usize;
            let pct = (ry.clamp(0, h) * 100 / h.max(1)) as u32;
            let inside_y = ry >= 2 && ry < h - 2;
            for px in 0..sw {
                let rx = px - pad;
                if inside_y && rx >= radius + 2 && rx < w - radius - 2 {
                    continue;
                }
                if ry >= radius + 2 && ry < h - radius - 2 && rx >= 2 && rx < w - 2 {
                    continue;
                }
                let d = rounded_sdf(rx as f32 + 0.5, ry as f32 + 0.5, wf, hf, r);
                let panel_cov = if !draw_edge || d >= 1.0 {
                    0.0
                } else if d <= -1.0 {
                    1.0
                } else {
                    corner_coverage(rx, ry, wf, hf, r)
                };
                let d_amb = rounded_sdf(rx as f32 + 0.5, ry as f32 + 0.5 - offset_y, wf, hf, r);
                let ambient = if d_amb <= 0.0 {
                    1.0
                } else {
                    (-(d_amb / (12.0 * scale)).powi(2)).exp()
                };
                let contact = if d <= 0.0 {
                    1.0
                } else {
                    (-(d / (3.2 * scale)).powi(2)).exp()
                };
                let shadow_a = if light {
                    (0.22 * ambient + 0.14 * contact).min(0.32)
                } else {
                    (0.48 * ambient + 0.28 * contact).min(0.68)
                };
                let out_a = panel_cov + shadow_a * (1.0 - panel_cov);
                let a = (out_a * 255.0 + 0.5) as u8;
                if a == 0 {
                    continue;
                }
                if panel_cov > 0.0 {
                    let is_line = nav_w > 0
                        && if rtl {
                            rx == w - nav_w
                        } else {
                            rx == nav_w - 1
                        };
                    let is_rail = nav_w > 0 && if rtl { rx >= w - nav_w } else { rx < nav_w };
                    let (cr, cg, cb) = if is_line {
                        (
                            (line & 255) as u8,
                            ((line >> 8) & 255) as u8,
                            ((line >> 16) & 255) as u8,
                        )
                    } else if is_rail {
                        (
                            blend_channel(rail_top, rail_bot, pct, 0),
                            blend_channel(rail_top, rail_bot, pct, 8),
                            blend_channel(rail_top, rail_bot, pct, 16),
                        )
                    } else {
                        (
                            blend_channel(base_top, base_bot, pct, 0),
                            blend_channel(base_top, base_bot, pct, 8),
                            blend_channel(base_top, base_bot, pct, 16),
                        )
                    };
                    pixels[row + px as usize] = [
                        (f32::from(cb) * panel_cov + 0.5) as u8,
                        (f32::from(cg) * panel_cov + 0.5) as u8,
                        (f32::from(cr) * panel_cov + 0.5) as u8,
                        a,
                    ];
                } else {
                    pixels[row + px as usize] = [0, 0, 0, a];
                }
            }
        }

        let pt_dst = POINT {
            x: rect.left - pad,
            y: rect.top - pad,
        };
        let sz = SIZE { cx: sw, cy: sh };
        let pt_src = POINT::default();
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as _,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as _,
        };
        UpdateLayeredWindow(
            self.hwnd,
            null_mut(),
            &pt_dst,
            &sz,
            surface.dc,
            &pt_src,
            0,
            &blend,
            ULW_ALPHA,
        );
        self.key = Some(key);
        self.move_behind(owner, rect.left, rect.top);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn corner_coverage_is_symmetric_and_smooth() {
        let a = corner_coverage(0, 0, 200.0, 100.0, 12.0);
        let b = corner_coverage(199, 0, 200.0, 100.0, 12.0);
        let c = corner_coverage(0, 99, 200.0, 100.0, 12.0);
        let inside = corner_coverage(12, 12, 200.0, 100.0, 12.0);
        assert_eq!(a, 0.0);
        assert_eq!(a, b);
        assert_eq!(a, c);
        assert_eq!(inside, 1.0);
        let edge = corner_coverage(3, 3, 200.0, 100.0, 12.0);
        assert!(edge > 0.0 && edge < 1.0);
    }
}
