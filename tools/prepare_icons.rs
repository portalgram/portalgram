use image::{ImageFormat, imageops::FilterType};
use std::io::Cursor;
use std::path::Path;

fn main() {
    let source = std::env::args_os()
        .nth(1)
        .expect("Pass the artwork directory");
    for name in [
        "iconmain",
        "1",
        "2",
        "3",
        "4",
        "5",
        "pg_tray",
        "pg_tray_notify",
    ] {
        let input = Path::new(&source).join(format!("{name}.png"));
        let original = image::open(input).unwrap().to_rgba8();
        let mut entries = Vec::new();
        for edge in [16u32, 20, 24, 32, 40, 48, 64, 96, 128, 256] {
            let mut scaled = image::imageops::resize(&original, edge, edge, FilterType::Lanczos3);
            if !name.starts_with("pg_tray") {
                let radius = edge as f32 * 0.175;
                let half = edge as f32 / 2.;
                for (x, y, pixel) in scaled.enumerate_pixels_mut() {
                    let delta = |v: u32| ((v as f32 + 0.5 - half).abs() - half + radius).max(0.);
                    let coverage = (radius + 0.5 - delta(x).hypot(delta(y))).clamp(0., 1.);
                    pixel[3] = (f32::from(pixel[3]) * coverage).round() as u8;
                }
            }
            let mut png = Cursor::new(Vec::new());
            scaled.write_to(&mut png, ImageFormat::Png).unwrap();
            entries.push((edge, png.into_inner()));
        }
        let mut data = vec![0, 0, 1, 0, entries.len() as u8, 0];
        let mut offset = 6 + 16 * entries.len() as u32;
        for (edge, png) in &entries {
            data.extend([*edge as u8, *edge as u8, 0, 0, 1, 0, 32, 0]);
            data.extend((png.len() as u32).to_le_bytes());
            data.extend(offset.to_le_bytes());
            offset += png.len() as u32;
        }
        for (_, png) in entries {
            data.extend(png);
        }
        std::fs::write(format!("assets/icons/{name}.ico"), data).unwrap();
    }
}
