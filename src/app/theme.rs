//! Design tokens (light and dark; paper, ink and one orange accent, like a printed cheat sheet), fonts and the egui style.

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
    bg: hex(0xF2EEE6),
    sidebar: hex(0xEBE6DC),
    sidebar_hover: hex(0xE2DCCF),
    surface: hex(0xE7E1D5),
    surface_hi: hex(0xDCD5C6),
    border: hex(0xCFC7B7),
    border_strong: hex(0x161616),
    text: hex(0x161616),
    muted: hex(0x5C5852),
    faint: hex(0x8A847A),
    accent: hex(0xF0561D),
    on_accent: hex(0xFFFFFF),
    green: hex(0x2F7D3B),
    red: hex(0xC4321C),
    amber: hex(0xB07A12),
    orange: hex(0xF0561D),
    row_sel: hex(0xE3DCCD),
    row_hover: hex(0xEAE4D8),
    file_sel: hex(0xF7D5C4),
    code_bg: hex(0xE7E1D5),
    gutter_bg: hex(0xECE7DD),
    add_bg: hex(0xDDE9D3),
    add_gutter: hex(0xCBDFBE),
    del_bg: hex(0xF5DCD2),
    del_gutter: hex(0xEEC6B7),
    hunk_bg: hex(0xE3DCCD),
    sidebar_sel: hex(0xDCD5C6),
    tabbar: hex(0xEBE6DC),
    canvas: hex(0xF2EEE6),
    node_shadow: hex(0xDCD5C6),
    edge_depends: hex(0x3A3733),
    edge_implied: hex(0x8A847A),
    edge_link: hex(0xB5AD9F),
    err_bg: hex(0xF7DED3),
    err_border: hex(0xF0561D),
    toast_bg: hex(0x161616),
    toast_fg: hex(0xF2EEE6),
    merged_bg: hex(0xDDE9D3),
    merged_fg: hex(0x2F7D3B),
    tag_bg: hex(0xF2EEE6),
    tag_border: hex(0x5C5852),
    tag_fg: hex(0x161616),
    icon: hex(0x161616),
    icon_soft: hex(0x5C5852),
    hash_pill: hex(0xE3DCCD),
    checker_a: hex(0xF2EEE6),
    checker_b: hex(0xE2DCCF),
    spec: hex(0x7B4FC4),
    doc: hex(0x1F6E8C),
    task: hex(0xF0561D),
    purple: hex(0x7B4FC4),
    selection: hex(0xF7C9B3),
};

const DARK: Palette = Palette {
    bg: hex(0x161616),
    sidebar: hex(0x1C1C1B),
    sidebar_hover: hex(0x262624),
    surface: hex(0x232321),
    surface_hi: hex(0x2E2E2B),
    border: hex(0x34332F),
    border_strong: hex(0xE9E4DA),
    text: hex(0xF2EEE6),
    muted: hex(0xB3ADA2),
    faint: hex(0x857F75),
    accent: hex(0xFF6A2B),
    on_accent: hex(0x161616),
    green: hex(0x7FBF6A),
    red: hex(0xFF6A55),
    amber: hex(0xE0AE45),
    orange: hex(0xFF6A2B),
    row_sel: hex(0x2E2D2A),
    row_hover: hex(0x222220),
    file_sel: hex(0x4A2617),
    code_bg: hex(0x1F1F1D),
    gutter_bg: hex(0x1B1B1A),
    add_bg: hex(0x1F2E1C),
    add_gutter: hex(0x2A4226),
    del_bg: hex(0x3A1E16),
    del_gutter: hex(0x55291C),
    hunk_bg: hex(0x262522),
    sidebar_sel: hex(0x2E2D2A),
    tabbar: hex(0x1C1C1B),
    canvas: hex(0x141414),
    node_shadow: hex(0x0C0C0C),
    edge_depends: hex(0xC9C3B8),
    edge_implied: hex(0x857F75),
    edge_link: hex(0x55524C),
    err_bg: hex(0x3A1E16),
    err_border: hex(0xFF6A2B),
    toast_bg: hex(0xF2EEE6),
    toast_fg: hex(0x161616),
    merged_bg: hex(0x1F2E1C),
    merged_fg: hex(0x7FBF6A),
    tag_bg: hex(0x161616),
    tag_border: hex(0xB3ADA2),
    tag_fg: hex(0xF2EEE6),
    icon: hex(0xF2EEE6),
    icon_soft: hex(0xB3ADA2),
    hash_pill: hex(0x2E2D2A),
    checker_a: hex(0x232321),
    checker_b: hex(0x1B1B1A),
    spec: hex(0xB08CF0),
    doc: hex(0x5DB7D6),
    task: hex(0xFF6A2B),
    purple: hex(0xB08CF0),
    selection: hex(0x6B3018),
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
    hex(0xF0561D),
    hex(0x3478F6),
    hex(0x34A853),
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

/// Editorial serif for headings.
pub(super) fn serif_family() -> FontFamily {
    FontFamily::Name("serif".into())
}

pub(super) fn bold(t: impl Into<String>) -> RichText {
    RichText::new(t).family(bold_family())
}

pub(super) fn bold_font(size: f32) -> FontId {
    FontId::new(size, bold_family())
}

/// System fonts on macOS (SF Pro / SF Mono, Helvetica Neue Medium for bold, New York for headings), egui defaults elsewhere.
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
    let serif = [
        ("/System/Library/Fonts/NewYork.ttf", 0),
        ("C:\\Windows\\Fonts\\georgia.ttf", 0),
        ("/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf", 0),
        ("/usr/share/fonts/TTF/DejaVuSerif.ttf", 0),
    ];
    let regular = fonts.families[&FontFamily::Proportional].clone();
    fonts.families.insert(serif_family(), regular);
    add(&mut fonts, "serif", &serif, serif_family());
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
    v.window_stroke = Stroke::new(1.5_f32, pal().border_strong);
    v.window_corner_radius = CornerRadius::ZERO;
    v.menu_corner_radius = CornerRadius::ZERO;
    // Flat print look: a hard offset block instead of a soft blur.
    v.window_shadow = egui::Shadow { offset: [4, 4], blur: 0, spread: 0, color: pal().border_strong };
    v.popup_shadow = egui::Shadow { offset: [3, 3], blur: 0, spread: 0, color: pal().border_strong };
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal().border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal().text);
    v.widgets.inactive.bg_fill = pal().surface;
    v.widgets.inactive.weak_bg_fill = pal().surface;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal().border_strong); // text field borders
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal().text);
    v.widgets.hovered.bg_fill = pal().surface_hi;
    v.widgets.hovered.weak_bg_fill = pal().surface_hi;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, pal().accent);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, pal().text);
    v.widgets.active.bg_fill = pal().border_strong;
    v.widgets.active.weak_bg_fill = pal().border_strong;
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, pal().text);
    v.widgets.open.weak_bg_fill = pal().surface_hi;
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::ZERO;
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
            (TextStyle::Small, FontId::monospace(10.5)),
            (TextStyle::Body, FontId::proportional(13.5)),
            (TextStyle::Button, FontId::proportional(13.0)),
            (TextStyle::Heading, FontId::new(20.0, serif_family())),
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
