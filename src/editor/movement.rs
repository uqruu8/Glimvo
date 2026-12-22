use super::*;

pub(super) struct Mark {
    pub tool: usize,
    pub a: Pt,
    pub b: Pt,
    pub width: i32,
    pub ink: u32,
    pub step: u32,
    pub label: String,
    pub stroke: Vec<draw::Point>,
    pub offset: Pt,
}

impl Mark {
    fn shifted(&self, (dx, dy): Pt, s: &Shot) -> Pt {
        let (a, b) = match self.tool {
            TEXT => (self.a, self.a),
            STEP => (self.b, self.b),
            _ => (self.a, self.b),
        };
        let (mut x, mut y) = (a.0.min(b.0), a.1.min(b.1));
        let (mut right, mut bottom) = (a.0.max(b.0), a.1.max(b.1));
        for p in &self.stroke {
            x = x.min(p.X);
            y = y.min(p.Y);
            right = right.max(p.X);
            bottom = bottom.max(p.Y);
        }
        (
            (self.offset.0 + dx).clamp(-x, s.w - right),
            (self.offset.1 + dy).clamp(-y, s.h - bottom),
        )
    }
}

impl Editor {
    pub(super) fn begin_move(&mut self) -> bool {
        self.moving = self.last.is_some() && !self.undo.is_empty();
        self.moving
    }

    pub(super) fn swap_background(&mut self) -> Result<(), String> {
        self.undo
            .back_mut()
            .ok_or(tr!(Canvas))?
            .0
            .swap(&mut self.shot)
    }
    pub(super) unsafe fn render_move(
        &mut self,
        dc: HDC,
        bounds: Area,
        delta: Pt,
    ) -> Result<Pt, String> {
        let mark = self.last.as_ref().ok_or(tr!(Canvas))?;
        let s = &self.shot;
        let offset = mark.shifted(delta, s);
        let scale = |v: i32, size: i32, len: i32| {
            ((i64::from(v) * i64::from(size) + i64::from(len / 2)) / i64::from(len)) as i32
        };
        let map = |(x, y): Pt| {
            (
                bounds.x + scale(x + offset.0, bounds.w, s.w),
                bounds.y + scale(y + offset.1, bounds.h, s.h),
            )
        };
        let (a, b) = (map(mark.a), map(mark.b));
        let width = scale(mark.width, bounds.w, s.w).max(1);
        match mark.tool {
            STEP => draw::step(dc, b, mark.step, width, bounds)?,
            TEXT => draw::text(dc, a, &mark.label, width, None)?,
            tool => {
                self.stroke.clear();
                self.stroke.extend(mark.stroke.iter().map(|p| {
                    let (x, y) = map((p.X, p.Y));
                    draw::Point { X: x, Y: y }
                }));
                self.renderer
                    .shape(dc, tool, a, b, &self.stroke, (mark.ink, width))?;
            }
        }
        Ok(offset)
    }

    pub(super) fn delta(&self, a: Pt, b: Pt, f: Area) -> Pt {
        let scale = |delta: i32, len: i32, size: i32| {
            (f64::from(delta) * f64::from(len) / f64::from(size)).round() as i32
        };
        (
            scale(b.0 - a.0, self.shot.w, f.w),
            scale(b.1 - a.1, self.shot.h, f.h),
        )
    }

    pub(super) unsafe fn finish_move(&mut self, delta: Pt) -> Result<(), String> {
        self.moving = false;
        if delta == (0, 0) {
            return Ok(());
        }
        let r = Area {
            x: 0,
            y: 0,
            w: self.shot.w,
            h: self.shot.h,
        };
        let mut surface = screen::Surface::new(r.w, r.h)?;
        self.swap_background()?;
        let loaded = surface.load(&self.shot);
        self.swap_background()?;
        loaded?;
        let offset = self.render_move(surface.dc, r, delta)?;
        GdiFlush();
        let mut next = surface.region(r)?;
        next.redacted = self.shot.redacted;
        self.swap_background()?;
        let Some(change) = Change::between(&self.shot, &next) else {
            return self.swap_background();
        };
        self.shot = Arc::new(next);
        self.undo.back_mut().unwrap().0 = change;
        self.last.as_mut().unwrap().offset = offset;
        Ok(())
    }
}
