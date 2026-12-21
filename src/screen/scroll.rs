use super::*;
use std::ops::Range;

pub struct Scroll {
    pub area: Area,
    pub image: Shot,
    pub parts: usize,
    body: Range<usize>,
}

fn same(a: &[u8], b: &[u8]) -> bool {
    a == b
        || a.as_chunks::<4>()
            .0
            .iter()
            .zip(b.as_chunks::<4>().0)
            .all(|(x, y)| x[..3] == y[..3])
}

fn displacement(previous: &[u8], next: &[u8], stride: usize) -> Option<usize> {
    let count = next.len() / stride;
    let min = (count / 5).max(24);
    if count <= min {
        return None;
    }
    let row = |i| &next[i * stride..(i + 1) * stride];
    let advance = |mut k: usize, data: &[u8], prefix: &[usize]| {
        while !same(row(k), data) {
            if k == 0 {
                return 0;
            }
            k = prefix[k - 1];
        }
        k + 1
    };
    let mut prefix = vec![0; count];
    for i in 1..count {
        prefix[i] = advance(prefix[i - 1], row(i), &prefix);
    }
    let mut k = 0;
    for data in previous.chunks_exact(stride) {
        k = advance(k, data, &prefix);
    }
    (k >= min && prefix[k - 1] < min.min(k.div_ceil(2))).then_some((count - k) * stride)
}

fn moving_body(previous: &[u8], next: &[u8], stride: usize) -> Option<(Range<usize>, usize)> {
    let rows = previous.chunks_exact(stride).zip(next.chunks_exact(stride));
    let changed = |(a, b): (&[u8], &[u8])| !same(a, b);
    let mut top = rows.clone().position(changed)? * stride;
    let mut end = (rows.clone().rposition(changed)? + 1) * stride;
    if top == 0 && end == next.len() {
        return None;
    }
    let delta = displacement(&previous[top..end], &next[top..end], stride)?;
    let aligned = |y| {
        same(
            &previous[y + delta..y + delta + stride],
            &next[y..y + stride],
        )
    };
    while top > 0 && aligned(top - stride) {
        top -= stride;
    }
    while end < next.len() && aligned(end - delta) {
        end += stride;
    }
    Some((top..end, delta))
}

impl Scroll {
    pub fn new(area: Area, image: Shot) -> Result<Self, String> {
        if !image.valid() || image.w != area.w || image.h != area.h {
            return Err(tr!(SizeChanged).into());
        }
        if image.data.len() > 128 * 1024 * 1024 || image.h > 32000 {
            return Err(tr!(ScrollLimit).into());
        }
        if area.h < 80 || area.w < 20 {
            return Err(tr!(SmallScroll).into());
        }
        Ok(Self {
            area,
            body: 0..image.data.len(),
            image,
            parts: 1,
        })
    }

    pub fn append(&mut self, next: Shot) -> Result<bool, String> {
        let (w, h) = (self.area.w, self.area.h);
        if !next.valid() || !self.image.valid() || next.w != w || next.h != h {
            return Err(tr!(SizeChanged).into());
        }
        let stride = w as usize * 4;
        let tail = &self.image.data[self.image.data.len() - next.data.len()..];
        let body = self.body.clone();
        if !same(&self.image.data[..body.start], &next.data[..body.start])
            || !same(&tail[body.end..], &next.data[body.end..])
        {
            return Err(tr!(Overlap).into());
        }
        if same(&tail[body.clone()], &next.data[body.clone()]) {
            return Ok(false);
        }
        let (body, extra) =
            match displacement(&tail[body.clone()], &next.data[body.clone()], stride) {
                Some(delta) => (body, delta),
                None if self.parts == 1 => {
                    moving_body(tail, &next.data, stride).ok_or(tr!(Overlap))?
                }
                None => return Err(tr!(Overlap).into()),
            };
        let height = self.image.h + (extra / stride) as i32;
        if self.image.data.len() + extra > 128 * 1024 * 1024 || height > 32000 {
            return Err(tr!(ScrollLimit).into());
        }
        self.image
            .data
            .try_reserve_exact(extra)
            .map_err(|_| tr!(Memory).to_owned())?;
        let footer = next.data.len() - body.end;
        self.image.data.truncate(self.image.data.len() - footer);
        self.image
            .data
            .extend_from_slice(&next.data[body.end - extra..]);
        self.body = body;
        self.image.h = height;
        self.parts += 1;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn page(y: usize) -> Shot {
        let mut data = Vec::new();
        for i in y..y + 100 {
            data.extend([i as u8; 80])
        }
        Shot {
            redacted: false,
            w: 20,
            h: 100,
            data,
        }
    }
    fn session() -> Scroll {
        Scroll::new(Area::between((-20, 0), (0, 100)), page(0)).unwrap()
    }
    #[test]
    fn incorrect_pixels() {
        let mut s = session();
        let mut bad = page(20);
        bad.data.pop();
        assert!(s.append(bad).is_err());
        assert_eq!(s.parts, 1)
    }
    #[test]
    fn join_twice() {
        let mut s = session();
        s.append(page(44)).unwrap();
        s.append(page(105)).unwrap();
        assert_eq!(s.image.h, 205);
        assert_eq!(s.parts, 3);
        for (i, row) in s.image.data.as_chunks::<80>().0.iter().enumerate() {
            assert_eq!(*row, [i as u8; 80])
        }
    }
    #[test]
    fn failed_match_preserves_previous() {
        let mut s = session();
        for y in [80, 110] {
            assert!(s.append(page(y)).is_err())
        }
        assert_eq!(s.image.data, page(0).data);
    }
    fn fixed(y: usize) -> Shot {
        let mut shot = page(y);
        shot.data[..9 * 80].fill(240);
        shot.data[93 * 80..].fill(241);
        shot
    }

    #[test]
    fn fixed_edges_stay_once_and_short_last_step_does_not_drift() {
        let mut s = Scroll::new(session().area, fixed(0)).unwrap();
        for y in [35, 74, 98, 99] {
            assert!(s.append(fixed(y)).unwrap());
        }
        assert!(!s.append(fixed(99)).unwrap());
        assert_eq!((s.image.h, s.parts), (199, 5));
        for (i, row) in s.image.data.as_chunks::<80>().0.iter().enumerate() {
            let value = if i < 9 {
                240
            } else if i >= 192 {
                241
            } else {
                i as u8
            };
            assert_eq!(*row, [value; 80]);
        }
    }
    #[test]
    fn blank_margins_are_not_frozen_as_part_of_the_header() {
        let view = |y| {
            let mut shot = fixed(y);
            for (i, row) in shot.data.as_chunks_mut::<80>().0.iter_mut().enumerate() {
                if (9..93).contains(&i) && matches!(y + i, 9 | 44 | 92 | 127) {
                    row.fill(245);
                }
            }
            shot
        };
        let mut s = Scroll::new(session().area, view(0)).unwrap();
        for y in [35, 75] {
            assert!(s.append(view(y)).unwrap());
        }
        assert_eq!(s.image.h, 175);
        assert_eq!(s.body, 9 * 80..93 * 80);
    }
    #[test]
    fn ignores_alpha_and_repeated_bottom() {
        let mut s = session();
        let mut next = page(46);
        for px in next.data.as_chunks_mut::<4>().0 {
            px[3] = 0;
        }
        assert!(s.append(next).unwrap());
        for _ in 0..3 {
            assert!(!s.append(page(46)).unwrap());
        }
        assert_eq!((s.image.h, s.parts), (146, 2));
    }
    #[test]
    fn rejected_seam_can_be_retried() {
        let mut s = Scroll::new(session().area, fixed(0)).unwrap();
        assert!(s.append(fixed(37)).unwrap());
        let before = s.image.data.clone();
        let mut damaged = fixed(72);
        damaged.data[25 * 80] ^= 1;
        assert!(s.append(damaged).is_err());
        assert_eq!(s.image.data, before);
        assert!(s.append(fixed(72)).unwrap());
        assert_eq!((s.image.h, s.parts), (172, 3));
    }
    #[test]
    fn short_periodic_overlap_is_ambiguous() {
        let mut s = session();
        let mut next = page(76);
        for i in 0..24 {
            let color = (i % 3 + 200) as u8;
            s.image.data[(76 + i) * 80..(77 + i) * 80].fill(color);
            next.data[i * 80..(i + 1) * 80].fill(color);
        }
        assert!(s.append(next).is_err());
        assert_eq!(s.parts, 1);
    }
    #[test]
    fn repeated_rows_are_ambiguous() {
        let mut s = session();
        s.image.data[40 * 80..].fill(0);
        let mut next = page(55);
        next.data[..60 * 80].fill(0);
        assert!(s.append(next).is_err())
    }
}
