use std::path::{Path, PathBuf};

use laravel::prelude::*;

const WIDTH: usize = 800;
const HEIGHT: usize = 600;

#[derive(Clone, Copy)]
enum Scene {
    DiriyahPool,
    DiriyahMajlis,
    DiriyahEvening,
    AmmariyaPool,
    AmmariyaLounge,
    AmmariyaFirepit,
    ObhurPool,
    ObhurTerrace,
    ObhurSuite,
}

const SEED_ASSETS: [(&str, Scene); 9] = [
    ("diriyah-pool.png", Scene::DiriyahPool),
    ("diriyah-majlis.png", Scene::DiriyahMajlis),
    ("diriyah-evening.png", Scene::DiriyahEvening),
    ("ammariya-pool.png", Scene::AmmariyaPool),
    ("ammariya-lounge.png", Scene::AmmariyaLounge),
    ("ammariya-firepit.png", Scene::AmmariyaFirepit),
    ("obhur-pool.png", Scene::ObhurPool),
    ("obhur-terrace.png", Scene::ObhurTerrace),
    ("obhur-suite.png", Scene::ObhurSuite),
];

pub async fn ensure_seed_images() -> laravel::Result<()> {
    let seed_dir = seed_directory();
    tokio::fs::create_dir_all(&seed_dir)
        .await
        .context("failed to create seed images directory")?;

    for (filename, scene) in SEED_ASSETS {
        let path = seed_dir.join(filename);
        if is_non_empty_file(&path).await {
            continue;
        }

        let png_bytes = render_scene_png(scene);
        tokio::fs::write(&path, png_bytes)
            .await
            .with_context(|| format!("failed to write seed image {filename}"))?;
    }

    Ok(())
}

pub fn seed_directory() -> PathBuf {
    laravel::config().app.public_path("uploads/resorts/seed")
}

async fn is_non_empty_file(path: &Path) -> bool {
    match tokio::fs::metadata(path).await {
        Ok(meta) => meta.is_file() && meta.len() > 0,
        Err(_) => false,
    }
}

struct Canvas {
    pixels: Vec<u8>,
}

impl Canvas {
    fn new() -> Self {
        Self {
            pixels: vec![0; WIDTH * HEIGHT * 3],
        }
    }

    fn set(&mut self, x: usize, y: usize, rgb: [u8; 3]) {
        if x < WIDTH && y < HEIGHT {
            let idx = (y * WIDTH + x) * 3;
            self.pixels[idx] = rgb[0];
            self.pixels[idx + 1] = rgb[1];
            self.pixels[idx + 2] = rgb[2];
        }
    }

    fn get(&self, x: usize, y: usize) -> [u8; 3] {
        let idx = (y * WIDTH + x) * 3;
        [self.pixels[idx], self.pixels[idx + 1], self.pixels[idx + 2]]
    }

    fn blend(&mut self, x: usize, y: usize, rgb: [u8; 3], alpha: f32) {
        if x < WIDTH && y < HEIGHT {
            let bg = self.get(x, y);
            let a = alpha.clamp(0.0, 1.0);
            let inv = 1.0 - a;
            self.set(
                x,
                y,
                [
                    (bg[0] as f32 * inv + rgb[0] as f32 * a) as u8,
                    (bg[1] as f32 * inv + rgb[1] as f32 * a) as u8,
                    (bg[2] as f32 * inv + rgb[2] as f32 * a) as u8,
                ],
            );
        }
    }

    fn fill_v_gradient(&mut self, y0: usize, y1: usize, top: [u8; 3], bottom: [u8; 3]) {
        let span = (y1.saturating_sub(y0)).max(1) as f32;
        for y in y0..y1.min(HEIGHT) {
            let t = (y - y0) as f32 / span;
            let color = lerp_rgb(top, bottom, t);
            for x in 0..WIDTH {
                self.set(x, y, color);
            }
        }
    }

    fn fill_rect(&mut self, x0: usize, y0: usize, x1: usize, y1: usize, rgb: [u8; 3]) {
        for y in y0..y1.min(HEIGHT) {
            for x in x0..x1.min(WIDTH) {
                self.set(x, y, rgb);
            }
        }
    }

    fn fill_circle_glow(&mut self, cx: f32, cy: f32, radius: f32, rgb: [u8; 3], strength: f32) {
        let x0 = (cx - radius).max(0.0) as usize;
        let x1 = ((cx + radius).ceil() as usize).min(WIDTH);
        let y0 = (cy - radius).max(0.0) as usize;
        let y1 = ((cy + radius).ceil() as usize).min(HEIGHT);

        for y in y0..y1 {
            for x in x0..x1 {
                let dx = x as f32 - cx;
                let dy = y as f32 - cy;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist < radius {
                    let falloff = (1.0 - dist / radius).powf(2.0) * strength;
                    self.blend(x, y, rgb, falloff);
                }
            }
        }
    }

    fn draw_arch(&mut self, cx: usize, top_y: usize, bottom_y: usize, half_w: usize, rgb: [u8; 3]) {
        let arch_start_y = top_y + half_w;
        for y in top_y..bottom_y.min(HEIGHT) {
            for x in cx.saturating_sub(half_w)..=(cx + half_w).min(WIDTH - 1) {
                let dx = (x as isize - cx as isize).abs() as f32;
                let in_arch = if y < arch_start_y {
                    let dy = (arch_start_y - y) as f32;
                    dx * dx + dy * dy <= (half_w as f32) * (half_w as f32)
                } else {
                    true
                };
                if in_arch {
                    self.set(x, y, rgb);
                }
            }
        }
    }

    fn draw_palm(&mut self, base_x: f32, base_y: f32, height: f32, lean: f32, color: [u8; 3]) {
        let steps = height as usize;
        for i in 0..steps {
            let t = i as f32 / height;
            let px = base_x + lean * t * t;
            let py = base_y - i as f32;
            let thickness = (7.0 * (1.0 - t * 0.65)).max(2.0);
            for dx in -(thickness as isize)..=(thickness as isize) {
                let x = (px + dx as f32) as isize;
                let y = py as isize;
                if x >= 0 && y >= 0 {
                    self.set(x as usize, y as usize, color);
                }
            }
        }

        let top_x = base_x + lean;
        let top_y = base_y - height;
        let angles: [f32; 7] = [-2.5, -1.9, -1.2, -0.4, 0.3, 0.9, 1.5];
        for angle in angles {
            let frond_len = height * 0.42;
            for step in 0..frond_len as usize {
                let t = step as f32 / frond_len;
                let fx = top_x + angle.cos() * step as f32;
                let fy = top_y + angle.sin() * step as f32 + t * t * 24.0;
                let width = ((1.0 - t) * 7.0).max(1.0) as isize;
                for dy in -width..=width {
                    let x = fx as isize;
                    let y = fy as isize + dy;
                    if x >= 0 && y >= 0 {
                        self.set(x as usize, y as usize, color);
                    }
                }
            }
        }
    }

    fn draw_water(&mut self, y0: usize, y1: usize, top: [u8; 3], bottom: [u8; 3], shimmer: [u8; 3]) {
        self.fill_v_gradient(y0, y1, top, bottom);
        for y in y0..y1.min(HEIGHT) {
            let wave = ((y as f32 * 0.25).sin() * 0.5 + 0.5).powf(3.0);
            for x in (40..WIDTH - 40).step_by(2) {
                let ripple = ((x as f32 * 0.04 + y as f32 * 0.35).sin() * 0.5 + 0.5).powf(4.0);
                let alpha = wave * ripple * 0.32;
                if alpha > 0.03 {
                    self.blend(x, y, shimmer, alpha);
                    self.blend(x + 1, y, shimmer, alpha * 0.7);
                }
            }
        }
    }
}

fn lerp_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t) as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t) as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t) as u8,
    ]
}

fn render_scene_png(scene: Scene) -> Vec<u8> {
    let mut canvas = Canvas::new();

    match scene {
        Scene::DiriyahPool => {
            canvas.fill_v_gradient(0, 320, [29, 53, 87], [233, 168, 108]);
            canvas.fill_circle_glow(620.0, 180.0, 160.0, [253, 224, 71], 0.45);
            // Najdi adobe courtyard wall and arches
            canvas.fill_rect(0, 175, WIDTH, 330, [196, 152, 108]);
            canvas.fill_rect(0, 165, WIDTH, 178, [224, 186, 140]);
            for cx in [140, 310, 480, 650] {
                canvas.draw_arch(cx, 200, 330, 52, [45, 32, 24]);
                canvas.fill_circle_glow(cx as f32, 240.0, 48.0, [251, 191, 36], 0.45);
            }
            // Limestone courtyard & heated turquoise pool
            canvas.fill_rect(0, 330, WIDTH, HEIGHT, [238, 224, 200]);
            canvas.fill_rect(60, 365, WIDTH - 60, 565, [214, 195, 165]);
            canvas.draw_water(380, 550, [20, 184, 166], [6, 78, 59], [167, 243, 208]);
            canvas.draw_palm(75.0, 340.0, 210.0, -24.0, [15, 42, 30]);
            canvas.draw_palm(730.0, 345.0, 230.0, 22.0, [15, 42, 30]);
        }
        Scene::DiriyahMajlis => {
            // Royal Najdi Majlis interior
            canvas.fill_v_gradient(0, 430, [48, 36, 28], [186, 150, 112]);
            canvas.fill_rect(0, 430, WIDTH, HEIGHT, [120, 82, 52]);
            // Recessed gypsum arches
            for cx in [160, 400, 640] {
                canvas.draw_arch(cx, 95, 410, 85, [222, 198, 166]);
                canvas.draw_arch(cx, 125, 410, 65, [6, 78, 59]);
                canvas.fill_circle_glow(cx as f32, 175.0, 75.0, [252, 211, 77], 0.55);
            }
            // Najdi geometric triangle band
            for x in (0..WIDTH).step_by(40) {
                for dy in 0..24 {
                    let half = 20 - (dy * 20 / 24);
                    for dx in (20 - half)..=(20 + half) {
                        canvas.set(x + dx, 45 + dy, [180, 83, 9]);
                    }
                }
            }
            // Emerald & gold floor seating (majlis cushions)
            canvas.fill_rect(40, 395, WIDTH - 40, 470, [6, 78, 59]);
            canvas.fill_rect(40, 395, WIDTH - 40, 410, [217, 119, 6]);
            canvas.fill_rect(180, 485, WIDTH - 180, 560, [92, 56, 34]);
        }
        Scene::DiriyahEvening => {
            canvas.fill_v_gradient(0, 340, [15, 23, 42], [6, 78, 59]);
            // Subtle night stars
            for (sx, sy) in [(90, 55), (210, 80), (340, 42), (490, 75), (610, 48), (720, 90)] {
                canvas.fill_circle_glow(sx as f32, sy as f32, 4.0, [254, 243, 199], 0.9);
            }
            // Courtyard & glowing string lights
            canvas.fill_rect(0, 210, WIDTH, 350, [62, 48, 38]);
            for cx in [150, 400, 650] {
                canvas.draw_arch(cx, 230, 350, 55, [30, 22, 18]);
                canvas.fill_circle_glow(cx as f32, 275.0, 55.0, [245, 158, 11], 0.5);
            }
            for i in 0..9 {
                let lx = 60.0 + i as f32 * 85.0;
                let ly = 135.0 + ((i as f32 - 4.0).powi(2)) * 3.0;
                canvas.fill_circle_glow(lx, ly, 26.0, [253, 224, 71], 0.7);
            }
            canvas.fill_rect(0, 350, WIDTH, HEIGHT, [38, 36, 34]);
            canvas.draw_water(390, 560, [13, 148, 136], [17, 24, 39], [253, 224, 71]);
        }
        Scene::AmmariyaPool => {
            // Tuwaiq mountain ridge & stepped infinity pool
            canvas.fill_v_gradient(0, 300, [23, 37, 84], [245, 158, 11]);
            for x in 0..WIDTH {
                let ridge_y = 210 + ((x as f32 * 0.009).sin() * 35.0 + (x as f32 * 0.025).cos() * 18.0) as usize;
                for y in ridge_y..330 {
                    canvas.set(x, y, [87, 65, 52]);
                }
            }
            // Glass pavilion & stepped terrace
            canvas.fill_rect(440, 220, 740, 340, [30, 41, 59]);
            canvas.fill_rect(460, 235, 720, 330, [251, 191, 36]);
            canvas.fill_rect(0, 340, WIDTH, HEIGHT, [226, 214, 196]);
            canvas.draw_water(370, 540, [14, 165, 233], [6, 95, 70], [224, 242, 254]);
            canvas.draw_palm(95.0, 350.0, 200.0, -18.0, [20, 36, 28]);
        }
        Scene::AmmariyaLounge => {
            // Glass-walled air-conditioned lounge
            canvas.fill_v_gradient(0, 360, [17, 24, 39], [30, 58, 138]);
            canvas.fill_rect(60, 70, WIDTH - 60, 430, [41, 37, 36]);
            // Timber ceiling & warm glass panels
            canvas.fill_rect(80, 90, WIDTH - 80, 125, [120, 74, 42]);
            for px in [95, 275, 455, 635] {
                canvas.fill_v_gradient(125, 410, [251, 191, 36], [180, 83, 9]);
                canvas.fill_rect(px, 125, px + 145, 410, [245, 208, 148]);
                canvas.fill_circle_glow((px + 72) as f32, 210.0, 80.0, [254, 243, 199], 0.45);
            }
            // Sofa silhouettes inside glass lounge
            canvas.fill_rect(130, 330, 410, 395, [6, 78, 59]);
            canvas.fill_rect(470, 335, 680, 395, [51, 65, 85]);
            // Foreground pool deck reflection
            canvas.fill_rect(0, 430, WIDTH, HEIGHT, [203, 213, 225]);
            canvas.draw_water(455, 575, [15, 118, 110], [15, 23, 42], [253, 224, 71]);
        }
        Scene::AmmariyaFirepit => {
            // Sunken desert firepit at dusk
            canvas.fill_v_gradient(0, 310, [30, 27, 75], [154, 52, 18]);
            for (sx, sy) in [(120, 50), (260, 70), (430, 38), (590, 62), (700, 40)] {
                canvas.fill_circle_glow(sx as f32, sy as f32, 4.0, [254, 249, 195], 0.9);
            }
            canvas.fill_rect(0, 310, WIDTH, HEIGHT, [68, 54, 44]);
            // Circular stone seating bench
            canvas.fill_rect(120, 370, WIDTH - 120, 520, [168, 150, 130]);
            canvas.fill_rect(160, 390, WIDTH - 160, 490, [92, 74, 60]);
            // Warm glowing firepit center
            canvas.fill_circle_glow(400.0, 445.0, 180.0, [249, 115, 22], 0.55);
            canvas.fill_circle_glow(400.0, 435.0, 75.0, [253, 224, 71], 0.85);
            canvas.draw_palm(75.0, 330.0, 210.0, 18.0, [24, 20, 18]);
            canvas.draw_palm(725.0, 330.0, 210.0, -18.0, [24, 20, 18]);
        }
        Scene::ObhurPool => {
            // Red Sea coastal panoramic pool
            canvas.fill_v_gradient(0, 260, [14, 116, 144], [186, 230, 253]);
            canvas.fill_circle_glow(640.0, 110.0, 110.0, [254, 249, 195], 0.7);
            // Red Sea horizon
            canvas.draw_water(260, 335, [2, 132, 199], [3, 105, 161], [224, 242, 254]);
            // White limestone deck & infinity pool
            canvas.fill_rect(0, 335, WIDTH, HEIGHT, [248, 250, 252]);
            canvas.draw_water(365, 545, [45, 212, 191], [13, 148, 136], [240, 253, 250]);
            canvas.draw_palm(80.0, 345.0, 240.0, 26.0, [6, 78, 59]);
            canvas.draw_palm(710.0, 345.0, 220.0, -24.0, [6, 78, 59]);
        }
        Scene::ObhurTerrace => {
            // Upper coastal sunset terrace with pergola
            canvas.fill_v_gradient(0, 330, [88, 28, 135], [249, 115, 22]);
            canvas.fill_circle_glow(400.0, 250.0, 160.0, [253, 224, 71], 0.55);
            canvas.draw_water(300, 360, [124, 45, 18], [30, 41, 59], [253, 186, 116]);
            // Pergola roof & columns
            canvas.fill_rect(80, 80, WIDTH - 80, 115, [68, 44, 30]);
            canvas.fill_rect(95, 115, 120, 430, [92, 60, 42]);
            canvas.fill_rect(WIDTH - 120, 115, WIDTH - 95, 430, [92, 60, 42]);
            for lx in [190, 330, 470, 610] {
                canvas.fill_circle_glow(lx as f32, 130.0, 40.0, [254, 240, 138], 0.65);
            }
            // Terrace deck & lounge seating
            canvas.fill_rect(0, 420, WIDTH, HEIGHT, [226, 216, 200]);
            canvas.fill_rect(170, 365, 630, 430, [245, 245, 244]);
            canvas.fill_rect(190, 380, 610, 420, [180, 83, 9]);
        }
        Scene::ObhurSuite => {
            // Garden-view master suite patio
            canvas.fill_v_gradient(0, 320, [56, 189, 248], [224, 242, 254]);
            // Villa facade
            canvas.fill_rect(90, 110, WIDTH - 90, 400, [248, 245, 238]);
            canvas.fill_rect(90, 100, WIDTH - 90, 120, [180, 83, 9]);
            // Tall sunlit glass sliding doors
            for gx in [145, 325, 505] {
                canvas.fill_rect(gx, 155, gx + 145, 385, [251, 207, 136]);
                canvas.fill_circle_glow((gx + 72) as f32, 250.0, 75.0, [254, 249, 195], 0.45);
            }
            // Manicured green lawn & patio pool edge
            canvas.fill_rect(0, 400, WIDTH, 470, [22, 163, 74]);
            canvas.fill_rect(0, 445, WIDTH, HEIGHT, [241, 236, 224]);
            canvas.draw_water(470, 575, [45, 212, 191], [15, 118, 110], [236, 253, 245]);
        }
    }

    encode_png(&canvas.pixels)
}

fn encode_png(rgb: &[u8]) -> Vec<u8> {
    let row_bytes = 1 + WIDTH * 3;
    let mut raw = Vec::with_capacity(HEIGHT * row_bytes);
    for y in 0..HEIGHT {
        raw.push(0); // Filter type 0 (None)
        let start = y * WIDTH * 3;
        raw.extend_from_slice(&rgb[start..start + WIDTH * 3]);
    }

    let zlib = zlib_stored(&raw);

    let mut png = Vec::with_capacity(zlib.len() + 64);
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(WIDTH as u32).to_be_bytes());
    ihdr.extend_from_slice(&(HEIGHT as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8-bit RGB, no interlace
    write_png_chunk(&mut png, b"IHDR", &ihdr);
    write_png_chunk(&mut png, b"IDAT", &zlib);
    write_png_chunk(&mut png, b"IEND", &[]);

    png
}

fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    const MAX_BLOCK: usize = 65_535;
    let block_count = raw.len().div_ceil(MAX_BLOCK).max(1);
    let mut out = Vec::with_capacity(2 + raw.len() + block_count * 5 + 4);
    out.extend_from_slice(&[0x78, 0x01]);

    if raw.is_empty() {
        out.push(0x01);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(!0u16).to_le_bytes());
    } else {
        let mut offset = 0;
        while offset < raw.len() {
            let end = (offset + MAX_BLOCK).min(raw.len());
            let chunk = &raw[offset..end];
            let is_final = end == raw.len();
            let len = chunk.len() as u16;
            out.push(u8::from(is_final));
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&(!len).to_le_bytes());
            out.extend_from_slice(chunk);
            offset = end;
        }
    }

    out.extend_from_slice(&adler32(raw).to_be_bytes());
    out
}

fn write_png_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(tag);
    out.extend_from_slice(data);

    let mut crc = crc32_update(0xFFFF_FFFF, tag);
    crc = crc32_update(crc, data);
    out.extend_from_slice(&(!crc).to_be_bytes());
}

fn crc32_update(mut crc: u32, bytes: &[u8]) -> u32 {
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    crc
}

fn adler32(bytes: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65521;
    let mut s1: u32 = 1;
    let mut s2: u32 = 0;
    for &byte in bytes {
        s1 = (s1 + u32::from(byte)) % MOD_ADLER;
        s2 = (s2 + s1) % MOD_ADLER;
    }
    (s2 << 16) | s1
}
