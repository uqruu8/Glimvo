use super::*;
use crate::settings::{
    paint::{Fonts, Palette, apply_round_region, blend, glassy},
    rounded::Corners,
    shadow::{Shadow, ShadowStyle},
};
use std::cell::{Cell, RefCell};
use windows_sys::Win32::UI::Controls::{
    DRAWITEMSTRUCT, ODS_DISABLED, ODS_FOCUS, ODS_SELECTED, ODT_BUTTON,
};

const ANIMATE_TOOL: usize = 13;
const TOOL_MS: f32 = 150.0;

#[derive(Clone, Copy)]
struct ToolAnim {
    from: usize,
    to: usize,
    start: std::time::Instant,
    settled: bool,
}
impl ToolAnim {
    fn progress(self, now: std::time::Instant) -> (f32, bool) {
        if self.from == self.to {
            return (1.0, false);
        }
        let elapsed = now.duration_since(self.start).as_secs_f32() * 1000.0;
        if elapsed >= TOOL_MS {
            (1.0, false)
        } else {
            let t = (elapsed / TOOL_MS).clamp(0.0, 1.0);
            (1.0 - (1.0 - t).powi(3), true)
        }
    }
}

pub(super) struct Skin {
    owner: HWND,
    colors: Cell<Palette>,
    fonts: RefCell<Fonts>,
    corners: RefCell<Corners>,
    shadow: RefCell<Shadow>,
    win11: bool,
    rtl: bool,
    pub focus_ring: Cell<bool>,
    pub tool: Cell<usize>,
    pub ink: Cell<u32>,
    tool_anim: RefCell<Option<ToolAnim>>,
    tool_timer: Cell<bool>,
    resize: Cell<Option<(u32, POINT, RECT)>>,
}

impl Drop for Skin {
    fn drop(&mut self) {
        unsafe {
            if self.tool_timer.replace(false) {
                KillTimer(self.owner, ANIMATE_TOOL);
            }
            RemoveWindowSubclass(self.owner, Some(subclass), 2);
        }
    }
}

impl Skin {
    pub unsafe fn attach(panel: &Panel) -> Result<Box<Self>, String> {
        let look = ui::look();
        let colors = Palette::new(look);
        let round_corners: u32 = 2; // DWMWCP_ROUND
        let win11 = windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            panel.hwnd,
            33, // DWMWA_WINDOW_CORNER_PREFERENCE
            (&raw const round_corners).cast(),
            size_of::<u32>() as _,
        ) >= 0;
        let skin = Box::new(Self {
            owner: panel.hwnd,
            colors: Cell::new(colors),
            fonts: RefCell::new(Fonts::new(panel.scale)?),
            corners: RefCell::new(Corners::new(panel.scale)?),
            shadow: RefCell::new(Shadow::new()?),
            win11,
            rtl: i18n::rtl(),
            focus_ring: Cell::new(false),
            tool: Cell::new(ARROW),
            ink: Cell::new(INKS[0].0),
            tool_anim: RefCell::default(),
            tool_timer: Cell::new(false),
            resize: Cell::default(),
        });
        if SetWindowSubclass(
            panel.hwnd,
            Some(subclass),
            2,
            std::ptr::from_ref(&*skin) as usize,
        ) == 0
        {
            return Err(last());
        }
        theme::titlebar_mode(panel.hwnd, !colors.light);
        if !win11 {
            apply_round_region(panel.hwnd, panel.scale);
        }
        SetWindowPos(
            panel.hwnd,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        Ok(skin)
    }

    pub unsafe fn refresh_theme(&self) -> bool {
        let look = ui::look();
        let colors = Palette::new(look);
        let prev = self.colors.replace(colors);
        let changed =
            prev.light != colors.light || prev.accent != colors.accent || prev.base != colors.base;
        if prev.light != colors.light {
            theme::titlebar_mode(self.owner, !colors.light);
        }
        if changed && IsWindowVisible(self.owner) != 0 && IsZoomed(self.owner) == 0 {
            self.sync_shadow();
        }
        changed
    }

    pub unsafe fn rescale(&self, dpi: i32) -> Result<(), String> {
        if self.fonts.borrow().dpi != dpi {
            self.corners.replace(Corners::new(dpi)?);
            self.fonts.replace(Fonts::new(dpi)?);
            if !self.win11 && IsZoomed(self.owner) == 0 {
                apply_round_region(self.owner, dpi);
            }
            if IsWindowVisible(self.owner) != 0 && IsZoomed(self.owner) == 0 {
                self.sync_shadow();
            }
        }
        Ok(())
    }

    pub unsafe fn set_tool(&self, next: usize) {
        let prev = self.tool.replace(next);
        if prev != next {
            if IsWindowVisible(self.owner) != 0 {
                *self.tool_anim.borrow_mut() = Some(ToolAnim {
                    from: prev,
                    to: next,
                    start: std::time::Instant::now(),
                    settled: false,
                });
                if !self.tool_timer.get() && SetTimer(self.owner, ANIMATE_TOOL, 10, None) != 0 {
                    self.tool_timer.set(true);
                }
            } else {
                *self.tool_anim.borrow_mut() = None;
            }
        }
    }

    unsafe fn sync_shadow(&self) {
        let c = self.colors.get();
        let dpi = self.fonts.borrow().dpi;
        let mut r = RECT::default();
        GetClientRect(self.owner, &mut r);
        let nav_w = if layout::is_sidebar(r, dpi) {
            layout::SIDE
        } else {
            0
        };
        self.shadow.borrow_mut().sync(
            self.owner,
            ShadowStyle {
                dpi,
                nav_w,
                base: c.base,
                rail: c.rail,
                line: c.line,
                light: c.light,
                rtl: self.rtl,
                draw_edge: !self.win11,
            },
        );
    }

    pub unsafe fn paint_chrome(
        &self,
        dc: HDC,
        client: RECT,
        dpi: i32,
        text_tool: bool,
        field_rect: RECT,
    ) {
        let c = self.colors.get();
        let fonts = self.fonts.borrow();
        let px = |v: i32| v * dpi / 96;
        let sidebar = layout::is_sidebar(client, dpi);
        let bounds = |[x, y, w, h]: [i32; 4]| {
            let [mut sx, sy, sw, sh] = ui::scaled([x, y, w, h], dpi);
            if self.rtl {
                sx = client.right - sx - sw;
            }
            RECT {
                left: sx,
                top: sy,
                right: sx + sw,
                bottom: sy + sh,
            }
        };
        glassy(dc, client, c.base, c.light, 0, client.bottom);
        if sidebar {
            let rail = bounds([0, 0, layout::SIDE, client.bottom * 96 / dpi + 2]);
            glassy(dc, rail, c.rail, c.light, 0, client.bottom);
            let mut div = bounds([layout::SIDE - 1, 0, 1, 0]);
            div.top = 0;
            div.bottom = client.bottom;
            div.right = div.left + 1;
            SetDCBrushColor(dc, c.line);
            FillRect(dc, &div, GetStockObject(DC_BRUSH));
        }

        // Top header bar: app icon + title
        let icon_r = bounds([16, 10, 24, 24]);
        let icon = LoadIconW(GetModuleHandleW(null_mut()), icon::APP);
        DrawIconEx(
            dc,
            icon_r.left,
            icon_r.top,
            icon,
            icon_r.right - icon_r.left,
            icon_r.bottom - icon_r.top,
            0,
            null_mut(),
            DI_NORMAL,
        );
        SetBkMode(dc, TRANSPARENT as _);
        let text = |label: &str, mut area: RECT, font: HFONT, color: u32| {
            SelectObject(dc, font);
            SetTextColor(dc, color);
            let align = if self.rtl {
                DT_RIGHT | DT_RTLREADING
            } else {
                DT_LEFT
            };
            DrawTextW(
                dc,
                wide(label).as_ptr(),
                -1,
                &mut area,
                DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS | align,
            );
        };
        if sidebar {
            text(
                tr!(IdleTip),
                bounds([48, 0, 96, layout::HEADER]),
                fonts.brand.0,
                c.ink,
            );
            let title = tr!(Editor)
                .trim_start_matches("Glimvo")
                .trim_start_matches([' ', '/']);
            text(
                title,
                bounds([layout::SIDE + 16, 0, 220, layout::HEADER]),
                fonts.brand.0,
                c.ink,
            );
        } else {
            text(
                tr!(Editor),
                bounds([48, 0, 260, layout::HEADER]),
                fonts.medium.0,
                c.ink,
            );
        }

        let viewport = layout::canvas(client, dpi);
        if viewport.bottom > viewport.top && viewport.right > viewport.left {
            self.corners
                .borrow_mut()
                .draw(dc, viewport, px(12), c.card, c.card);
        }
        if text_tool {
            let active = GetFocus() == GetDlgItem(self.owner, LABEL);
            self.corners.borrow_mut().draw(
                dc,
                field_rect,
                px(8),
                c.field,
                if active { c.accent } else { c.field },
            );
        }
    }

    unsafe fn draw_button(&self, item: &DRAWITEMSTRUCT) {
        let dc = item.hDC;
        if dc.is_null() {
            return;
        }
        let saved = SaveDC(dc);
        if saved == 0 {
            return;
        }
        SelectObject(dc, GetStockObject(DC_BRUSH));
        SelectObject(dc, GetStockObject(DC_PEN));
        SetBkMode(dc, TRANSPARENT as _);

        let c = self.colors.get();
        let fonts = self.fonts.borrow();
        let dpi = fonts.dpi;
        let px = |v: i32| v * dpi / 96;
        let rect = item.rcItem;
        let id = item.CtlID as usize;
        let focus = (item.itemState & ODS_FOCUS != 0) && self.focus_ring.get();
        let down = item.itemState & ODS_SELECTED != 0;
        let disabled = item.itemState & ODS_DISABLED != 0;
        let hover = !disabled && GetWindowLongPtrW(item.hwndItem, GWLP_USERDATA) & 2 != 0;
        let active = theme::selected(item.hwndItem);
        let w = (rect.right * 96 + dpi / 2) / dpi;
        let h = (rect.bottom * 96 + dpi / 2) / dpi;

        let mut owner_rect = RECT::default();
        GetClientRect(self.owner, &mut owner_rect);
        let sidebar = layout::is_sidebar(owner_rect, dpi);
        let mut pos = RECT::default();
        GetClientRect(item.hwndItem, &mut pos);
        MapWindowPoints(item.hwndItem, self.owner, (&raw mut pos).cast(), 2);

        let is_tool = layout::TOOLS.contains(&id);
        let bg = if sidebar && (is_tool || matches!(id, COLOR | WEIGHT)) {
            c.rail
        } else {
            c.base
        };
        glassy(dc, rect, bg, c.light, -pos.top, owner_rect.bottom - pos.top);

        let bounds = |[x, y, bw, bh]: [i32; 4]| {
            let [mut sx, sy, sw, sh] = ui::scaled([x, y, bw, bh], dpi);
            if self.rtl {
                sx = rect.right - sx - sw;
            }
            RECT {
                left: sx,
                top: sy,
                right: sx + sw,
                bottom: sy + sh,
            }
        };
        let state = |normal| {
            if down {
                c.pressed
            } else if hover {
                c.hover
            } else {
                normal
            }
        };
        let border = |fill| if focus { c.accent } else { fill };

        let mut buf = [0u16; 128];
        let n = GetWindowTextW(item.hwndItem, buf.as_mut_ptr(), buf.len() as _);
        let label = String::from_utf16_lossy(&buf[..n as usize]);

        let draw_text = |text: &str, mut area: RECT, font: HFONT, color: u32, align: u32| {
            SelectObject(dc, font);
            SetTextColor(dc, color);
            let aligned = if self.rtl {
                match align {
                    DT_LEFT => DT_RIGHT | DT_RTLREADING,
                    DT_RIGHT => DT_LEFT,
                    _ => align | DT_RTLREADING,
                }
            } else {
                align
            };
            let flags = DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS | aligned;
            DrawTextW(dc, wide(text).as_ptr(), -1, &mut area, flags);
        };

        match id {
            ui::MINIMIZE | ui::MAXIMIZE | ui::CLOSE => {
                if hover || down || focus {
                    let fill = if id == ui::CLOSE {
                        if down {
                            theme::rgb(0xA82317)
                        } else {
                            theme::rgb(0xC42B1C)
                        }
                    } else {
                        state(bg)
                    };
                    self.corners
                        .borrow_mut()
                        .draw(dc, rect, px(8), fill, border(fill));
                }
                let glyph = match id {
                    ui::MINIMIZE => "\u{e921}",
                    ui::MAXIMIZE => {
                        if IsZoomed(self.owner) != 0 {
                            "\u{e923}"
                        } else {
                            "\u{e922}"
                        }
                    }
                    _ => "\u{e8bb}",
                };
                let ink = if id == ui::CLOSE && (hover || down) {
                    theme::rgb(0xFFFFFF)
                } else if hover || down || focus {
                    c.ink
                } else {
                    c.muted
                };
                draw_text(glyph, rect, fonts.icon.0, ink, DT_CENTER);
            }
            _ if is_tool => {
                let mut t = if active { 1.0 } else { 0.0 };
                if let Some(anim) = *self.tool_anim.borrow() {
                    let (prog, running) = anim.progress(std::time::Instant::now());
                    if running || !anim.settled {
                        if id == anim.to {
                            t = prog;
                        } else if id == anim.from {
                            t = 1.0 - prog;
                        }
                    }
                }
                let pct = (t * 100.0 + 0.5) as u32;
                let base_fill = if sidebar { c.card } else { c.button };
                let hover_fill = if active && hover && !down {
                    blend(c.tint, c.accent, 9)
                } else {
                    state(base_fill)
                };
                let fill = blend(hover_fill, c.tint, pct);
                self.corners
                    .borrow_mut()
                    .draw(dc, rect, px(10), fill, border(fill));

                let rest_ink = if hover || focus { c.ink } else { c.muted };
                let icon_color = blend(rest_ink, c.accent, pct);
                let text_color = blend(rest_ink, c.ink, pct);

                let mut text_rect = rect;
                if draw::tool_icon(dc, id, rect, icon_color) {
                    text_rect.top += (rect.bottom - rect.top) * 5 / 12;
                }
                draw_text(
                    &label,
                    text_rect,
                    if active {
                        fonts.medium.0
                    } else {
                        fonts.regular.0
                    },
                    text_color,
                    DT_CENTER,
                );
            }
            COLOR => {
                let base_fill = if sidebar { c.card } else { c.button };
                let fill = state(base_fill);
                self.corners
                    .borrow_mut()
                    .draw(dc, rect, px(8), fill, border(fill));
                let dot = 10;
                let dot_rect = bounds([12, (h - dot) / 2, dot, dot]);
                let swatch = theme::rgb(self.ink.get());
                self.corners
                    .borrow_mut()
                    .draw(dc, dot_rect, px(dot / 2), swatch, swatch);
                draw_text(
                    &label,
                    bounds([28, 0, w - 36, h]),
                    fonts.small.0,
                    c.ink,
                    DT_LEFT,
                );
            }
            WEIGHT => {
                let base_fill = if sidebar { c.card } else { c.button };
                let fill = state(base_fill);
                self.corners
                    .borrow_mut()
                    .draw(dc, rect, px(8), fill, border(fill));
                draw_text(&label, rect, fonts.small.0, c.ink, DT_CENTER);
            }
            _ => {
                let primary = id == ui::APPLY;
                let fill = if primary {
                    c.primary(hover, down)
                } else if disabled {
                    blend(c.base, c.button, 45)
                } else {
                    state(c.button)
                };
                let edge = if primary && focus {
                    c.ink
                } else {
                    border(fill)
                };
                self.corners.borrow_mut().draw(dc, rect, px(8), fill, edge);
                let color = if disabled {
                    c.muted
                } else if primary {
                    c.on_accent
                } else {
                    c.ink
                };
                draw_text(&label, rect, fonts.medium.0, color, DT_CENTER);
            }
        }

        RestoreDC(dc, saved);
    }
}

unsafe extern "system" fn subclass(
    hwnd: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _: usize,
    data: usize,
) -> isize {
    let skin = &*(data as *const Skin);
    match msg {
        WM_NCCALCSIZE if w != 0 => 0,
        WM_GETMINMAXINFO if l != 0 => {
            let dpi = ui::monitor(hwnd).map_or_else(|| skin.fonts.borrow().dpi, |(_, dpi)| dpi);
            let limits = &mut *(l as *mut MINMAXINFO);
            limits.ptMinTrackSize = POINT {
                x: 750 * dpi / 96,
                y: 300 * dpi / 96,
            };
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as _,
                ..Default::default()
            };
            if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) != 0 {
                limits.ptMaxPosition = POINT {
                    x: info.rcWork.left - info.rcMonitor.left,
                    y: info.rcWork.top - info.rcMonitor.top,
                };
                limits.ptMaxSize = POINT {
                    x: info.rcWork.right - info.rcWork.left,
                    y: info.rcWork.bottom - info.rcWork.top,
                };
            }
            0
        }
        WM_NCHITTEST => {
            let mut pt = POINT {
                x: l as i16 as i32,
                y: (l >> 16) as i16 as i32,
            };
            ScreenToClient(hwnd, &mut pt);
            let mut client = RECT::default();
            GetClientRect(hwnd, &mut client);
            let dpi = skin.fonts.borrow().dpi;
            if IsZoomed(hwnd) == 0 {
                let edge = 6 * dpi / 96;
                let left = pt.x < edge;
                let right = pt.x >= client.right - edge;
                let top = pt.y < edge;
                let bottom = pt.y >= client.bottom - edge;
                let hit = match (left, right, top, bottom) {
                    (true, _, true, _) => Some(HTTOPLEFT),
                    (_, true, true, _) => Some(HTTOPRIGHT),
                    (true, _, _, true) => Some(HTBOTTOMLEFT),
                    (_, true, _, true) => Some(HTBOTTOMRIGHT),
                    (true, _, _, _) => Some(HTLEFT),
                    (_, true, _, _) => Some(HTRIGHT),
                    (_, _, true, _) => Some(HTTOP),
                    (_, _, _, true) => Some(HTBOTTOM),
                    _ => None,
                };
                if let Some(code) = hit {
                    return code as _;
                }
            }
            if pt.y < layout::HEADER * dpi / 96 {
                HTCAPTION as _
            } else {
                HTCLIENT as _
            }
        }
        WM_NCLBUTTONDOWN if (HTLEFT..=HTBOTTOMRIGHT).contains(&(w as u32)) => {
            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            let mut wr = RECT::default();
            GetWindowRect(hwnd, &mut wr);
            skin.resize.set(Some((w as u32, pt, wr)));
            SetCapture(hwnd);
            0
        }
        WM_MOUSEMOVE if skin.resize.get().is_some() => {
            let (edge, start_pt, start_r) = skin.resize.get().unwrap();
            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            let dx = pt.x - start_pt.x;
            let dy = pt.y - start_pt.y;
            let dpi = skin.fonts.borrow().dpi;
            let min_w = 750 * dpi / 96;
            let min_h = 300 * dpi / 96;
            let mut r = start_r;
            if matches!(edge, HTLEFT | HTTOPLEFT | HTBOTTOMLEFT) {
                r.left = (start_r.left + dx).min(start_r.right - min_w);
            }
            if matches!(edge, HTRIGHT | HTTOPRIGHT | HTBOTTOMRIGHT) {
                r.right = (start_r.right + dx).max(start_r.left + min_w);
            }
            if matches!(edge, HTTOP | HTTOPLEFT | HTTOPRIGHT) {
                r.top = (start_r.top + dy).min(start_r.bottom - min_h);
            }
            if matches!(edge, HTBOTTOM | HTBOTTOMLEFT | HTBOTTOMRIGHT) {
                r.bottom = (start_r.bottom + dy).max(start_r.top + min_h);
            }
            SetWindowPos(
                hwnd,
                null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            0
        }
        WM_LBUTTONUP | WM_CAPTURECHANGED if skin.resize.get().is_some() => {
            skin.resize.set(None);
            if msg == WM_LBUTTONUP && GetCapture() == hwnd {
                ReleaseCapture();
            }
            0
        }
        WM_NCLBUTTONDBLCLK if w == HTCAPTION as usize => {
            ShowWindow(
                hwnd,
                if IsZoomed(hwnd) != 0 {
                    SW_RESTORE
                } else {
                    SW_MAXIMIZE
                },
            );
            0
        }
        WM_PARENTNOTIFY if (w & 0xffff) == WM_LBUTTONDOWN as usize => {
            skin.focus_ring.set(false);
            DefSubclassProc(hwnd, msg, w, l)
        }
        WM_TIMER if w == ANIMATE_TOOL => {
            let now = std::time::Instant::now();
            let mut redraw = None;
            let mut stop = true;
            if let Some(anim) = &mut *skin.tool_anim.borrow_mut()
                && !anim.settled
            {
                let (_, running) = anim.progress(now);
                redraw = Some((anim.from, anim.to));
                if running {
                    stop = false;
                } else {
                    anim.settled = true;
                }
            }
            if let Some((from, to)) = redraw {
                for id in [from, to] {
                    let child = GetDlgItem(hwnd, id as _);
                    if !child.is_null() {
                        RedrawWindow(
                            child,
                            null_mut(),
                            null_mut(),
                            RDW_INVALIDATE | RDW_UPDATENOW,
                        );
                    }
                }
            }
            if stop && skin.tool_timer.replace(false) {
                KillTimer(hwnd, ANIMATE_TOOL);
            }
            0
        }
        WM_SIZE if w != SIZE_MINIMIZED as usize => {
            let dpi = skin.fonts.borrow().dpi;
            let zoomed = IsZoomed(hwnd) != 0;
            if !skin.win11 {
                if zoomed {
                    SetWindowRgn(hwnd, null_mut(), 1);
                } else {
                    apply_round_region(hwnd, dpi);
                }
            }
            if zoomed {
                skin.shadow.borrow().show(false);
            } else if IsWindowVisible(hwnd) != 0 {
                skin.sync_shadow();
                skin.shadow.borrow().show(true);
            }
            let max_btn = GetDlgItem(hwnd, ui::MAXIMIZE as _);
            if !max_btn.is_null() {
                InvalidateRect(max_btn, null_mut(), 0);
            }
            DefSubclassProc(hwnd, msg, w, l)
        }
        WM_SHOWWINDOW => {
            if w != 0 && IsZoomed(hwnd) == 0 {
                skin.sync_shadow();
                skin.shadow.borrow().show(true);
            } else {
                skin.shadow.borrow().show(false);
            }
            0
        }
        WM_WINDOWPOSCHANGED if l != 0 => {
            let wp = &*(l as *const WINDOWPOS);
            if wp.flags & SWP_HIDEWINDOW != 0 || IsZoomed(hwnd) != 0 {
                skin.shadow.borrow().show(false);
            } else if IsWindowVisible(hwnd) != 0 {
                if wp.flags & SWP_NOSIZE == 0 {
                    skin.sync_shadow();
                } else {
                    skin.shadow.borrow().move_behind(hwnd, wp.x, wp.y);
                }
                if wp.flags & SWP_SHOWWINDOW != 0 {
                    skin.shadow.borrow().show(true);
                }
            }
            DefSubclassProc(hwnd, msg, w, l)
        }
        WM_SETTINGCHANGE => {
            if skin.refresh_theme() {
                PostMessageW(hwnd, EVENT, WM_SIZE as _, 0);
            }
            DefSubclassProc(hwnd, msg, w, l)
        }
        WM_DRAWITEM if l != 0 => {
            let item = &*(l as *const DRAWITEMSTRUCT);
            if item.CtlType != ODT_BUTTON {
                return DefSubclassProc(hwnd, msg, w, l);
            }
            skin.draw_button(item);
            1
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORBTN => {
            let dc = w as HDC;
            let child = l as HWND;
            let c = skin.colors.get();
            if GetDlgCtrlID(child) == LABEL {
                SetBkColor(dc, c.field);
                SetTextColor(dc, c.ink);
                SetDCBrushColor(dc, c.field);
                GetStockObject(DC_BRUSH) as _
            } else {
                let mut owner_rect = RECT::default();
                GetClientRect(hwnd, &mut owner_rect);
                let mut r = RECT::default();
                GetClientRect(child, &mut r);
                let mut pos = r;
                MapWindowPoints(child, hwnd, (&raw mut pos).cast(), 2);
                let bg = if layout::is_sidebar(owner_rect, skin.fonts.borrow().dpi) {
                    c.rail
                } else {
                    c.base
                };
                glassy(dc, r, bg, c.light, -pos.top, owner_rect.bottom - pos.top);
                SetBkMode(dc, TRANSPARENT as _);
                SetTextColor(dc, c.muted);
                GetStockObject(HOLLOW_BRUSH) as _
            }
        }
        _ => DefSubclassProc(hwnd, msg, w, l),
    }
}
