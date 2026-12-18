use std::{fs, io::Write};

const BASE: [u8; 3] = [23, 20, 32];
const VIOLET: [u8; 3] = [174, 151, 255];
const WHITE: [u8; 3] = [247, 245, 255];

fn sample(x: f64, y: f64, recording: bool) -> Option<[u8; 3]> {
    let d = |cx: f64, cy: f64| (x - cx).powi(2) + (y - cy).powi(2);
    if d(x.clamp(7., 25.), y.clamp(7., 25.)) > 49. {
        return None;
    }
    if recording {
        return Some(if (9.0..23.0).contains(&x) && (9.0..23.0).contains(&y) {
            [255, 104, 128]
        } else {
            BASE
        });
    }
    if (x - 24.).abs() + (y - 8.).abs() < 5. {
        return Some(WHITE);
    }
    let shell = d(x.clamp(12., 20.), y.clamp(12., 20.)) <= 49.;
    let hole = d(x.clamp(12., 20.), y.clamp(12., 20.)) < 4.;
    let open = x >= 17. && y < 15.;
    let bar = (15.0..27.0).contains(&x) && (15.0..20.0).contains(&y);
    Some(if (shell && !hole && !open) || bar {
        VIOLET
    } else {
        BASE
    })
}
fn png(n: usize, recording: bool) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            let mut sum = [0u32; 3];
            let mut count = 0;
            for j in 0..8 {
                for i in 0..8 {
                    let scale = |v: usize| (v as f64 + 0.5) * 4. / n as f64;
                    if let Some(rgb) = sample(scale(8 * x + i), scale(8 * y + j), recording) {
                        for k in 0..3 {
                            sum[k] += rgb[k] as u32
                        }
                        count += 1;
                    }
                }
            }
            pixels.extend(sum.map(|v| (v / count.max(1)) as u8));
            pixels.push(((count * 255 + 32) / 64) as u8);
        }
    }
    let mut out = vec![];
    let mut encoder = png::Encoder::new(&mut out, n as u32, n as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&pixels)
        .unwrap();
    out
}
fn ico(path: &str, sizes: &[usize], rec: bool) {
    let mut header = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut data = vec![];
    for &n in sizes {
        let img = png(n, rec);
        if n == 256 && !rec {
            fs::write("assets/Glimvo.png", &img).unwrap()
        }
        header.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        header.extend((img.len() as u32).to_le_bytes());
        header.extend(((6 + 16 * sizes.len() + data.len()) as u32).to_le_bytes());
        data.extend(img)
    }
    let mut f = fs::File::create(path).unwrap();
    f.write_all(&header).unwrap();
    f.write_all(&data).unwrap();
}
fn main() {
    fs::create_dir_all("assets").unwrap();
    ico("assets/Glimvo.ico", &[16, 24, 32, 48, 64, 128, 256], false);
    ico("assets/recording.ico", &[16, 24, 32], true);
}
