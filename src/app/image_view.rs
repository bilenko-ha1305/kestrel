//! Image previews in the diff panel: before / after instead of "Binary files differ".

use super::*;

/// Textures larger than this are scaled down (GPU texture limits, memory).
const MAX_SIDE: u32 = 4096;
const MAX_BYTES: usize = 64 * 1024 * 1024;
/// Shown at most this tall (less if the panel is shorter); small images are enlarged to at
/// least MIN_SIDE, pixel-sharp.
const MAX_H: f32 = 520.0;
const MIN_SIDE: f32 = 128.0;

pub(super) fn is_image(path: &str) -> bool {
    let ext = path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "tif" | "tiff")
}

pub(super) struct Picture {
    tex: egui::TextureHandle,
    /// Original size in pixels (the texture may be scaled down).
    size: [u32; 2],
    bytes: usize,
}

/// `None`: the file doesn't exist on that side. `Err`: it can't be decoded.
pub(super) type Side = Option<Result<Picture, String>>;

pub(super) struct ImagePreview {
    pub(super) before: Side,
    pub(super) after: Side,
}

impl ImagePreview {
    pub(super) fn load(ctx: &egui::Context, before: Option<Vec<u8>>, after: Option<Vec<u8>>) -> Self {
        ImagePreview { before: picture(ctx, "diff-before", before), after: picture(ctx, "diff-after", after) }
    }
}

fn picture(ctx: &egui::Context, name: &str, bytes: Option<Vec<u8>>) -> Side {
    let bytes = bytes?;
    Some(decode(&bytes).map(|(img, size)| {
        let px = [img.width() as usize, img.height() as usize];
        let small = size[0].max(size[1]) as f32 <= MIN_SIDE;
        let opts = if small { egui::TextureOptions::NEAREST } else { egui::TextureOptions::LINEAR };
        let tex = ctx.load_texture(name, egui::ColorImage::from_rgba_unmultiplied(px, img.as_raw()), opts);
        Picture { tex, size, bytes: bytes.len() }
    }))
}

/// RGBA pixels (scaled down past MAX_SIDE) and the original size.
fn decode(bytes: &[u8]) -> Result<(image::RgbaImage, [u32; 2]), String> {
    if bytes.len() > MAX_BYTES {
        return Err(format!("Too large to preview ({})", human_size(bytes.len())));
    }
    let img = image::load_from_memory(bytes).map_err(|e| format!("Can't preview this image: {e}"))?;
    let size = [img.width(), img.height()];
    let img = if size[0].max(size[1]) > MAX_SIDE { img.thumbnail(MAX_SIDE, MAX_SIDE) } else { img };
    Ok((img.to_rgba8(), size))
}

fn human_size(n: usize) -> String {
    match n {
        n if n < 1024 => format!("{n} B"),
        n if n < 1024 * 1024 => format!("{:.1} KB", n as f64 / 1024.0),
        n => format!("{:.1} MB", n as f64 / (1024.0 * 1024.0)),
    }
}

pub(super) fn show(ui: &mut egui::Ui, p: &ImagePreview) {
    // Fit the panel's height (title row and margins take ~60 px), within MAX_H.
    let max_h = (ui.available_height() - 60.0).clamp(MIN_SIDE, MAX_H);
    egui::ScrollArea::both().id_salt("image_preview").auto_shrink(false).show(ui, |ui| {
        egui::Frame::new().inner_margin(Margin::symmetric(14, 12)).show(ui, |ui| {
            let w = ui.available_width();
            match (&p.before, &p.after) {
                (Some(_), Some(_)) => {
                    let col = ((w - 20.0) / 2.0).max(120.0);
                    ui.horizontal_top(|ui| {
                        column(ui, "Before", &p.before, col, max_h, RED);
                        ui.add_space(20.0);
                        column(ui, "After", &p.after, col, max_h, GREEN);
                    });
                }
                (None, Some(_)) => column(ui, "Added", &p.after, w, max_h, GREEN),
                (Some(_), None) => column(ui, "Deleted", &p.before, w, max_h, RED),
                (None, None) => {
                    ui.label(RichText::new("The file isn't available on either side.").color(MUTED));
                }
            }
        });
    });
}

fn column(ui: &mut egui::Ui, title: &str, side: &Side, width: f32, max_h: f32, accent: Color32) {
    ui.vertical(|ui| {
        ui.set_width(width);
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
            ui.painter().circle_filled(dot.center(), 4.0, accent);
            ui.label(bold(title).size(12.5).color(TEXT));
            if let Some(Ok(pic)) = side {
                ui.label(RichText::new(format!("{} × {} px · {}", pic.size[0], pic.size[1], human_size(pic.bytes))).size(11.5).color(FAINT));
            }
        });
        ui.add_space(6.0);
        match side {
            None => {
                ui.label(RichText::new("—").color(FAINT));
            }
            Some(Err(e)) => {
                ui.label(RichText::new(e).size(12.0).color(MUTED));
            }
            Some(Ok(pic)) => {
                let natural = vec2(pic.size[0] as f32, pic.size[1] as f32).max(vec2(1.0, 1.0));
                let longest = natural.x.max(natural.y);
                let grow = if longest < MIN_SIDE { MIN_SIDE / longest } else { 1.0 };
                let scale = grow.min(width / natural.x).min(max_h / natural.y);
                let (rect, _) = ui.allocate_exact_size(natural * scale, Sense::hover());
                let p = ui.painter();
                checkerboard(p, rect);
                p.image(pic.tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                p.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0_f32, BORDER), StrokeKind::Outside);
            }
        }
    });
}

/// Light grey squares behind the image so transparent pixels are visible.
fn checkerboard(p: &egui::Painter, rect: Rect) {
    const S: f32 = 8.0;
    p.rect_filled(rect, CornerRadius::ZERO, Color32::WHITE);
    let (cols, rows) = ((rect.width() / S).ceil() as i32, (rect.height() / S).ceil() as i32);
    for y in 0..rows {
        for x in (y % 2..cols).step_by(2) {
            let min = rect.min + vec2(x as f32 * S, y as f32 * S);
            let cell = Rect::from_min_size(min, vec2(S, S)).intersect(rect);
            p.rect_filled(cell, CornerRadius::ZERO, hex(0xECECEF));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_png_and_scales_huge_images_down() {
        let mut png = vec![];
        image::RgbaImage::from_pixel(3, 2, image::Rgba([255, 0, 0, 128]))
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let (img, size) = decode(&png).unwrap();
        assert_eq!((size, img.dimensions()), ([3, 2], (3, 2)));

        let mut big = vec![];
        image::RgbaImage::new(5000, 10).write_to(&mut std::io::Cursor::new(&mut big), image::ImageFormat::Png).unwrap();
        let (img, size) = decode(&big).unwrap();
        assert_eq!(size, [5000, 10]);
        assert!(img.width() <= MAX_SIDE);

        assert!(decode(b"not an image").is_err());
        assert!(is_image("assets/Icon.PNG") && is_image("a/b.webp") && !is_image("logo.svg") && !is_image("png"));
    }
}
