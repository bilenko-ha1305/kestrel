//! Design tokens (light and dark, macOS-like), fonts and the egui style.

use super::*;

pub(super) const fn hex(x: u32) -> Color32 {
    Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
}

/// Every color the UI uses, in a light and a dark version.
pub(super) struct Palette {
    pub(super) bg: Color32,
    pub(super) sidebar: Color32,
    pub(super) sidebar_hover: Color32,
    pub(super) surface: Color32,
    pub(super) surface_hi: Color32,
    pub(super) border: Color32,
    pub(super) border_strong: Color32,
    pub(super) text: Color32,
    pub(super) muted: Color32,
    pub(super) faint: Color32,
    pub(super) accent: Color32,
    pub(super) on_accent: Color32,
    pub(super) green: Color32,
    pub(super) red: Color32,
    pub(super) amber: Color32,
    pub(super) orange: Color32,
    pub(super) row_sel: Color32,
    pub(super) row_hover: Color32,
    pub(super) file_sel: Color32,
    pub(super) code_bg: Color32,
    pub(super) gutter_bg: Color32,
    pub(super) add_bg: Color32,
    pub(super) add_gutter: Color32,
    pub(super) del_bg: Color32,
    pub(super) del_gutter: Color32,
    pub(super) hunk_bg: Color32,
    pub(super) sidebar_sel: Color32,
    pub(super) tabbar: Color32,
    pub(super) canvas: Color32,
    pub(super) node_shadow: Color32,
    pub(super) edge_depends: Color32,
    pub(super) edge_implied: Color32,
    pub(super) edge_link: Color32,
    pub(super) err_bg: Color32,
    pub(super) err_border: Color32,
    pub(super) toast_bg: Color32,
    pub(super) toast_fg: Color32,
    pub(super) merged_bg: Color32,
    pub(super) merged_fg: Color32,
    pub(super) tag_bg: Color32,
    pub(super) tag_border: Color32,
    pub(super) tag_fg: Color32,
    pub(super) icon: Color32,
    pub(super) icon_soft: Color32,
    pub(super) hash_pill: Color32,
    pub(super) checker_a: Color32,
    pub(super) checker_b: Color32,
    pub(super) spec: Color32,
    pub(super) doc: Color32,
    pub(super) task: Color32,
    pub(super) purple: Color32,
    pub(super) selection: Color32,
}

const LIGHT: Palette = Palette {
    bg: hex(0xFFFFFF),
    sidebar: hex(0xF0F0F2),
    sidebar_hover: hex(0xE5E5E8),
    surface: hex(0xF2F2F4),
    surface_hi: hex(0xE6E6E9),
    border: hex(0xE5E5E7),
    border_strong: hex(0xD4D4D8),
    text: hex(0x1D1D1F),
    muted: hex(0x6E6E73),
    faint: hex(0x8E8E93),
    accent: hex(0x3478F6),
    on_accent: hex(0xFFFFFF),
    green: hex(0x2DA44E),
    red: hex(0xCF222E),
    amber: hex(0xBF8700),
    orange: hex(0xF08A24),
    row_sel: hex(0xE8E8EB),
    row_hover: hex(0xF6F6F8),
    file_sel: hex(0xDBE9FD),
    code_bg: hex(0xF6F8FA),
    gutter_bg: hex(0xFAFAFA),
    add_bg: hex(0xE6F4EA),
    add_gutter: hex(0xD3ECDA),
    del_bg: hex(0xFDECEC),
    del_gutter: hex(0xF8D7D7),
    hunk_bg: hex(0xEEF4FE),
    sidebar_sel: hex(0xDCDCE0),
    tabbar: hex(0xF7F7F8),
    canvas: hex(0xFAFAFB),
    node_shadow: hex(0xE6E6EA),
    edge_depends: hex(0x8E8E96),
    edge_implied: hex(0xA6A6B0),
    edge_link: hex(0xBDBDC6),
    err_bg: hex(0xFFF1F1),
    err_border: hex(0xF5C2C2),
    toast_bg: hex(0x1D1D1F),
    toast_fg: hex(0xF5F5F7),
    merged_bg: hex(0xDCF5E3),
    merged_fg: hex(0x1F7A3A),
    tag_bg: hex(0xFBF7F2),
    tag_border: hex(0xE4D3BF),
    tag_fg: hex(0x7A5230),
    icon: hex(0x3A3A3C),
    icon_soft: hex(0x5A5A5E),
    hash_pill: hex(0xE3EEFD),
    checker_a: hex(0xFFFFFF),
    checker_b: hex(0xECECEF),
    spec: hex(0x8250DF),
    doc: hex(0x0A7EA4),
    task: hex(0xD4760A),
    purple: hex(0x8E5CE0),
    selection: hex(0xCFE2FD),
};

const DARK: Palette = Palette {
    bg: hex(0x1E1E20),
    sidebar: hex(0x252528),
    sidebar_hover: hex(0x303034),
    surface: hex(0x2C2C2F),
    surface_hi: hex(0x3A3A3E),
    border: hex(0x38383C),
    border_strong: hex(0x4A4A50),
    text: hex(0xECECEE),
    muted: hex(0xA1A1A6),
    faint: hex(0x7E7E85),
    accent: hex(0x4C8DF8),
    on_accent: hex(0xFFFFFF),
    green: hex(0x3FB950),
    red: hex(0xF85149),
    amber: hex(0xD29922),
    orange: hex(0xF0883E),
    row_sel: hex(0x34343A),
    row_hover: hex(0x28282C),
    file_sel: hex(0x1F3A5F),
    code_bg: hex(0x1A1A1C),
    gutter_bg: hex(0x202023),
    add_bg: hex(0x1B3324),
    add_gutter: hex(0x214A2E),
    del_bg: hex(0x3D1E20),
    del_gutter: hex(0x5A2427),
    hunk_bg: hex(0x1C2A40),
    sidebar_sel: hex(0x3A3A3F),
    tabbar: hex(0x222225),
    canvas: hex(0x19191B),
    node_shadow: hex(0x111113),
    edge_depends: hex(0x8A8A92),
    edge_implied: hex(0x6E6E76),
    edge_link: hex(0x55555C),
    err_bg: hex(0x3A1D1F),
    err_border: hex(0x6B2A2E),
    toast_bg: hex(0xECECEE),
    toast_fg: hex(0x1D1D1F),
    merged_bg: hex(0x1E3A27),
    merged_fg: hex(0x6FDD8B),
    tag_bg: hex(0x33291F),
    tag_border: hex(0x5E4A33),
    tag_fg: hex(0xE3B98A),
    icon: hex(0xD8D8DC),
    icon_soft: hex(0xB0B0B5),
    hash_pill: hex(0x1F3A5F),
    checker_a: hex(0x3A3A3E),
    checker_b: hex(0x2E2E32),
    spec: hex(0xA77BF3),
    doc: hex(0x3BB4D8),
    task: hex(0xF0A040),
    purple: hex(0xA98AF0),
    selection: hex(0x264F78),
};

static IS_DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The active palette.
pub(super) fn pal() -> &'static Palette {
    if is_dark() { &DARK } else { &LIGHT }
}

pub(super) fn is_dark() -> bool {
    IS_DARK.load(std::sync::atomic::Ordering::Relaxed)
}

/// Switches palette and egui style; call when the theme changes.
pub(super) fn set_dark(ctx: &egui::Context, dark: bool) {
    IS_DARK.store(dark, std::sync::atomic::Ordering::Relaxed);
    setup_style(ctx);
}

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

/// Width of a toolbar button (icon over label).
pub(super) const TOOL_W: f32 = 64.0;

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
    let dark = is_dark();
    ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = pal().bg;
    v.window_fill = pal().bg;
    v.extreme_bg_color = pal().bg;
    v.faint_bg_color = pal().surface;
    v.code_bg_color = pal().code_bg;
    v.hyperlink_color = pal().accent;
    v.selection.bg_fill = pal().selection;
    v.selection.stroke = Stroke::new(1.0_f32, pal().accent);
    v.window_stroke = Stroke::new(1.0_f32, pal().border);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.window_shadow = egui::Shadow { offset: [0, 6], blur: 24, spread: 0, color: Color32::from_black_alpha(28) };
    v.popup_shadow = egui::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(24) };
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal().border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal().text);
    v.widgets.inactive.bg_fill = pal().surface;
    v.widgets.inactive.weak_bg_fill = pal().surface;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal().border_strong); // text field borders
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal().text);
    v.widgets.hovered.bg_fill = pal().surface_hi;
    v.widgets.hovered.weak_bg_fill = pal().surface_hi;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, pal().faint);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, pal().text);
    v.widgets.active.bg_fill = pal().border_strong;
    v.widgets.active.weak_bg_fill = pal().border_strong;
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, pal().text);
    v.widgets.open.weak_bg_fill = pal().surface_hi;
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
        'A' | '?' => pal().green,
        'D' => pal().red,
        'R' | 'C' => pal().purple,
        'U' => pal().amber,
        _ => pal().accent,
    }
}
