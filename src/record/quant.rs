const SHIFTS: [u32; 3] = [11, 5, 0];
const CELLS: usize = 1 << 16;
const COLORS: usize = 256;
#[derive(Clone, Copy)]
struct Region {
    start: usize,
    end: usize,
    pixels: u32,
    shift: u32,
    span: u32,
}
pub(super) struct Quantizer {
    levels: [u8; 256],
    histogram: Vec<u32>,
    cells: Vec<u16>,
    regions: Vec<Region>,
}
fn key(levels: &[u8; 256], p: &[u8; 4]) -> usize {
    let r = usize::from(levels[usize::from(p[2])]);
    let g = usize::from(levels[usize::from(p[1])]);
    let b = usize::from(levels[usize::from(p[0])]);
    ((r >> 1) << 11) | (g << 5) | (b >> 1)
}
fn measure(cells: &[u16], counts: &[u32], start: usize, end: usize) -> Region {
    let mut low = [63; 3];
    let mut high = [0; 3];
    let mut pixels = 0;
    for &cell in &cells[start..end] {
        pixels += counts[cell as usize];
        let r = (cell >> 11) * 2;
        let g = (cell >> 5) & 63;
        let b = (cell & 31) * 2;
        low = [low[0].min(r), low[1].min(g), low[2].min(b)];
        high = [high[0].max(r), high[1].max(g), high[2].max(b)];
    }
    let span = [high[0] - low[0], high[1] - low[1], high[2] - low[2]];
    let axis = if span[0] >= span[1] && span[0] >= span[2] {
        0
    } else if span[1] >= span[2] {
        1
    } else {
        2
    };
    Region {
        start,
        end,
        pixels,
        shift: SHIFTS[axis],
        span: u32::from(span[axis]),
    }
}
fn exact(pixels: &[[u8; 4]], indices: &mut [u8], palette: &mut Vec<u8>) -> bool {
    const SLOT_BITS: u32 = 10;
    let mut slots = [COLORS as u16; 1 << SLOT_BITS];
    let mut last = u32::MAX;
    let mut index = 0;
    for (&p, out) in pixels.iter().zip(indices) {
        let color = u32::from_le_bytes(p) & 0x00ff_ffff;
        if color != last {
            last = color;
            let rgb = [p[2], p[1], p[0]];
            let hash = color.wrapping_mul(0x9e37_79b9);
            let mut slot = (hash >> (u32::BITS - SLOT_BITS)) as usize;
            loop {
                let i = usize::from(slots[slot]);
                if i == COLORS {
                    if palette.len() == COLORS * 3 {
                        return false;
                    }
                    index = (palette.len() / 3) as u8;
                    slots[slot] = u16::from(index);
                    palette.extend_from_slice(&rgb);
                    break;
                }
                if palette[i * 3..i * 3 + 3] == rgb {
                    index = i as u8;
                    break;
                }
                slot = (slot + (hash as usize | 1)) & (slots.len() - 1);
            }
        }
        *out = index;
    }
    true
}
fn split(cells: &mut [u16], counts: &[u32], r: Region) -> usize {
    let mask = if r.shift == 5 { 63 } else { 31 };
    let axis = |cell: u16| ((cell >> r.shift) & mask) as usize;
    let mut weights = [0u32; 64];
    for &cell in &cells[r.start..r.end] {
        weights[axis(cell)] += counts[cell as usize];
    }
    let mut total = 0;
    let mut error = r.pixels;
    let mut cut = 0;
    for (value, count) in weights.into_iter().enumerate() {
        total += count;
        let diff = r.pixels.abs_diff(2 * total);
        if diff < error {
            cut = value;
            error = diff;
        }
        if total * 2 >= r.pixels {
            break;
        }
    }
    let mut mid = r.start;
    for i in r.start..r.end {
        if axis(cells[i]) <= cut {
            cells.swap(mid, i);
            mid += 1;
        }
    }
    mid
}
impl Quantizer {
    pub(super) fn new() -> Self {
        let mut levels = [0u8; 256];
        for (v, level) in levels.iter_mut().enumerate() {
            *level = if v < 64 { v / 2 } else { 32 + (v - 64) / 6 } as u8;
        }
        Self {
            levels,
            histogram: Vec::new(),
            cells: Vec::new(),
            regions: Vec::new(),
        }
    }
    pub(super) fn index(&mut self, bgra: &[u8], indices: &mut Vec<u8>, palette: &mut Vec<u8>) {
        palette.clear();
        let pixels = bgra.as_chunks::<4>().0;
        indices.resize(pixels.len(), 0);
        if exact(pixels, indices, palette) {
            return;
        }
        palette.clear();
        self.histogram.clear();
        self.histogram.resize(CELLS, 0);
        for p in pixels {
            self.histogram[key(&self.levels, p)] += 1;
        }
        self.cells.clear();
        for (cell, &n) in self.histogram.iter().enumerate() {
            if n != 0 {
                self.cells.push(cell as u16);
            }
        }
        let regions = &mut self.regions;
        regions.clear();
        regions.reserve(COLORS);
        regions.push(measure(&self.cells, &self.histogram, 0, self.cells.len()));
        while regions.len() < COLORS {
            let Some(at) = regions
                .iter()
                .enumerate()
                .filter(|(_, r)| r.end - r.start > 1)
                .max_by_key(|(_, r)| r.pixels * r.span)
                .map(|(i, _)| i)
            else {
                break;
            };
            let region = regions[at];
            let mid = split(&mut self.cells, &self.histogram, region);
            regions[at] = measure(&self.cells, &self.histogram, region.start, mid);
            regions.push(measure(&self.cells, &self.histogram, mid, region.end));
        }
        for (i, r) in regions.iter().enumerate() {
            for &cell in &self.cells[r.start..r.end] {
                self.histogram[cell as usize] = i as u32;
            }
        }
        let mut sums = [[0u32; 3]; COLORS];
        for (p, out) in pixels.iter().zip(indices) {
            *out = self.histogram[key(&self.levels, p)] as u8;
            let sum = &mut sums[usize::from(*out)];
            sum[0] += u32::from(p[2]);
            sum[1] += u32::from(p[1]);
            sum[2] += u32::from(p[0]);
        }
        for (sum, region) in sums.iter().zip(regions) {
            let n = region.pixels;
            palette.extend(sum.map(|c| ((c + n / 2) / n) as u8));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn run(bgra: &[u8]) -> (Vec<u8>, Vec<u8>) {
        let mut indices = vec![];
        let mut palette = vec![];
        Quantizer::new().index(bgra, &mut indices, &mut palette);
        (indices, palette)
    }
    #[test]
    fn flat_frame_is_exact() {
        let (indices, palette) = run(&[30, 20, 10, 0].repeat(64));
        assert_eq!(palette, [10, 20, 30]);
        assert!(indices.iter().all(|&i| i == 0));
    }
    #[test]
    fn dark_gradient_keeps_its_levels() {
        let mut data = Vec::new();
        for v in 0..64u8 {
            for tint in 0..8 {
                data.extend_from_slice(&[v + tint, v, v + 7 - tint, 0]);
            }
        }
        let (indices, palette) = run(&data);
        for (&i, p) in indices.iter().zip(data.as_chunks::<4>().0) {
            let rgb = &palette[usize::from(i) * 3..][..3];
            for (&out, &src) in rgb.iter().zip(p[..3].iter().rev()) {
                assert!(out.abs_diff(src) <= 4, "{out} vs {src}");
            }
        }
    }
    #[test]
    fn palette_reuse_ignores_alpha() {
        let mut q = Quantizer::new();
        let (mut indices, mut palette) = (vec![], vec![]);
        let mut data = Vec::new();
        for v in 0..=255u8 {
            data.extend_from_slice(&[255 - v, v, 32, v]);
        }
        q.index(&data, &mut indices, &mut palette);
        assert_eq!(palette.len(), 768);
        assert!(q.histogram.is_empty());
        data.extend_from_slice(&[0, 0, 0, 0]);
        q.index(&data, &mut indices, &mut palette);
        assert_eq!(indices.len(), 257);
        assert!(palette.len() <= 768);
        q.index(&[3, 2, 1, 0, 3, 2, 1, 255], &mut indices, &mut palette);
        assert_eq!(indices, [0, 0]);
        assert_eq!(palette, [1, 2, 3]);
    }
    #[test]
    #[ignore = "measure GIF palette selection in a release build"]
    fn palette_timing() {
        let mut q = Quantizer::new();
        let (mut indices, mut palette) = (vec![], vec![]);
        let mut data = vec![0u8; 960 * 720 * 4];
        for scene in ["gradient", "color", "noise"] {
            let mut seed = 12345u32;
            for (i, p) in data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let (x, y) = (i % 960, i / 960);
                let v = (x / 15) as u8;
                *p = match scene {
                    "gradient" => [v, v, v, 0],
                    "color" => [(x / 4) as u8, (y / 3) as u8, ((x + y) / 7) as u8, 0],
                    _ => {
                        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                        seed.to_be_bytes()
                    }
                };
            }
            q.index(&data, &mut indices, &mut palette);
            let mut times = [std::time::Duration::ZERO; 100];
            for t in &mut times {
                let start = std::time::Instant::now();
                q.index(std::hint::black_box(&data), &mut indices, &mut palette);
                *t = start.elapsed();
                std::hint::black_box((&indices, &palette));
            }
            times.sort_unstable();
            println!(
                "{scene} 960x720 median {:?}, p95 {:?}",
                times[49], times[94]
            );
        }
    }
    #[test]
    fn busy_frame_fits_the_palette() {
        let mut seed = 12345u32;
        let mut bgra = vec![];
        for _ in 0..50_000 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let [_, a, b, c] = seed.to_le_bytes();
            bgra.extend_from_slice(&[a, b, c, 0]);
        }
        let (indices, palette) = run(&bgra);
        assert_eq!(indices.len(), 50_000);
        assert!(palette.len() <= 768);
        assert_eq!(palette.len() % 3, 0);
        assert!(indices.iter().all(|&i| usize::from(i) * 3 < palette.len()));
    }
}
