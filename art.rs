use std::{fs, path::PathBuf};

pub fn generate() -> PathBuf {
    let dir = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 128, 256];
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut data = Vec::new();
    for n in sizes {
        let image = mark(n);
        if n == 128 {
            fs::write(dir.join("mark.png"), &image).unwrap();
        }
        ico.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((image.len() as u32).to_le_bytes());
        ico.extend(((6 + sizes.len() * 16 + data.len()) as u32).to_le_bytes());
        data.extend(image);
    }
    ico.extend(data);
    let path = dir.join("saber.ico");
    fs::write(&path, ico).unwrap();
    #[cfg(not(feature = "portable"))]
    {
        for scale in [100, 125, 150, 200, 400] {
            for (name, size) in [
                ("Square44x44Logo", 44),
                ("Square150x150Logo", 150),
                ("StoreLogo", 50),
            ] {
                fs::write(
                    dir.join(format!("{name}.scale-{scale}.png")),
                    mark((size * scale + 50) / 100),
                )
                .unwrap();
            }
        }
        for n in [16, 20, 24, 32, 40, 48, 64, 96, 256] {
            fs::write(
                dir.join(format!(
                    "Square44x44Logo.targetsize-{n}_altform-unplated.png"
                )),
                mark(n),
            )
            .unwrap();
        }
    }
    path
}

fn mark(n: u32) -> Vec<u8> {
    let mut pixels = vec![];
    for y in 0..n {
        for x in 0..n {
            let mut rgba = [0u32; 4];
            for j in 0..4 {
                for i in 0..4 {
                    let x = (x as f32 + (i as f32 + 0.5) / 4.) * 36. / n as f32;
                    let y = (y as f32 + (j as f32 + 0.5) / 4.) * 36. / n as f32;
                    let d = ((x - 18.).abs() - 9.)
                        .max(0.)
                        .hypot(((y - 18.).abs() - 9.).max(0.));
                    if d > 8.7 {
                        continue;
                    }
                    let v = (39. + (36. - y) * 0.9 + if d > 7.5 { 90. } else { 0. }) as u32;
                    let play = x > 11.
                        && (y - 18.).abs() < (29. - x) * 0.61
                        && (x + 0.39 * (y - 18.) - 18.).abs() > 1.05;
                    let color = if play {
                        [248, 251, 255]
                    } else {
                        [v, v + 3, v + 10]
                    };
                    for k in 0..3 {
                        rgba[k] += color[k]
                    }
                    rgba[3] += 1;
                }
            }
            let a = rgba[3];
            pixels.extend(rgba[..3].iter().map(|c| (c / a.max(1)) as u8));
            pixels.push((a * 255 / 16) as u8);
        }
    }
    let mut image = Vec::new();
    let mut encoder = png::Encoder::new(&mut image, n, n);
    encoder.set_color(png::ColorType::Rgba);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&pixels)
        .unwrap();
    image
}
