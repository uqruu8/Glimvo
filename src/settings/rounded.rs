use super::*;

pub(crate) struct Corners {
    tile: screen::Surface,
    side: i32,
    cached: Option<(i32, u32, u32)>,
}

fn coverage(x: i32, y: i32, radius: i32) -> u32 {
    let (x, y, r) = (x * 8, y * 8, radius * 8);
    let square = |v: i32| v * v;
    if square(x) + square(y) >= square(r) {
        return 0;
    }
    if square(x + 8) + square(y + 8) <= square(r) {
        return 16;
    }
    let mut count = 0;
    for j in [1, 3, 5, 7] {
        for i in [1, 3, 5, 7] {
            count += u32::from(square(x + i) + square(y + j) <= square(r));
        }
    }
    count
}

impl Corners {
    pub(crate) fn new(dpi: i32) -> Result<Self, String> {
        let side = 48 * dpi / 96;
        Ok(Self {
            tile: screen::Surface::new(side, side)?,
            side,
            cached: None,
        })
    }

    fn render(&mut self, r: i32, fill: u32, edge: u32) {
        let pixels = self.tile.pixels_mut();
        for y in 0..r {
            for x in 0..r {
                let outer = coverage(x, y, r);
                let inner = if fill == edge {
                    outer
                } else {
                    coverage(x, y, r - 1)
                };
                let channel = |shift: u32| {
                    let a = (fill >> shift) & 255;
                    let b = (edge >> shift) & 255;
                    ((a * inner + b * (outer - inner) + 8) / 16) as u8
                };
                let bgra = [
                    channel(16),
                    channel(8),
                    channel(0),
                    ((255 * outer + 8) / 16) as u8,
                ];
                for row in [r - 1 - y, r + y] {
                    for col in [r - 1 - x, r + x] {
                        pixels[(row * self.side + col) as usize] = bgra;
                    }
                }
            }
        }
    }

    pub(crate) unsafe fn draw(&mut self, dc: HDC, area: RECT, radius: i32, fill: u32, edge: u32) {
        let RECT {
            left,
            top,
            right,
            bottom,
        } = area;
        let r = radius
            .min((right - left) / 2)
            .min((bottom - top) / 2)
            .min(self.side / 2);
        let block = |left, top, right, bottom, color| {
            if right > left && bottom > top {
                SetDCBrushColor(dc, color);
                FillRect(
                    dc,
                    &RECT {
                        left,
                        top,
                        right,
                        bottom,
                    },
                    GetStockObject(DC_BRUSH),
                );
            }
        };
        if r <= 0 {
            block(left, top, right, bottom, fill);
            return;
        }
        if self.cached != Some((r, fill, edge)) {
            self.render(r, fill, edge);
            self.cached = Some((r, fill, edge));
        }
        let mode = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as _,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as _,
        };
        for (x, sx) in [(left, 0), (right - r, r)] {
            for (y, sy) in [(top, 0), (bottom - r, r)] {
                if GdiAlphaBlend(dc, x, y, r, r, self.tile.dc, sx, sy, r, r, mode) == 0 {
                    SetDCBrushColor(dc, fill);
                    SetDCPenColor(dc, edge);
                    RoundRect(dc, left, top, right, bottom, r * 2, r * 2);
                    return;
                }
            }
        }
        block(left + r, top, right - r, bottom, fill);
        block(left, top + r, left + r, bottom - r, fill);
        block(right - r, top + r, right, bottom - r, fill);
        if edge != fill {
            block(left + r, top, right - r, top + 1, edge);
            block(left + r, bottom - 1, right - r, bottom, edge);
            block(left, top + r, left + 1, bottom - r, edge);
            block(right - 1, top + r, right, bottom - r, edge);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transparent_edges_and_symmetric_coverage() {
        let mut corners = Corners::new(96).unwrap();
        corners.render(24, 0xffffff, 0xffffff);
        let px = corners.tile.pixels_mut();
        assert_eq!(px[0], [0; 4]);
        assert_eq!(px[24 * 48 + 24], [255; 4]);
        assert!(px.iter().any(|p| (1..255).contains(&p[3])));
        for row in px.as_chunks::<48>().0 {
            assert!(row.iter().eq(row.iter().rev()));
            assert!(row.iter().all(|p| *p == [p[3]; 4]));
        }
    }
}
