//! Real 2D graphics for Cortex.
//!
//! A tiny-skia surface for anti-aliased paths and shapes, cosmic-text for
//! shaped text (Arabic and bidirectional text included) and the `image` crate
//! for decoding, editing and saving pictures. The same code runs natively and
//! in the browser, so output is identical everywhere.

use std::path::Path;

use cosmic_text::{
    Attrs, Buffer, Color as TextColor, Family, FontSystem, Metrics, Shaping, SwashCache,
};
use image::{Rgba, RgbaImage, imageops};
use tiny_skia::{
    FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PremultipliedColorU8, Rect, Stroke,
    Transform,
};

pub type Rgba8 = [u8; 4];

static FONT_DATA: &[u8] = include_bytes!("../assets/DejaVuSans.ttf");
const MAX_IMAGE_SIDE: u32 = 4096;
const MAX_BLUR_SIGMA: f32 = 100.0;

fn skia_color(c: Rgba8) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba8(c[0], c[1], c[2], c[3])
}

pub struct Graphics {
    pixmap: Pixmap,
    font_system: FontSystem,
    swash_cache: SwashCache,
    images: Vec<RgbaImage>,
    path: Option<PathBuilder>,
    transform: Transform,
    stack: Vec<Transform>,
}

impl Graphics {
    pub fn new(width: u32, height: u32) -> Option<Self> {
        let mut pixmap = Pixmap::new(width, height)?;
        pixmap.fill(tiny_skia::Color::TRANSPARENT);
        let mut font_system = FontSystem::new();
        font_system.db_mut().load_font_data(FONT_DATA.to_vec());
        Some(Self {
            pixmap,
            font_system,
            swash_cache: SwashCache::new(),
            images: Vec::new(),
            path: None,
            transform: Transform::identity(),
            stack: Vec::new(),
        })
    }

    pub fn width(&self) -> u32 {
        self.pixmap.width()
    }

    pub fn height(&self) -> u32 {
        self.pixmap.height()
    }

    /// Straight (non-premultiplied) RGBA bytes for hosts.
    pub fn pixels(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.pixmap.data().len());
        for pixel in self.pixmap.pixels() {
            let color = pixel.demultiply();
            out.extend_from_slice(&[color.red(), color.green(), color.blue(), color.alpha()]);
        }
        out
    }

    pub fn clear(&mut self, color: Rgba8) {
        self.pixmap.fill(skia_color(color));
    }

    pub fn pixel(&mut self, x: i32, y: i32, color: Rgba8) {
        let width = self.pixmap.width() as i32;
        let height = self.pixmap.height() as i32;
        if x < 0 || y < 0 || x >= width || y >= height {
            return;
        }
        let alpha = color[3] as u32;
        let r = (color[0] as u32 * alpha / 255) as u8;
        let g = (color[1] as u32 * alpha / 255) as u8;
        let b = (color[2] as u32 * alpha / 255) as u8;
        if let Some(pixel) = PremultipliedColorU8::from_rgba(r, g, b, color[3]) {
            self.pixmap.pixels_mut()[(y * width + x) as usize] = pixel;
        }
    }

    pub fn get(&self, x: i32, y: i32) -> Option<Rgba8> {
        if x < 0 || y < 0 || x >= self.pixmap.width() as i32 || y >= self.pixmap.height() as i32 {
            return None;
        }
        self.pixmap.pixel(x as u32, y as u32).map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
    }

    // ---- paths -----------------------------------------------------------

    pub fn path_begin(&mut self) {
        self.path = Some(PathBuilder::new());
    }

    fn builder(&mut self) -> &mut PathBuilder {
        if self.path.is_none() {
            self.path = Some(PathBuilder::new());
        }
        self.path.as_mut().unwrap()
    }

    pub fn move_to(&mut self, x: f32, y: f32) {
        self.builder().move_to(x, y);
    }

    pub fn line_to(&mut self, x: f32, y: f32) {
        self.builder().line_to(x, y);
    }

    pub fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.builder().quad_to(cx, cy, x, y);
    }

    pub fn cubic_to(&mut self, c1x: f32, c1y: f32, c2x: f32, c2y: f32, x: f32, y: f32) {
        self.builder().cubic_to(c1x, c1y, c2x, c2y, x, y);
    }

    pub fn close(&mut self) {
        self.builder().close();
    }

    fn take_path(&mut self) -> Option<tiny_skia::Path> {
        self.path.take().and_then(|builder| builder.finish())
    }

    fn paint(color: Rgba8) -> Paint<'static> {
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color_rgba8(color[0], color[1], color[2], color[3]);
        paint
    }

    fn stroke_style(width: f32) -> Stroke {
        Stroke {
            width: width.max(0.0),
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        }
    }

    pub fn fill(&mut self, color: Rgba8) {
        if let Some(path) = self.take_path() {
            let paint = Self::paint(color);
            self.pixmap
                .fill_path(&path, &paint, FillRule::Winding, self.transform, None);
        }
    }

    pub fn stroke(&mut self, width: f32, color: Rgba8) {
        if let Some(path) = self.take_path() {
            let paint = Self::paint(color);
            self.pixmap.stroke_path(
                &path,
                &paint,
                &Self::stroke_style(width),
                self.transform,
                None,
            );
        }
    }

    fn fill_shape(&mut self, path: tiny_skia::Path, color: Rgba8) {
        let paint = Self::paint(color);
        self.pixmap
            .fill_path(&path, &paint, FillRule::Winding, self.transform, None);
    }

    fn stroke_shape(&mut self, path: tiny_skia::Path, width: f32, color: Rgba8) {
        let paint = Self::paint(color);
        self.pixmap.stroke_path(
            &path,
            &paint,
            &Self::stroke_style(width),
            self.transform,
            None,
        );
    }

    pub fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, color: Rgba8) {
        let mut builder = PathBuilder::new();
        builder.move_to(x1, y1);
        builder.line_to(x2, y2);
        if let Some(path) = builder.finish() {
            self.stroke_shape(path, 1.0, color);
        }
    }

    pub fn line_width(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, color: Rgba8) {
        let mut builder = PathBuilder::new();
        builder.move_to(x1, y1);
        builder.line_to(x2, y2);
        if let Some(path) = builder.finish() {
            self.stroke_shape(path, width, color);
        }
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Rgba8) {
        if let Some(rect) = Rect::from_xywh(x, y, w, h) {
            let mut builder = PathBuilder::new();
            builder.push_rect(rect);
            if let Some(path) = builder.finish() {
                self.stroke_shape(path, 1.0, color);
            }
        }
    }

    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Rgba8) {
        if let Some(rect) = Rect::from_xywh(x, y, w, h) {
            let mut builder = PathBuilder::new();
            builder.push_rect(rect);
            if let Some(path) = builder.finish() {
                self.fill_shape(path, color);
            }
        }
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, color: Rgba8) {
        let mut builder = PathBuilder::new();
        builder.push_circle(cx, cy, r.max(0.0));
        if let Some(path) = builder.finish() {
            self.stroke_shape(path, 1.0, color);
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, color: Rgba8) {
        let mut builder = PathBuilder::new();
        builder.push_circle(cx, cy, r.max(0.0));
        if let Some(path) = builder.finish() {
            self.fill_shape(path, color);
        }
    }

    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, color: Rgba8) {
        if let Some(rect) = Rect::from_ltrb(cx - rx, cy - ry, cx + rx, cy + ry) {
            let mut builder = PathBuilder::new();
            builder.push_oval(rect);
            if let Some(path) = builder.finish() {
                self.stroke_shape(path, 1.0, color);
            }
        }
    }

    pub fn round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, color: Rgba8) {
        if let Some(path) = round_rect_path(x, y, w, h, r) {
            self.fill_shape(path, color);
        }
    }

    pub fn polygon(&mut self, points: &[(f32, f32)], color: Rgba8) {
        if points.len() < 2 {
            return;
        }
        let mut builder = PathBuilder::new();
        builder.move_to(points[0].0, points[0].1);
        for point in &points[1..] {
            builder.line_to(point.0, point.1);
        }
        builder.close();
        if let Some(path) = builder.finish() {
            self.fill_shape(path, color);
        }
    }

    // ---- transforms ------------------------------------------------------

    pub fn push(&mut self) {
        self.stack.push(self.transform);
    }

    pub fn pop(&mut self) {
        if let Some(transform) = self.stack.pop() {
            self.transform = transform;
        }
    }

    pub fn translate(&mut self, dx: f32, dy: f32) {
        self.transform = Transform::from_translate(dx, dy).pre_concat(self.transform);
    }

    pub fn scale(&mut self, sx: f32, sy: f32) {
        self.transform = Transform::from_scale(sx, sy).pre_concat(self.transform);
    }

    pub fn rotate(&mut self, degrees: f32) {
        self.transform = Transform::from_rotate(degrees).pre_concat(self.transform);
    }

    // ---- text ------------------------------------------------------------

    pub fn text(&mut self, text: &str, x: f32, y: f32, size: f32, color: Rgba8) -> f32 {
        let metrics = Metrics::new(size.max(1.0), size.max(1.0) * 1.3);
        let mut buffer = Buffer::new(&mut self.font_system, metrics);
        buffer.set_size(&mut self.font_system, None, None);
        buffer.set_text(
            &mut self.font_system,
            text,
            Attrs::new().family(Family::Name("DejaVu Sans")),
            Shaping::Advanced,
        );
        let width = buffer
            .layout_runs()
            .map(|run| run.line_w)
            .fold(0.0f32, f32::max);
        let tx = self.transform.tx;
        let ty = self.transform.ty;
        let base = TextColor::rgba(color[0], color[1], color[2], color[3]);
        let mut pixels: Vec<(i32, i32, u8, u8, u8, u8)> = Vec::new();
        for run in buffer.layout_runs() {
            for glyph in run.glyphs.iter() {
                let physical = glyph.physical((x + tx, y + ty), 1.0);
                let glyph_color = glyph.color_opt.unwrap_or(base);
                if let Some(image) = self
                    .swash_cache
                    .get_image(&mut self.font_system, physical.cache_key)
                {
                    let gx = physical.x + image.placement.left;
                    let gy = physical.y - image.placement.top;
                    let gw = image.placement.width as i32;
                    let gh = image.placement.height as i32;
                    for row in 0..gh {
                        for col in 0..gw {
                            let coverage = image.data[(row * gw + col) as usize];
                            if coverage == 0 {
                                continue;
                            }
                            let alpha = (glyph_color.a() as u32 * coverage as u32 / 255) as u8;
                            pixels.push((
                                gx + col,
                                gy + row,
                                glyph_color.r(),
                                glyph_color.g(),
                                glyph_color.b(),
                                alpha,
                            ));
                        }
                    }
                }
            }
        }
        for (gx, gy, r, g, b, a) in pixels {
            self.blend(gx, gy, r, g, b, a);
        }
        width
    }

    pub fn text_width(&mut self, text: &str, size: f32) -> f32 {
        let metrics = Metrics::new(size.max(1.0), size.max(1.0) * 1.3);
        let mut buffer = Buffer::new(&mut self.font_system, metrics);
        buffer.set_size(&mut self.font_system, None, None);
        buffer.set_text(
            &mut self.font_system,
            text,
            Attrs::new().family(Family::Name("DejaVu Sans")),
            Shaping::Advanced,
        );
        buffer
            .layout_runs()
            .map(|run| run.line_w)
            .fold(0.0f32, f32::max)
    }

    pub fn text_height(&mut self, text: &str, size: f32) -> f32 {
        let metrics = Metrics::new(size.max(1.0), size.max(1.0) * 1.3);
        let mut buffer = Buffer::new(&mut self.font_system, metrics);
        buffer.set_size(&mut self.font_system, None, None);
        buffer.set_text(
            &mut self.font_system,
            text,
            Attrs::new().family(Family::Name("DejaVu Sans")),
            Shaping::Advanced,
        );
        buffer.layout_runs().count() as f32 * metrics.line_height
    }

    fn blend(&mut self, x: i32, y: i32, r: u8, g: u8, b: u8, a: u8) {
        let width = self.pixmap.width() as i32;
        let height = self.pixmap.height() as i32;
        if x < 0 || y < 0 || x >= width || y >= height || a == 0 {
            return;
        }
        let index = ((y * width + x) * 4) as usize;
        let data = self.pixmap.data_mut();
        let sa = a as u32;
        let inv = 255 - sa;
        let sr = r as u32 * sa / 255;
        let sg = g as u32 * sa / 255;
        let sb = b as u32 * sa / 255;
        data[index] = (sr + data[index] as u32 * inv / 255) as u8;
        data[index + 1] = (sg + data[index + 1] as u32 * inv / 255) as u8;
        data[index + 2] = (sb + data[index + 2] as u32 * inv / 255) as u8;
        data[index + 3] = (sa + data[index + 3] as u32 * inv / 255) as u8;
    }

    // ---- images ----------------------------------------------------------

    pub fn image_load(&mut self, path: &str) -> Result<usize, String> {
        let img = image::open(Path::new(path))
            .map_err(|error| error.to_string())?
            .to_rgba8();
        self.images.push(img);
        Ok(self.images.len() - 1)
    }

    pub fn image_from_bytes(&mut self, bytes: &[u8]) -> Result<usize, String> {
        let img = image::load_from_memory(bytes)
            .map_err(|error| error.to_string())?
            .to_rgba8();
        self.images.push(img);
        Ok(self.images.len() - 1)
    }

    pub fn image_size(&self, id: usize) -> Option<(u32, u32)> {
        self.images.get(id).map(|img| img.dimensions())
    }

    pub fn image_draw(&mut self, id: usize, x: f32, y: f32) -> bool {
        let Some(img) = self.images.get(id).cloned() else {
            return false;
        };
        let Some(pixmap) = rgba_to_pixmap(&img) else {
            return false;
        };
        let transform = Transform::from_translate(x, y).pre_concat(self.transform);
        self.pixmap.draw_pixmap(
            0,
            0,
            pixmap.as_ref(),
            &tiny_skia::PixmapPaint::default(),
            transform,
            None,
        );
        true
    }

    pub fn image_draw_scaled(&mut self, id: usize, x: f32, y: f32, w: f32, h: f32) -> bool {
        let Some(img) = self.images.get(id).cloned() else {
            return false;
        };
        if w <= 0.0 || h <= 0.0 {
            return false;
        }
        let resized = imageops::resize(&img, w as u32, h as u32, imageops::FilterType::Lanczos3);
        let Some(pixmap) = rgba_to_pixmap(&resized) else {
            return false;
        };
        let transform = Transform::from_translate(x, y).pre_concat(self.transform);
        self.pixmap.draw_pixmap(
            0,
            0,
            pixmap.as_ref(),
            &tiny_skia::PixmapPaint::default(),
            transform,
            None,
        );
        true
    }

    pub fn image_save(&self, id: usize, path: &str) -> Result<(), String> {
        let img = self.images.get(id).ok_or("unknown image")?;
        image::DynamicImage::ImageRgba8(img.clone())
            .save(path)
            .map_err(|error| error.to_string())
    }

    /// Writes the current surface to `path` as an image.
    pub fn save(&self, path: &str) -> Result<(), String> {
        let img = image::RgbaImage::from_raw(self.width(), self.height(), self.pixels())
            .ok_or("canvas surface is invalid")?;
        image::DynamicImage::ImageRgba8(img)
            .save(path)
            .map_err(|error| error.to_string())
    }

    pub fn image_get(&self, id: usize, x: u32, y: u32) -> Option<Rgba8> {
        let img = self.images.get(id)?;
        if x >= img.width() || y >= img.height() {
            return None;
        }
        let pixel = img.get_pixel(x, y);
        Some([pixel[0], pixel[1], pixel[2], pixel[3]])
    }

    pub fn image_set(&mut self, id: usize, x: u32, y: u32, color: Rgba8) -> bool {
        let Some(img) = self.images.get_mut(id) else {
            return false;
        };
        if x >= img.width() || y >= img.height() {
            return false;
        }
        img.put_pixel(x, y, Rgba(color));
        true
    }

    pub fn image_resize(&mut self, id: usize, w: u32, h: u32) -> Option<usize> {
        let img = self.images.get(id)?;
        if w == 0 || h == 0 || w > MAX_IMAGE_SIDE || h > MAX_IMAGE_SIDE {
            return None;
        }
        let resized = imageops::resize(img, w, h, imageops::FilterType::Lanczos3);
        self.images.push(resized);
        Some(self.images.len() - 1)
    }

    pub fn image_grayscale(&mut self, id: usize) -> Option<usize> {
        let img = self.images.get(id)?;
        let gray = imageops::grayscale(img);
        let mut out = RgbaImage::new(gray.width(), gray.height());
        for (x, y, pixel) in gray.enumerate_pixels() {
            let value = pixel[0];
            out.put_pixel(x, y, Rgba([value, value, value, 255]));
        }
        self.images.push(out);
        Some(self.images.len() - 1)
    }

    pub fn image_blur(&mut self, id: usize, sigma: f32) -> Option<usize> {
        let img = self.images.get(id)?;
        let sigma = sigma.max(0.0);
        if !sigma.is_finite() || sigma > MAX_BLUR_SIGMA {
            return None;
        }
        let blurred = imageops::blur(img, sigma);
        self.images.push(blurred);
        Some(self.images.len() - 1)
    }

    pub fn image_crop(&mut self, id: usize, x: u32, y: u32, w: u32, h: u32) -> Option<usize> {
        let img = self.images.get(id)?;
        if w == 0 || h == 0 || x >= img.width() || y >= img.height() {
            return None;
        }
        let cw = w.min(img.width() - x);
        let ch = h.min(img.height() - y);
        let cropped = imageops::crop_imm(img, x, y, cw, ch).to_image();
        self.images.push(cropped);
        Some(self.images.len() - 1)
    }
}

fn round_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.max(0.0).min(w / 2.0).min(h / 2.0);
    let mut builder = PathBuilder::new();
    builder.move_to(x + r, y);
    builder.line_to(x + w - r, y);
    builder.quad_to(x + w, y, x + w, y + r);
    builder.line_to(x + w, y + h - r);
    builder.quad_to(x + w, y + h, x + w - r, y + h);
    builder.line_to(x + r, y + h);
    builder.quad_to(x, y + h, x, y + h - r);
    builder.line_to(x, y + r);
    builder.quad_to(x, y, x + r, y);
    builder.close();
    builder.finish()
}

fn rgba_to_pixmap(img: &RgbaImage) -> Option<Pixmap> {
    let (w, h) = img.dimensions();
    let mut pixmap = Pixmap::new(w, h)?;
    for (dst, src) in pixmap.pixels_mut().iter_mut().zip(img.pixels()) {
        let alpha = src[3] as u32;
        let r = (src[0] as u32 * alpha / 255) as u8;
        let g = (src[1] as u32 * alpha / 255) as u8;
        let b = (src[2] as u32 * alpha / 255) as u8;
        *dst = PremultipliedColorU8::from_rgba(r, g, b, src[3])?;
    }
    Some(pixmap)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clears_and_reads_pixels() {
        let mut g = Graphics::new(4, 3).unwrap();
        g.clear([255, 0, 0, 255]);
        assert_eq!(g.get(0, 0), Some([255, 0, 0, 255]));
        assert_eq!(g.get(3, 2), Some([255, 0, 0, 255]));
        assert_eq!(g.get(4, 0), None);
        assert_eq!(g.width(), 4);
        assert_eq!(g.height(), 3);
    }

    #[test]
    fn fills_rect_and_reports_pixels() {
        let mut g = Graphics::new(8, 8).unwrap();
        g.clear([0, 0, 0, 255]);
        g.fill_rect(2.0, 2.0, 4.0, 4.0, [0, 255, 0, 255]);
        let center = g.get(4, 4).unwrap();
        assert!(center[1] > 200, "center should be green: {center:?}");
        let outside = g.get(0, 0).unwrap();
        assert!(outside[1] < 20, "outside should be black: {outside:?}");
    }

    #[test]
    fn draws_paths_and_polygons() {
        let mut g = Graphics::new(16, 16).unwrap();
        g.clear([0, 0, 0, 255]);
        g.path_begin();
        g.move_to(2.0, 2.0);
        g.line_to(14.0, 2.0);
        g.line_to(8.0, 14.0);
        g.close();
        g.fill([0, 0, 255, 255]);
        let inside = g.get(8, 5).unwrap();
        assert!(
            inside[2] > 200,
            "triangle interior should be blue: {inside:?}"
        );
    }

    #[test]
    fn renders_text_and_arabic() {
        let mut g = Graphics::new(200, 60).unwrap();
        g.clear([255, 255, 255, 255]);
        let width = g.text("Hello", 4.0, 24.0, 20.0, [0, 0, 0, 255]);
        assert!(width > 10.0, "latin text width {width}");
        let arabic = g.text("مرحبا", 4.0, 52.0, 20.0, [0, 0, 0, 255]);
        assert!(arabic > 10.0, "arabic text width {arabic}");
        let dark = g.pixels().chunks(4).filter(|p| p[0] < 128).count();
        assert!(dark > 20, "expected dark glyph pixels, got {dark}");
    }

    #[test]
    fn images_roundtrip_and_edit() {
        let dir = std::env::temp_dir().join(format!("cortex-gfx-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("img.png");
        let mut g = Graphics::new(4, 4).unwrap();
        let img = RgbaImage::from_pixel(4, 4, Rgba([10, 20, 30, 255]));
        image::DynamicImage::ImageRgba8(img).save(&path).unwrap();
        let id = g.image_load(path.to_str().unwrap()).unwrap();
        assert_eq!(g.image_size(id), Some((4, 4)));
        assert_eq!(g.image_get(id, 0, 0), Some([10, 20, 30, 255]));
        assert!(g.image_set(id, 1, 1, [1, 2, 3, 255]));
        assert_eq!(g.image_get(id, 1, 1), Some([1, 2, 3, 255]));
        let resized = g.image_resize(id, 8, 8).unwrap();
        assert_eq!(g.image_size(resized), Some((8, 8)));
        let cropped = g.image_crop(id, 0, 0, 2, 2).unwrap();
        assert_eq!(g.image_size(cropped), Some((2, 2)));
        let gray = g.image_grayscale(id).unwrap();
        let gpx = g.image_get(gray, 0, 0).unwrap();
        assert_eq!(gpx[0], gpx[1]);
        assert_eq!(gpx[1], gpx[2]);
        let blurred = g.image_blur(id, 1.0).unwrap();
        assert_eq!(g.image_size(blurred), Some((4, 4)));
        assert!(g.image_draw(id, 0.0, 0.0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn transforms_translate_shapes() {
        let mut g = Graphics::new(16, 16).unwrap();
        g.clear([0, 0, 0, 255]);
        g.push();
        g.translate(8.0, 0.0);
        g.fill_rect(0.0, 0.0, 4.0, 4.0, [255, 0, 0, 255]);
        g.pop();
        assert!(g.get(10, 2).unwrap()[0] > 200, "translated rect");
        assert!(g.get(2, 2).unwrap()[0] < 20, "original spot empty");
    }
}
