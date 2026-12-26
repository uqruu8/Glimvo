use std::{fs, io::Write};

fn mix3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}
fn sd_rrect(x: f64, y: f64, cx: f64, cy: f64, hw: f64, hh: f64, r: f64) -> f64 {
    let dx = (x - cx).abs() - (hw - r);
    let dy = (y - cy).abs() - (hh - r);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r
}
fn sample(x: f64, y: f64, recording: bool) -> Option<[u8; 3]> {
    let d_tile = sd_rrect(x, y, 16.0, 16.0, 14.6, 14.6, 6.9);
    if d_tile > 0.0 {
        return None;
    }
    let mut col = mix3([34.0, 30.0, 51.0], [15.0, 13.0, 24.0], (x + y) / 64.0);
    let r_sheen = (x - 7.7).hypot(y - 5.8) / 23.0;
    if r_sheen < 1.0 {
        let s = 1.0 - r_sheen * r_sheen * (3.0 - 2.0 * r_sheen);
        col = mix3(col, [155.0, 130.0, 255.0], 0.26 * s);
    }
    if d_tile > -0.32 {
        let rt = (1.0 - y / 32.0).clamp(0.0, 1.0);
        col = mix3(col, [255.0, 255.0, 255.0], 0.05 + 0.19 * rt * rt);
    }
    if recording {
        let rg = (x - 16.0).hypot(y - 16.0) / 11.0;
        if rg < 1.0 {
            let g = 1.0 - rg * rg * (3.0 - 2.0 * rg);
            col = mix3(col, [255.0, 82.0, 110.0], 0.30 * g);
        }
        if sd_rrect(x, y, 16.0, 16.0, 6.0, 6.0, 2.2) <= 0.0 {
            col = mix3(
                [255.0, 132.0, 148.0],
                [235.0, 68.0, 96.0],
                (x + y - 20.0) / 24.0,
            );
        }
        return Some(col.map(|v| v.round().clamp(0.0, 255.0) as u8));
    }
    let rd = (x - 22.38).hypot(y - 16.0) / 5.2;
    if rd < 1.0 {
        let g = 1.0 - rd * rd * (3.0 - 2.0 * rd);
        col = mix3(col, [255.0, 184.0, 77.0], 0.34 * g);
    }
    let d_outer = sd_rrect(x, y, 17.5, 16.0, 10.8, 7.47, 5.35);
    let d_inner = sd_rrect(x, y, 19.0, 16.0, 9.0, 4.15, 2.03);
    let d_c_cut = d_outer.max(-d_inner).max(x - 21.94);
    let d_cap_top = (x - 21.94).hypot(y - 10.19) - 1.66;
    let d_cap_bot = (x - 21.94).hypot(y - 21.81) - 1.66;
    let d_g = d_c_cut.min(d_cap_top.min(d_cap_bot));
    let d_bar = sd_rrect(x, y, 15.84, 16.0, 2.59, 1.47, 0.88);
    let d_sq = sd_rrect(x, y, 22.38, 16.0, 2.0, 2.0, 0.94);
    if d_g <= 0.0 {
        col = mix3(
            [229.0, 213.0, 255.0],
            [159.0, 123.0, 242.0],
            (y - 8.5) / 15.0,
        );
    } else if d_bar <= 0.0 {
        col = mix3(
            [216.0, 193.0, 255.0],
            [168.0, 132.0, 245.0],
            (x - 13.2 + y - 14.5) / 8.0,
        );
    } else if d_sq <= 0.0 {
        col = mix3(
            [255.0, 213.0, 128.0],
            [245.0, 158.0, 11.0],
            (x - 20.4 + y - 14.0) / 8.0,
        );
    }
    Some(col.map(|v| v.round().clamp(0.0, 255.0) as u8))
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
