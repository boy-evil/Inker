use super::{
    Result,
    background::{BackgroundSource, Gradient, GradientColors},
    corner::add_corners,
};
use image::{DynamicImage, RgbaImage, imageops::FilterType};
use resvg::tiny_skia::{FilterQuality, IntSize, Pixmap, PixmapPaint, Transform};

#[derive(Clone, PartialEq, Debug)]
pub struct Design {
    pub scale: i32,
    pub radius: i32,
    pub angle: i32,
    pub x: i32,
    pub y: i32,
    pub fill: i32,
    pub solid: String,
    pub start: String,
    pub end: String,
    pub direction: i32,
    pub opacity: i32,
    pub background_size: i32,
    pub background_radius: i32,
}
impl Default for Design {
    fn default() -> Self {
        Self {
            scale: 100,
            radius: 0,
            angle: 0,
            x: 0,
            y: 0,
            fill: 0,
            solid: "#FFFFFF".into(),
            start: "#4578F2".into(),
            end: "#8B5CF6".into(),
            direction: 45,
            opacity: 100,
            background_size: 100,
            background_radius: 56,
        }
    }
}

fn color(hex: &str) -> Result<(u8, u8, u8, u8)> {
    let s = hex.trim().trim_start_matches('#');
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(rust_i18n::t!("INVALID_COLOR").to_string().into());
    }
    let v = u32::from_str_radix(s, 16)?;
    Ok(((v >> 16) as u8, (v >> 8) as u8, v as u8, 255))
}

fn layer(mut pixels: Vec<u8>, w: u32, h: u32, radius: i32) -> Result<Pixmap> {
    if radius > 0 {
        pixels = add_corners(w, h, &pixels, radius as f64 * w.min(h) as f64 / 256., 0.6)
            .ok_or("corner mask")?;
    }
    Pixmap::from_vec(pixels, IntSize::from_wh(w, h).ok_or("size")?).ok_or("layer".into())
}

impl Design {
    pub fn render(&self, image: &DynamicImage) -> Result<DynamicImage> {
        let mut canvas = Pixmap::new(256, 256).ok_or("canvas")?;
        if self.fill != 0 && self.opacity > 0 && self.background_size > 0 {
            let size = (self.background_size.clamp(1, 100) * 256 / 100) as u32;
            let gradient = if self.fill == 1 {
                Gradient::None(color(&self.solid)?)
            } else {
                let start = color(&self.start)?;
                let end = color(&self.end)?;
                let colors = if self.fill == 2 {
                    GradientColors::Auto(vec![start, end])
                } else {
                    GradientColors::Positioned(vec![(0., start), (1., end)])
                };
                if self.fill == 2 {
                    Gradient::Linear(Some(self.direction as f32), colors)
                } else {
                    Gradient::Radial(true, colors)
                }
            };
            let pixels = BackgroundSource::new(size, size, gradient)?
                .buffer
                .ok_or("background")?;
            let bg = layer(pixels, size, size, self.background_radius)?;
            let d = (256 - size as i32) / 2;
            let paint = PixmapPaint {
                opacity: self.opacity as f32 / 100.,
                ..Default::default()
            };
            canvas.draw_pixmap(d, d, bg.as_ref(), &paint, Transform::identity(), None);
        }
        if self.scale > 0 {
            let size = (self.scale.clamp(1, 100) * 256 / 100) as u32;
            let mut pixels = image
                .resize(size, size, FilterType::CatmullRom)
                .into_rgba8();
            for p in pixels.pixels_mut() {
                let a = p[3] as u16;
                for c in &mut p.0[..3] {
                    *c = ((*c as u16 * a + 127) / 255) as u8
                }
            }
            let (w, h) = pixels.dimensions();
            let fg = layer(pixels.into_raw(), w, h, self.radius)?;
            let paint = PixmapPaint {
                quality: FilterQuality::Bilinear,
                ..Default::default()
            };
            let transform = Transform::from_rotate_at(self.angle as f32, 128., 128.)
                .post_translate(self.x as f32, self.y as f32);
            canvas.draw_pixmap(
                (256 - w as i32) / 2,
                (256 - h as i32) / 2,
                fg.as_ref(),
                &paint,
                transform,
                None,
            );
        }
        let mut out = RgbaImage::new(256, 256);
        for (pixel, src) in out.pixels_mut().zip(canvas.pixels()) {
            let c = src.demultiply();
            pixel.0 = [c.red(), c.green(), c.blue(), c.alpha()];
        }
        Ok(out.into())
    }
}

#[test]
fn solid_background_defaults_to_white() {
    let design = Design {
        fill: 1,
        ..Default::default()
    };
    let output = design
        .render(&DynamicImage::new_rgba8(1, 1))
        .unwrap()
        .into_rgba8();
    assert_eq!(output.get_pixel(128, 128).0, [255; 4]);
}

#[test]
fn rotation_position_and_transparency() {
    let input =
        DynamicImage::ImageRgba8(RgbaImage::from_pixel(40, 20, image::Rgba([255, 0, 0, 255])));
    let style = Design {
        scale: 25,
        angle: 90,
        x: 48,
        fill: 1,
        opacity: 50,
        solid: "#00ff00".into(),
        ..Default::default()
    };
    let output = style.render(&input).unwrap().into_rgba8();
    assert_eq!(output.get_pixel(176, 150).0, [255, 0, 0, 255]);
    assert_eq!(output.get_pixel(128, 128)[1], 255);
    assert!((127..=128).contains(&output.get_pixel(128, 128)[3]));
    assert_eq!(output.get_pixel(0, 0)[3], 0);
    assert!(color("oops").is_err());
}
