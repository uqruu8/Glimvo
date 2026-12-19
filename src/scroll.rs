use super::*;

pub struct Scroll {
    pub area: Area,
    pub image: Shot,
    pub parts: usize,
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
            image,
            parts: 1,
        })
    }

    pub fn append(&mut self, next: Shot) -> Result<(), String> {
        let (w, h) = (self.area.w, self.area.h);
        if !next.valid() || !self.image.valid() || next.w != w || next.h != h {
            return Err(tr!(SizeChanged).into());
        }
        let stride = w as usize * 4;
        let tail = &self.image.data[self.image.data.len() - next.data.len()..];
        if tail == next.data {
            return Err(tr!(NoChange).into());
        }

        let rows: Vec<_> = next.data.chunks_exact(stride).collect();
        let advance = |mut k: usize, row: &[u8], prefix: &[usize]| {
            while k > 0 && rows[k] != row {
                k = prefix[k - 1]
            }
            k + usize::from(rows[k] == row)
        };
        let mut prefix = vec![0; rows.len()];
        for i in 1..rows.len() {
            prefix[i] = advance(prefix[i - 1], rows[i], &prefix)
        }
        let mut k = 0;
        for row in tail.chunks_exact(stride) {
            k = advance(k, row, &prefix)
        }
        let min = (rows.len() / 5).max(24);
        if k < min || prefix[k - 1] >= min || rows[..k].iter().all(|row| *row == rows[0]) {
            return Err(tr!(Overlap).into());
        }
        let extra = &next.data[k * stride..];
        if self.image.data.len() + extra.len() > 128 * 1024 * 1024
            || self.image.h + h - k as i32 > 32000
        {
            return Err(tr!(ScrollLimit).into());
        }
        self.image
            .data
            .try_reserve_exact(extra.len())
            .map_err(|_| tr!(Memory).to_owned())?;
        self.image.data.extend_from_slice(extra);
        self.image.h += h - k as i32;
        self.parts += 1;
        Ok(())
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
        for y in [0, 80, 110] {
            assert!(s.append(page(y)).is_err())
        }
        assert_eq!(s.image.data, page(0).data);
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
