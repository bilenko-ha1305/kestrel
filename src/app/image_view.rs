//! Image previews in the diff panel: before / after instead of "Binary files differ".

use super::*;
use super::dialogs::dialog_frame;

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

/// Natural size in points, enlarged if tiny (pixel-sharp), shrunk to fit `avail`.
fn fit(px: [u32; 2], avail: Vec2) -> Vec2 {
    let natural = vec2(px[0] as f32, px[1] as f32).max(vec2(1.0, 1.0));
    let longest = natural.x.max(natural.y);
    let grow = if longest < MIN_SIDE { MIN_SIDE / longest } else { 1.0 };
    natural * grow.min(avail.x / natural.x).min(avail.y / natural.y).max(0.01)
}

/// The viewer's size: fill `avail` ("fit to window"), or actual pixels shrunk only if needed.
fn view_size(px: [u32; 2], avail: Vec2, actual: bool) -> Vec2 {
    let natural = vec2(px[0] as f32, px[1] as f32).max(vec2(1.0, 1.0));
    let fill = (avail.x / natural.x).min(avail.y / natural.y);
    natural * if actual { fill.min(1.0) } else { fill }.max(0.01)
}

fn paint(p: &egui::Painter, pic: &Picture, rect: Rect, alpha: f32) {
    p.image(pic.tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE.gamma_multiply(alpha));
}

fn info(pic: &Picture) -> String {
    format!("{} × {} px · {}", pic.size[0], pic.size[1], human_size(pic.bytes))
}

/// The preview in the diff panel. Returns true when an image was clicked (open the viewer).
pub(super) fn show(ui: &mut egui::Ui, p: &ImagePreview) -> bool {
    // Fit the panel's height (title row and margins take ~60 px), within MAX_H.
    let max_h = (ui.available_height() - 60.0).clamp(MIN_SIDE, MAX_H);
    let mut clicked = false;
    egui::ScrollArea::both().id_salt("image_preview").auto_shrink(false).show(ui, |ui| {
        egui::Frame::new().inner_margin(Margin::symmetric(14, 12)).show(ui, |ui| {
            let w = ui.available_width();
            match (&p.before, &p.after) {
                (Some(_), Some(_)) => {
                    let col = ((w - 20.0) / 2.0).max(120.0);
                    ui.horizontal_top(|ui| {
                        clicked |= column(ui, "Before", &p.before, col, max_h, pal().red);
                        ui.add_space(20.0);
                        clicked |= column(ui, "After", &p.after, col, max_h, pal().green);
                    });
                }
                (None, Some(_)) => clicked |= column(ui, "Added", &p.after, w, max_h, pal().green),
                (Some(_), None) => clicked |= column(ui, "Deleted", &p.before, w, max_h, pal().red),
                (None, None) => {
                    ui.label(RichText::new("The file isn't available on either side.").color(pal().muted));
                }
            }
        });
    });
    clicked
}

fn title(ui: &mut egui::Ui, text: &str, side: &Side, accent: Color32) {
    ui.horizontal(|ui| {
        let (dot, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
        ui.painter().circle_filled(dot.center(), 4.0, accent);
        ui.label(bold(text).size(12.5).color(pal().text));
        if let Some(Ok(pic)) = side {
            ui.label(RichText::new(info(pic)).size(11.5).color(pal().faint));
        }
    });
}

/// One labelled picture; returns true if it was clicked.
fn column(ui: &mut egui::Ui, text: &str, side: &Side, width: f32, max_h: f32, accent: Color32) -> bool {
    let mut clicked = false;
    ui.vertical(|ui| {
        ui.set_width(width);
        title(ui, text, side, accent);
        ui.add_space(6.0);
        match side {
            None => {
                ui.label(RichText::new("—").color(pal().faint));
            }
            Some(Err(e)) => {
                ui.label(RichText::new(e).size(12.0).color(pal().muted));
            }
            Some(Ok(pic)) => {
                let (rect, resp) = ui.allocate_exact_size(fit(pic.size, vec2(width, max_h)), Sense::click());
                let p = ui.painter();
                checkerboard(p, rect);
                paint(p, pic, rect, 1.0);
                let stroke = if resp.hovered() { Stroke::new(1.5_f32, pal().accent) } else { Stroke::new(1.0_f32, pal().border) };
                p.rect_stroke(rect, CornerRadius::ZERO, stroke, StrokeKind::Outside);
                clicked = resp.on_hover_cursor(egui::CursorIcon::ZoomIn).on_hover_text("Open").clicked();
            }
        }
    });
    clicked
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Compare {
    SideBySide,
    Swipe,
    Onion,
}

/// The full-size viewer opened by clicking a preview.
pub(super) struct Viewer {
    mode: Compare,
    /// Swipe divider position (0 = all "after", 1 = all "before").
    split: f32,
    /// Onion skin: opacity of "after" over "before".
    opacity: f32,
    /// Actual pixels instead of fitting the window.
    actual: bool,
}

impl Viewer {
    pub(super) fn new() -> Self {
        Viewer { mode: Compare::SideBySide, split: 0.5, opacity: 0.5, actual: false }
    }
}

/// Draws the viewer; returns false when it should close.
pub(super) fn viewer(ctx: &egui::Context, v: &mut Viewer, p: &ImagePreview, path: &str) -> bool {
    let mut keep = true;
    let screen = ctx.screen_rect();
    let both = matches!((&p.before, &p.after), (Some(Ok(_)), Some(Ok(_))));
    if !both {
        v.mode = Compare::SideBySide;
    }
    let modal = egui::Modal::new(Id::new("image_viewer")).frame(dialog_frame()).show(ctx, |ui| {
        let size = vec2(screen.width() - 120.0, screen.height() - 120.0).max(vec2(400.0, 300.0));
        ui.set_width(size.x);
        ui.horizontal(|ui| {
            ui.label(RichText::new(icon::IMAGE).size(16.0).color(pal().faint));
            ui.label(RichText::new(path).monospace().size(13.0).color(pal().text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, icon::X, false).on_hover_text("Close (Esc)").clicked() {
                    keep = false;
                }
                ui.add_space(8.0);
                let zoom = if v.actual { "Actual size" } else { "Fit to window" };
                if ui.add(egui::Button::new(RichText::new(format!("{}  {zoom}", icon::MAGNIFYING_GLASS)).size(12.0)).corner_radius(6))
                    .on_hover_text("Switch between fitting the window and actual pixels")
                    .clicked()
                {
                    v.actual = !v.actual;
                }
                if both {
                    ui.add_space(8.0);
                    for (m, label) in [(Compare::Onion, "Onion skin"), (Compare::Swipe, "Swipe"), (Compare::SideBySide, "Side by side")] {
                        if tab_button(ui, label, v.mode == m).clicked() {
                            v.mode = m;
                        }
                    }
                }
            });
        });
        ui.add_space(10.0);
        let area = vec2(size.x, size.y - 110.0);
        match v.mode {
            Compare::SideBySide => side_by_side(ui, p, area, v.actual),
            Compare::Swipe | Compare::Onion => {
                let (Some(Ok(before)), Some(Ok(after))) = (&p.before, &p.after) else { return };
                overlay(ui, v, before, after, area);
            }
        }
    });
    if modal.should_close() {
        keep = false;
    }
    keep
}

fn side_by_side(ui: &mut egui::Ui, p: &ImagePreview, area: Vec2, actual: bool) {
    let sides: Vec<(&str, &Side, Color32)> = match (&p.before, &p.after) {
        (Some(_), Some(_)) => vec![("Before", &p.before, pal().red), ("After", &p.after, pal().green)],
        (None, Some(_)) => vec![("Added", &p.after, pal().green)],
        (Some(_), None) => vec![("Deleted", &p.before, pal().red)],
        (None, None) => vec![],
    };
    let gap = 24.0;
    let n = sides.len().max(1) as f32;
    let col = vec2((area.x - gap * (n - 1.0)) / n, area.y - 30.0);
    ui.horizontal_top(|ui| {
        for (k, (text, side, accent)) in sides.into_iter().enumerate() {
            if k > 0 {
                ui.add_space(gap);
            }
            ui.vertical(|ui| {
                ui.set_width(col.x);
                title(ui, text, side, accent);
                ui.add_space(8.0);
                let (cell, _) = ui.allocate_exact_size(col, Sense::hover());
                match side {
                    Some(Ok(pic)) => {
                        let rect = Rect::from_center_size(cell.center(), view_size(pic.size, col, actual));
                        checkerboard(ui.painter(), rect);
                        paint(ui.painter(), pic, rect, 1.0);
                        ui.painter().rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0_f32, pal().border), StrokeKind::Outside);
                    }
                    Some(Err(e)) => {
                        ui.painter().text(cell.center(), Align2::CENTER_CENTER, e, FontId::proportional(13.0), pal().muted);
                    }
                    None => {}
                }
            });
        }
    });
}

/// Swipe and onion skin: both images in one box, at the same scale.
fn overlay(ui: &mut egui::Ui, v: &mut Viewer, before: &Picture, after: &Picture, area: Vec2) {
    ui.horizontal(|ui| {
        title(ui, "Before", &None, pal().red);
        ui.label(RichText::new(info(before)).size(11.5).color(pal().faint));
        ui.add_space(16.0);
        title(ui, "After", &None, pal().green);
        ui.label(RichText::new(info(after)).size(11.5).color(pal().faint));
        if v.mode == Compare::Onion {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(egui::Slider::new(&mut v.opacity, 0.0..=1.0).show_value(false));
                ui.label(RichText::new("After opacity").size(12.0).color(pal().muted));
            });
        }
    });
    ui.add_space(8.0);
    let (cell, resp) = ui.allocate_exact_size(vec2(area.x, area.y - 30.0), Sense::click_and_drag());
    // One scale for both, from the larger of the two; each centered in the shared box.
    let union = [before.size[0].max(after.size[0]), before.size[1].max(after.size[1])];
    let bx = Rect::from_center_size(cell.center(), view_size(union, cell.size(), v.actual));
    let scale = bx.width() / union[0] as f32;
    let place = |pic: &Picture| Rect::from_center_size(bx.center(), vec2(pic.size[0] as f32, pic.size[1] as f32) * scale);
    let (rb, ra) = (place(before), place(after));
    let p = ui.painter();
    checkerboard(p, bx);
    match v.mode {
        Compare::Swipe => {
            if let Some(pos) = resp.interact_pointer_pos() {
                v.split = ((pos.x - bx.left()) / bx.width()).clamp(0.0, 1.0);
            }
            let x = bx.left() + bx.width() * v.split;
            // Before on the left of the divider, after on the right.
            paint(&p.with_clip_rect(Rect::from_min_max(bx.min, pos2(x, bx.bottom()))), before, rb, 1.0);
            paint(&p.with_clip_rect(Rect::from_min_max(pos2(x, bx.top()), bx.max)), after, ra, 1.0);
            p.vline(x, bx.y_range(), Stroke::new(2.0_f32, pal().accent));
            p.circle(pos2(x, bx.center().y), 11.0, pal().bg, Stroke::new(2.0_f32, pal().accent));
            p.text(pos2(x, bx.center().y), Align2::CENTER_CENTER, icon::ARROWS_LEFT_RIGHT, FontId::proportional(12.0), pal().accent);
            // Which side is which.
            for (text, pos, align) in [("Before", bx.left_top() + vec2(8.0, 8.0), Align2::LEFT_TOP), ("After", bx.right_top() + vec2(-8.0, 8.0), Align2::RIGHT_TOP)] {
                let g = p.layout_no_wrap(text.to_string(), bold_font(11.5), pal().bg);
                let r = align.anchor_size(pos, g.size() + vec2(12.0, 6.0));
                p.rect_filled(r, CornerRadius::same(5), Color32::from_black_alpha(140));
                p.galley(r.min + vec2(6.0, 3.0), g, pal().bg);
            }
            resp.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        }
        Compare::Onion => {
            paint(p, before, rb, 1.0);
            paint(p, after, ra, v.opacity);
        }
        Compare::SideBySide => {}
    }
    p.rect_stroke(bx, CornerRadius::ZERO, Stroke::new(1.0_f32, pal().border), StrokeKind::Outside);
}

/// Light grey squares behind the image so transparent pixels are visible.
fn checkerboard(p: &egui::Painter, rect: Rect) {
    const S: f32 = 8.0;
    p.rect_filled(rect, CornerRadius::ZERO, pal().checker_a);
    let (cols, rows) = ((rect.width() / S).ceil() as i32, (rect.height() / S).ceil() as i32);
    for y in 0..rows {
        for x in (y % 2..cols).step_by(2) {
            let min = rect.min + vec2(x as f32 * S, y as f32 * S);
            let cell = Rect::from_min_size(min, vec2(S, S)).intersect(rect);
            p.rect_filled(cell, CornerRadius::ZERO, pal().checker_b);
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
