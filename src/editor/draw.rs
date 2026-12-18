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
        width: i32,
    ) -> Result<(), String> {
        let r = Area::between(a, b);
        if !matches!(tool, ARROW | PEN) && (r.w == 0 || r.h == 0) {
            return Ok(());
        }
        let mut g = null_mut();
        check(gp::GdipCreateFromHDC(dc, &mut g))?;
        let _graphics = Graphics(g);
        check(gp::GdipSetSmoothingMode(g, gp::SmoothingModeAntiAlias))?;
        let violet = 0xff000000 | theme::rgb(theme::ACCENT);
        if tool == HIGHLIGHT || tool == PEN && stroke.len() < 2 {
            let mut brush = null_mut();
            let color = if tool == HIGHLIGHT {
                0x74ffdb46
            } else {
                violet
            };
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
            violet,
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

pub unsafe fn text(dc: HDC, a: Pt, label: &str, width: i32) -> Result<(), String> {
    let font = CreateFontW(
        -width * 8,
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
    SetTextAlign(dc, if i18n::rtl() { TA_RTLREADING } else { TA_LEFT });
    let ok = !prev.is_null() && TextOutW(dc, a.0, a.1, text.as_ptr(), text.len() as i32 - 1) != 0;
    SelectObject(dc, prev);
    DeleteObject(font);
    if ok {
        Ok(())
    } else {
        Err(tr!(DrawFailed).into())
    }
}
