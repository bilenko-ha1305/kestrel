//! Design tokens (light, macOS-like), fonts and the egui style.

use super::*;

pub(super) const fn hex(x: u32) -> Color32 {
    Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
}

pub(super) const BG: Color32 = hex(0xFFFFFF);

pub(super) const SIDEBAR: Color32 = hex(0xF0F0F2);

pub(super) const SIDEBAR_HOVER: Color32 = hex(0xE5E5E8);

pub(super) const SURFACE: Color32 = hex(0xF2F2F4);

pub(super) const SURFACE_HI: Color32 = hex(0xE6E6E9);

pub(super) const BORDER: Color32 = hex(0xE5E5E7);

pub(super) const BORDER_STRONG: Color32 = hex(0xD4D4D8);

pub(super) const TEXT: Color32 = hex(0x1D1D1F);

pub(super) const MUTED: Color32 = hex(0x6E6E73);

pub(super) const FAINT: Color32 = hex(0x8E8E93);

pub(super) const ACCENT: Color32 = hex(0x3478F6);

pub(super) const ON_ACCENT: Color32 = hex(0xFFFFFF);

pub(super) const GREEN: Color32 = hex(0x2DA44E);

pub(super) const RED: Color32 = hex(0xCF222E);

pub(super) const AMBER: Color32 = hex(0xBF8700);

pub(super) const ORANGE: Color32 = hex(0xF08A24);

pub(super) const ROW_SEL: Color32 = hex(0xE8E8EB);

pub(super) const ROW_HOVER: Color32 = hex(0xF6F6F8);

pub(super) const FILE_SEL: Color32 = hex(0xDBE9FD);

pub(super) const CODE_BG: Color32 = hex(0xF6F8FA);

pub(super) const GUTTER_BG: Color32 = hex(0xFAFAFA);

pub(super) const ADD_BG: Color32 = hex(0xE6F4EA);

pub(super) const ADD_GUTTER: Color32 = hex(0xD3ECDA);

pub(super) const DEL_BG: Color32 = hex(0xFDECEC);

pub(super) const DEL_GUTTER: Color32 = hex(0xF8D7D7);

pub(super) const HUNK_BG: Color32 = hex(0xEEF4FE);

pub(super) const LANES: [Color32; 8] = [
    hex(0x3478F6),
    hex(0x34A853),
    hex(0xF08A24),
    hex(0x8E5CE0),
    hex(0xE0457B),
    hex(0x14A3B8),
    hex(0xE5484D),
    hex(0xC9A227),
];

pub(super) const TOOLBAR_H: f32 = 52.0;

pub(super) const ROW_H: f32 = 26.0;

pub(super) const LANE_W: f32 = 14.0;

pub(super) const MAX_LANES: usize = 20;

pub(super) const LOG_LIMIT: usize = 3000;

/// Room for the macOS window buttons drawn over the content; other platforms keep a native title bar.
pub(super) const TRAFFIC_LIGHTS_W: f32 = if cfg!(target_os = "macos") { 78.0 } else { 0.0 };

pub(super) const MODELS: [(&str, &str); 5] = [("", "Default model"), ("opus", "Opus"), ("sonnet", "Sonnet"), ("haiku", "Haiku"), ("fable", "Fable")];

pub(super) const MODES: [(&str, &str); 4] = [
    ("acceptEdits", "Accept edits"),
    ("auto", "Auto"),
    ("plan", "Plan (read-only)"),
    ("bypassPermissions", "Bypass permissions"),
];

pub(super) fn bold_family() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub(super) fn bold(t: impl Into<String>) -> RichText {
    RichText::new(t).family(bold_family())
}

pub(super) fn bold_font(size: f32) -> FontId {
    FontId::new(size, bold_family())
}

/// System fonts on macOS (SF Pro / SF Mono, Helvetica Neue Medium for bold), egui defaults elsewhere.
pub(super) fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    /// Uses the first (path, face index) that exists; egui's built-in fonts otherwise.
    fn add(fonts: &mut egui::FontDefinitions, name: &str, candidates: &[(&str, u32)], family: FontFamily) {
        for &(path, index) in candidates {
            if let Ok(bytes) = std::fs::read(path) {
                let mut data = egui::FontData::from_owned(bytes);
                data.index = index;
                fonts.font_data.insert(name.into(), data.into());
                fonts.families.entry(family).or_default().insert(0, name.into());
                return;
            }
        }
    }
    let ui = [
        ("/System/Library/Fonts/SFNS.ttf", 0),
        ("C:\\Windows\\Fonts\\segoeui.ttf", 0),
        ("/usr/share/fonts/truetype/ubuntu/Ubuntu[wdth,wght].ttf", 0),
        ("/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf", 0),
        ("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf", 0),
        ("/usr/share/fonts/noto/NotoSans-Regular.ttf", 0),
        ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 0),
        ("/usr/share/fonts/TTF/DejaVuSans.ttf", 0),
    ];
    let mono = [
        ("/System/Library/Fonts/SFNSMono.ttf", 0),
        ("C:\\Windows\\Fonts\\consola.ttf", 0),
        ("/usr/share/fonts/truetype/ubuntu/UbuntuMono-R.ttf", 0),
        ("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf", 0),
        ("/usr/share/fonts/TTF/DejaVuSansMono.ttf", 0),
    ];
    let bold = [
        ("/System/Library/Fonts/HelveticaNeue.ttc", 10), // Medium
        ("C:\\Windows\\Fonts\\seguisb.ttf", 0),        // Segoe UI Semibold
        ("/usr/share/fonts/truetype/ubuntu/Ubuntu-M.ttf", 0),
        ("/usr/share/fonts/truetype/noto/NotoSans-Medium.ttf", 0),
        ("/usr/share/fonts/noto/NotoSans-Medium.ttf", 0),
        ("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 0),
        ("/usr/share/fonts/TTF/DejaVuSans-Bold.ttf", 0),
    ];
    add(&mut fonts, "ui", &ui, FontFamily::Proportional);
    add(&mut fonts, "ui-mono", &mono, FontFamily::Monospace);
    // Bold falls back to the regular stack (incl. icons) for anything it lacks.
    let regular = fonts.families[&FontFamily::Proportional].clone();
    fonts.families.insert(bold_family(), regular);
    add(&mut fonts, "bold", &bold, bold_family());
    // Icons also in monospace, for buttons that mix them with code text.
    fonts.families.entry(FontFamily::Monospace).or_default().push("phosphor".into());
    ctx.set_fonts(fonts);
}

pub(super) fn setup_style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Light);
    let mut v = egui::Visuals::light();
    v.panel_fill = BG;
    v.window_fill = BG;
    v.extreme_bg_color = BG;
    v.faint_bg_color = SURFACE;
    v.code_bg_color = CODE_BG;
    v.hyperlink_color = ACCENT;
    v.selection.bg_fill = hex(0xCFE2FD);
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    v.window_stroke = Stroke::new(1.0_f32, BORDER);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.window_shadow = egui::Shadow { offset: [0, 6], blur: 24, spread: 0, color: Color32::from_black_alpha(28) };
    v.popup_shadow = egui::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(24) };
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.inactive.bg_fill = SURFACE;
    v.widgets.inactive.weak_bg_fill = SURFACE;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_STRONG); // text field borders
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.hovered.bg_fill = SURFACE_HI;
    v.widgets.hovered.weak_bg_fill = SURFACE_HI;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, FAINT);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.active.bg_fill = BORDER_STRONG;
    v.widgets.active.weak_bg_fill = BORDER_STRONG;
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.open.weak_bg_fill = SURFACE_HI;
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(6);
        w.expansion = 0.0;
    }
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(8.0, 6.0);
        s.spacing.button_padding = vec2(10.0, 5.0);
        s.spacing.interact_size.y = 26.0;
        s.spacing.menu_margin = Margin::same(6);
        s.interaction.selectable_labels = true;
        s.text_styles = [
            (TextStyle::Small, FontId::proportional(11.0)),
            (TextStyle::Body, FontId::proportional(13.5)),
            (TextStyle::Button, FontId::proportional(13.0)),
            (TextStyle::Heading, FontId::new(17.0, bold_family())),
            (TextStyle::Monospace, FontId::monospace(12.5)),
        ]
        .into();
    });
}

/// Linear blend: t=0 gives `a`, t=1 gives `b`.
pub(super) fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

pub(super) fn lane_color(l: usize) -> Color32 {
    LANES[l % LANES.len()]
}

pub(super) fn code_color(c: char) -> Color32 {
    match c {
        'A' | '?' => GREEN,
        'D' => RED,
        'R' | 'C' => hex(0x8E5CE0),
        'U' => AMBER,
        _ => ACCENT,
    }
}
