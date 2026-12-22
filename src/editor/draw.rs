use super::*;
pub use gp::Point;
use windows_sys::Win32::Graphics::GdiPlus as gp;

fn check(status: gp::Status) -> Result<(), String> {
    if status == gp::Ok {
        Ok(())
    } else {
        Err(tr!(DrawFailed).into())
    }
}

pub struct Renderer(usize);
impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe { gp::GdiplusShutdown(self.0) }
    }
}
struct Graphics(*mut gp::GpGraphics);
impl Drop for Graphics {
    fn drop(&mut self) {
        unsafe {
            gp::GdipDeleteGraphics(self.0);
        }
    }
}
struct Pen(*mut gp::GpPen);
impl Drop for Pen {
    fn drop(&mut self) {
        unsafe {
            gp::GdipDeletePen(self.0);
        }
    }
}
struct Brush(*mut gp::GpSolidFill);
impl Drop for Brush {
    fn drop(&mut self) {
        unsafe {
            gp::GdipDeleteBrush(self.0.cast());
        }
    }
}
struct Path(*mut gp::GpPath);
impl Drop for Path {
    fn drop(&mut self) {
        unsafe {
            gp::GdipDeletePath(self.0);
        }
    }
}

unsafe fn highlight(
    g: *mut gp::GpGraphics,
    brush: *mut gp::GpBrush,
    r: Area,
    width: i32,
) -> Result<(), String> {
    let d = (2 * width).min(r.w).min(r.h);
    if d < 3 {
        return check(gp::GdipFillRectangleI(g, brush, r.x, r.y, r.w, r.h));
    }
    let mut path = null_mut();
    check(gp::GdipCreatePath(gp::FillModeAlternate, &mut path))?;
    let _path = Path(path);
    let right = r.x + r.w - d;
    let bottom = r.y + r.h - d;
    for (x, y, start) in [
        (r.x, r.y, 180.),
        (right, r.y, 270.),
        (right, bottom, 0.),
        (r.x, bottom, 90.),
    ] {
        check(gp::GdipAddPathArcI(path, x, y, d, d, start, 90.))?;
    }
    check(gp::GdipClosePathFigure(path))?;
    check(gp::GdipFillPath(g, brush, path))
}

impl Renderer {
    pub fn new() -> Result<Self, String> {
        let mut token = 0;
        let input = gp::GdiplusStartupInput {
            GdiplusVersion: 1,
            SuppressExternalCodecs: 1,
            ..Default::default()
        };
        unsafe {
            check(gp::GdiplusStartup(&mut token, &input, null_mut()))?;
        }
        Ok(Self(token))
    }
    pub unsafe fn shape(
        &self,
        dc: HDC,
        tool: usize,
        a: Pt,
        b: Pt,
        stroke: &[Point],
        (ink, width): (u32, i32),
    ) -> Result<(), String> {
        let r = Area::between(a, b);
        if !matches!(tool, ARROW | PEN) && (r.w == 0 || r.h == 0) {
            return Ok(());
        }
        let mut g = null_mut();
        check(gp::GdipCreateFromHDC(dc, &mut g))?;
        let _graphics = Graphics(g);
        check(gp::GdipSetSmoothingMode(g, gp::SmoothingModeAntiAlias))?;
        let color = 0xff000000 | ink;
        if tool == HIGHLIGHT || tool == PEN && stroke.len() < 2 {
            let mut brush = null_mut();
            let color = if tool == HIGHLIGHT { ink } else { color };
            check(gp::GdipCreateSolidFill(color, &mut brush))?;
            let _brush = Brush(brush);
            if tool == HIGHLIGHT {
                return highlight(g, brush.cast(), r, width);
            }
            return check(gp::GdipFillEllipseI(
                g,
                brush.cast(),
                a.0 - width / 2,
                a.1 - width / 2,
                width,
                width,
            ));
        }
        let mut pen = null_mut();
        check(gp::GdipCreatePen1(
            color,
            width as f32,
            gp::UnitPixel,
            &mut pen,
        ))?;
        let _pen = Pen(pen);
        check(gp::GdipSetPenStartCap(pen, gp::LineCapRound))?;
        check(gp::GdipSetPenEndCap(pen, gp::LineCapRound))?;
        check(gp::GdipSetPenLineJoin(pen, gp::LineJoinRound))?;
        check(match tool {
            ARROW => {
                let dx = (a.0 - b.0) as f32;
                let dy = (a.1 - b.1) as f32;
                let length = dx.hypot(dy);
                if length < 1.0 {
                    return Ok(());
                }
                let scale = (width as f32 * 5.0 / length).min(0.8);
                let wing = |side: f32| gp::PointF {
                    X: b.0 as f32 + scale * (0.89 * dx - side * 0.46 * dy),
                    Y: b.1 as f32 + scale * (0.89 * dy + side * 0.46 * dx),
                };
                let tip = gp::PointF {
                    X: b.0 as f32,
                    Y: b.1 as f32,
                };
                check(gp::GdipDrawLineI(g, pen, a.0, a.1, b.0, b.1))?;
                gp::GdipDrawLines(g, pen, [wing(-1.0), tip, wing(1.0)].as_ptr(), 3)
            }
            ELLIPSE => gp::GdipDrawEllipseI(g, pen, r.x, r.y, r.w, r.h),
            PEN => gp::GdipDrawLinesI(g, pen, stroke.as_ptr(), stroke.len() as i32),
            _ => gp::GdipDrawRectangleI(g, pen, r.x, r.y, r.w, r.h),
        })
    }
}

pub(crate) unsafe fn tool_icon(dc: HDC, id: usize, rect: RECT, color: u32) -> bool {
    let paths: &[&[(u8, u8)]] = match id {
        ARROW => &[&[(2, 14), (14, 2), (6, 2)], &[(14, 2), (14, 10)]],
        BOX => &[&[(1, 3), (15, 3), (15, 13), (1, 13), (1, 3)]],
        ELLIPSE => &[],
        PEN => &[
            &[(1, 15), (2, 11), (12, 1), (15, 4), (5, 14), (1, 15)],
            &[(10, 3), (13, 6)],
        ],
        TEXT => &[
            &[(2, 5), (2, 2), (14, 2), (14, 5)],
            &[(8, 2), (8, 14)],
            &[(5, 14), (11, 14)],
        ],
        STEP => &[&[(6, 6), (8, 4), (8, 12)], &[(6, 12), (10, 12)]],
        HIGHLIGHT => &[
            &[(3, 9), (11, 1), (15, 5), (7, 13), (3, 9)],
            &[(1, 14), (4, 10), (6, 12), (4, 14), (1, 14)],
            &[(9, 15), (15, 15)],
        ],
        PIXEL => &[
            &[(1, 1), (6, 1), (6, 6), (1, 6), (1, 1)],
            &[(10, 2), (14, 2), (14, 6), (10, 6), (10, 2)],
            &[(2, 10), (6, 10), (6, 14), (2, 14), (2, 10)],
            &[(9, 9), (15, 9), (15, 15), (9, 15), (9, 9)],
        ],
        REDACT => &[
            &[(1, 4), (15, 4), (15, 12), (1, 12), (1, 4)],
            &[(2, 6), (14, 6), (14, 8), (2, 8), (2, 10), (14, 10)],
        ],
        CROP => &[&[(4, 1), (4, 12), (15, 12)], &[(1, 4), (12, 4), (12, 15)]],
        _ => return false,
    };
    let scale = (rect.bottom - rect.top) as f32 / 48.0;
    let x = (rect.left + rect.right - 1) as f32 * 0.5 - 8.0 * scale;
    let y = rect.top as f32 + 6.0 * scale;
    let mut g = null_mut();
    if gp::GdipCreateFromHDC(dc, &mut g) != gp::Ok {
        return false;
    }
    let _graphics = Graphics(g);
    gp::GdipSetSmoothingMode(g, gp::SmoothingModeAntiAlias);
    let mut pen = null_mut();
    if gp::GdipCreatePen1(
        0xff000000 | theme::rgb(color),
        1.55 * scale,
        gp::UnitPixel,
        &mut pen,
    ) != gp::Ok
    {
        return false;
    }
    let _pen = Pen(pen);
    gp::GdipSetPenLineJoin(pen, gp::LineJoinRound);
    gp::GdipSetPenStartCap(pen, gp::LineCapRound);
    gp::GdipSetPenEndCap(pen, gp::LineCapRound);
    if matches!(id, ELLIPSE | STEP) {
        let inset = if id == STEP { 1.0 } else { 3.0 };
        gp::GdipDrawEllipse(
            g,
            pen,
            x + scale,
            y + inset * scale,
            14.0 * scale,
            (16.0 - inset * 2.0) * scale,
        );
    }
    for path in paths {
        let mut storage = [gp::PointF { X: 0.0, Y: 0.0 }; 6];
        let Some(points) = storage.get_mut(..path.len()) else {
            return false;
        };
        for (point, &(px, py)) in points.iter_mut().zip(*path) {
            point.X = x + f32::from(px) * scale;
            point.Y = y + f32::from(py) * scale;
        }
        if gp::GdipDrawLines(g, pen, points.as_ptr(), points.len() as i32) != gp::Ok {
            return false;
        }
    }
    true
}

pub unsafe fn step(
    dc: HDC,
    (x, y): Pt,
    number: u32,
    width: i32,
    bounds: Area,
) -> Result<(), String> {
    let label = number.to_string();
    let size = width.min(bounds.w).min(bounds.h);
    let left = (x - size / 2).clamp(bounds.x, bounds.x + bounds.w - size);
    let top = (y - size / 2).clamp(bounds.y, bounds.y + bounds.h - size);
    let rect = RECT {
        left,
        top,
        right: left + size,
        bottom: top + size,
    };
    {
        let mut g = null_mut();
        check(gp::GdipCreateFromHDC(dc, &mut g))?;
        let _graphics = Graphics(g);
        check(gp::GdipSetSmoothingMode(g, gp::SmoothingModeAntiAlias))?;
        for (pad, color) in [(0, theme::ACCENT), ((size / 11).max(1), theme::BASE)] {
            let diameter = size - 2 * pad;
            if diameter <= 0 {
                break;
            }
            let mut brush = null_mut();
            check(gp::GdipCreateSolidFill(
                0xff000000 | theme::rgb(color),
                &mut brush,
            ))?;
            let _brush = Brush(brush);
            check(gp::GdipFillEllipseI(
                g,
                brush.cast(),
                left + pad,
                top + pad,
                diameter,
                diameter,
            ))?;
        }
    }
    let height = (size * 11 / 20)
        .min(size * 10 / (label.len() as i32 * 9))
        .max(1);
    text(dc, (left, top), &label, height, Some(rect))
}

pub unsafe fn text(
    dc: HDC,
    a: Pt,
    label: &str,
    height: i32,
    marker: Option<RECT>,
) -> Result<(), String> {
    let font = CreateFontW(
        -height,
        0,
        0,
        0,
        700,
        0,
        0,
        0,
        DEFAULT_CHARSET as _,
        0,
        0,
        ANTIALIASED_QUALITY as _,
        0,
        windows_sys::w!("Segoe UI"),
    );
    if font.is_null() {
        return Err(last());
    }
    let prev = SelectObject(dc, font);
    SetTextColor(dc, theme::INK);
    SetBkColor(dc, theme::SURFACE);
    let text = wide(label);
    let ok = !prev.is_null()
        && if let Some(mut rect) = marker {
            SetBkMode(dc, TRANSPARENT as _);
            SetTextAlign(dc, TA_LEFT);
            DrawTextW(
                dc,
                text.as_ptr(),
                -1,
                &mut rect,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            ) != 0
        } else {
            SetTextAlign(dc, if i18n::rtl() { TA_RTLREADING } else { TA_LEFT });
            TextOutW(dc, a.0, a.1, text.as_ptr(), text.len() as i32 - 1) != 0
        };
    SelectObject(dc, prev);
    DeleteObject(font);
    if ok {
        Ok(())
    } else {
        Err(tr!(DrawFailed).into())
    }
}
