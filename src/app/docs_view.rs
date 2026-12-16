//! Docs view: specs, documentation and tasks in the repo, their dependency graph and a reader.

use super::*;
use crate::docs::{self, DocGraph, DocKind, EdgeKind};

const NODE_W: f32 = 230.0;
const NODE_H: f32 = 58.0;
const GAP_X: f32 = 96.0;
const GAP_Y: f32 = 22.0;

pub(super) struct DocsState {
    pub(super) graph: DocGraph,
    pub(super) selected: Option<usize>,
    filter: String,
    hidden: HashSet<DocKind>,
    /// Visible part of the graph canvas (pan / zoom).
    pub(super) scene: Rect,
    hover: Option<usize>,
    md: egui_commonmark::CommonMarkCache,
    /// Files may have changed (commit, checkout, Claude edits): rescan before showing.
    pub(super) stale: bool,
    /// Fit the graph to the canvas on the next frame (needs the canvas size).
    fit: bool,
    /// Canvas size last frame: when panels open or resize, the visible area grows or
    /// shrinks with it instead of the zoom changing.
    canvas: Vec2,
}

impl DocsState {
    /// A fresh scan; keeps selection, filters and view from the previous one.
    fn new(graph: DocGraph, prev: Option<&DocsState>) -> Self {
        let selected = prev.and_then(|p| p.selected.map(|i| p.graph.docs[i].path.clone())).and_then(|path| graph.find(&path));
        let mut s = DocsState {
            graph,
            selected,
            filter: prev.map(|p| p.filter.clone()).unwrap_or_default(),
            hidden: prev.map(|p| p.hidden.clone()).unwrap_or_default(),
            scene: Rect::NOTHING,
            hover: None,
            md: Default::default(),
            stale: false,
            fit: prev.is_none(),
            canvas: prev.map_or(Vec2::ZERO, |p| p.canvas),
        };
        if let Some(p) = prev {
            s.scene = p.scene;
        }
        s
    }

    pub(super) fn node_rect(&self, i: usize) -> Rect {
        let (x, y) = self.graph.pos[i];
        Rect::from_min_size(pos2(x * (NODE_W + GAP_X), y * (NODE_H + GAP_Y)), vec2(NODE_W, NODE_H))
    }

    /// Whole graph if it fits at a readable zoom (≥ 70%, ≤ 100%); otherwise its
    /// top-left part, where the dependencies start.
    fn fit_rect(&self, canvas: Vec2) -> Rect {
        let all = (0..self.graph.docs.len()).map(|i| self.node_rect(i)).reduce(|a, b| a.union(b));
        let b = all.unwrap_or(Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 400.0))).expand(48.0);
        let zoom = (canvas.x / b.width()).min(canvas.y / b.height()).clamp(0.7, 1.0);
        let size = canvas / zoom;
        let cx = if size.x >= b.width() { b.center().x } else { b.left() + size.x / 2.0 };
        let cy = if size.y >= b.height() { b.center().y } else { b.top() + size.y / 2.0 };
        Rect::from_center_size(pos2(cx, cy), size)
    }

    fn matches(&self, i: usize) -> bool {
        let d = &self.graph.docs[i];
        if self.hidden.contains(&d.kind) {
            return false;
        }
        let f = self.filter.trim().to_lowercase();
        f.is_empty() || d.title.to_lowercase().contains(&f) || d.path.to_lowercase().contains(&f)
    }

    fn related(&self, a: usize, b: usize) -> bool {
        a == b || self.graph.edges.iter().any(|e| (e.from == a && e.to == b) || (e.from == b && e.to == a))
    }
}

pub(super) fn kind_color(k: DocKind) -> Color32 {
    match k {
        DocKind::Spec => pal().spec,
        DocKind::Doc => pal().doc,
        DocKind::Task => pal().task,
    }
}

pub(super) fn kind_icon(k: DocKind) -> &'static str {
    match k {
        DocKind::Spec => icon::CLIPBOARD_TEXT,
        DocKind::Doc => icon::BOOK_OPEN,
        DocKind::Task => icon::CHECK_SQUARE,
    }
}

fn relation(k: EdgeKind) -> &'static str {
    match k {
        EdgeKind::Depends => "declared dependency",
        EdgeKind::Implied => "folder order (requirements → design → tasks)",
        EdgeKind::Link => "linked from the text",
    }
}

/// Shortens `text` with "…" to fit `max_w`.
fn elide(p: &egui::Painter, text: &str, font: &FontId, max_w: f32) -> String {
    let width = |s: &str| p.layout_no_wrap(s.to_string(), font.clone(), pal().text).size().x;
    if width(text) <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let s: String = chars[..mid].iter().collect::<String>() + "…";
        if width(&s) <= max_w { lo = mid } else { hi = mid - 1 }
    }
    chars[..lo].iter().collect::<String>() + "…"
}

impl App {
    /// Scans the repo's docs if not scanned yet or if files may have changed.
    fn ensure_docs(&mut self) {
        let Some(repo) = &self.repo else { return };
        if self.docs.as_ref().is_none_or(|d| d.stale) {
            let graph = docs::scan(repo);
            self.docs = Some(DocsState::new(graph, self.docs.as_ref()));
        }
    }

    pub(super) fn docs_view(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        self.ensure_docs();
        let Some(repo) = self.repo.clone() else { return };
        let Some(st) = self.docs.as_mut() else { return };
        docs_list(ctx, st, acts);
        if let Some(i) = st.selected {
            reader(ctx, st, i, &repo, acts);
        }
        canvas(ctx, st, acts);
    }
}

fn docs_list(ctx: &egui::Context, st: &mut DocsState, acts: &mut Vec<Act>) {
    egui::SidePanel::left("docs_list")
        .resizable(true)
        .default_width(280.0)
        .width_range(200.0..=480.0)
        .frame(egui::Frame::new().fill(pal().bg).inner_margin(Margin::symmetric(10, 10)).stroke(Stroke::new(1.0_f32, pal().border)))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(bold("Specs, docs & tasks").size(14.0).color(pal().text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, icon::ARROWS_CLOCKWISE, false).on_hover_text("Rescan files").clicked() {
                        acts.push(Act::RescanDocs);
                    }
                });
            });
            ui.add_space(6.0);
            ui.add(field(&mut st.filter).hint_text(format!("{}  Filter by title or path", icon::MAGNIFYING_GLASS)).desired_width(f32::INFINITY));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for k in DocKind::ALL {
                    let n = st.graph.docs.iter().filter(|d| d.kind == k).count();
                    let on = !st.hidden.contains(&k);
                    let text = RichText::new(format!("{} {} {n}", kind_icon(k), k.label())).size(12.0).color(if on { kind_color(k) } else { pal().faint });
                    let chip = egui::Button::new(text)
                        .fill(if on { mix(kind_color(k), pal().bg, 0.9) } else { pal().bg })
                        .stroke(Stroke::new(1.0_f32, if on { mix(kind_color(k), pal().bg, 0.6) } else { pal().border }))
                        .corner_radius(0);
                    if ui.add(chip).on_hover_text(if on { "Hide" } else { "Show" }).clicked() {
                        if on {
                            st.hidden.insert(k);
                        } else {
                            st.hidden.remove(&k);
                        }
                    }
                }
            });
            if st.graph.truncated {
                ui.label(RichText::new("Large repository: only the first 2000 files are shown.").size(11.5).color(pal().amber));
            }
            ui.add_space(4.0);
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                for k in DocKind::ALL {
                    if st.hidden.contains(&k) {
                        continue;
                    }
                    let items: Vec<usize> = (0..st.graph.docs.len()).filter(|&i| st.graph.docs[i].kind == k && st.matches(i)).collect();
                    if items.is_empty() {
                        continue;
                    }
                    ui.add_space(6.0);
                    list_title(ui, &format!("{} · {}", k.label().to_uppercase(), items.len()));
                    for i in items {
                        if doc_row(ui, st, i).clicked() {
                            acts.push(Act::SelectDoc(i, true));
                        }
                    }
                }
            });
        });
}

fn doc_row(ui: &mut egui::Ui, st: &DocsState, i: usize) -> Response {
    let d = &st.graph.docs[i];
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    let p = ui.painter();
    let selected = st.selected == Some(i);
    if selected || resp.hovered() {
        p.rect_filled(rect, CornerRadius::ZERO, if selected { pal().file_sel } else { pal().row_hover });
    }
    p.text(pos2(rect.left() + 8.0, rect.top() + 13.0), Align2::LEFT_CENTER, kind_icon(d.kind), FontId::proportional(14.0), kind_color(d.kind));
    let right = match (d.tasks, &d.status) {
        ((done, total), _) if total > 0 => format!("{done}/{total}"),
        (_, Some(s)) => s.clone(),
        _ => String::new(),
    };
    let rw = if right.is_empty() { 0.0 } else { p.layout_no_wrap(right.clone(), FontId::proportional(11.0), pal().faint).size().x + 8.0 };
    if !right.is_empty() {
        p.text(pos2(rect.right() - 6.0, rect.top() + 13.0), Align2::RIGHT_CENTER, &right, FontId::proportional(11.0), pal().muted);
    }
    let font = FontId::proportional(13.0);
    let title = elide(p, &d.title, &font, rect.width() - 36.0 - rw);
    p.text(pos2(rect.left() + 28.0, rect.top() + 13.0), Align2::LEFT_CENTER, title, font, pal().text);
    let small = FontId::proportional(11.0);
    let path = elide(p, &d.path, &small, rect.width() - 36.0);
    p.text(pos2(rect.left() + 28.0, rect.top() + 29.0), Align2::LEFT_CENTER, path, small, pal().faint);
    resp.on_hover_text(&d.path)
}

fn canvas(ctx: &egui::Context, st: &mut DocsState, acts: &mut Vec<Act>) {
    egui::CentralPanel::default().frame(egui::Frame::new().fill(pal().canvas)).show(ctx, |ui| {
        let full = ui.max_rect();
        if st.graph.docs.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(full.height() * 0.32);
                ui.label(RichText::new(icon::TREE_STRUCTURE).size(36.0).color(pal().border_strong));
                ui.add_space(8.0);
                ui.label(bold("No Markdown files in this repository").size(16.0).color(pal().text));
                ui.add_space(4.0);
                for line in [
                    "Specs, docs and tasks are .md files: specs/, docs/, tasks/, .kiro/specs/, ADRs, RFCs…",
                    "Dependencies come from front matter (depends_on, blocked_by), \"Depends on:\" lines and links.",
                ] {
                    ui.label(RichText::new(line).size(12.5).color(pal().muted));
                }
            });
            return;
        }

        if st.canvas.x > 0.0 && st.canvas.y > 0.0 && st.canvas != full.size() {
            let k = full.size() / st.canvas;
            st.scene = Rect::from_center_size(st.scene.center(), st.scene.size() * k);
            // E.g. the reader just opened below: keep the selected doc in view.
            if let Some(i) = st.selected {
                let r = st.node_rect(i);
                if !st.scene.contains_rect(r) {
                    st.scene = Rect::from_center_size(r.center(), st.scene.size());
                }
            }
        }
        st.canvas = full.size();
        if st.fit || !st.scene.is_positive() {
            st.scene = st.fit_rect(full.size());
            st.fit = false;
        }
        let mut scene = st.scene;
        let (mut clicked, mut hover) = (None, None);
        let focus = st.hover.or(st.selected);
        let filtering = !st.filter.trim().is_empty() || !st.hidden.is_empty();
        egui::Scene::new().zoom_range(0.15..=2.0).show(ui, &mut scene, |ui| {
            let p = ui.painter().clone();
            // Edges under the nodes; the focused doc's edges on top.
            let mut edges: Vec<_> = st.graph.edges.iter().collect();
            edges.sort_by_key(|e| focus.is_some_and(|f| e.from == f || e.to == f));
            for e in edges {
                let on = focus.is_some_and(|f| e.from == f || e.to == f);
                let faded = (focus.is_some() && !on) || (filtering && !(st.matches(e.from) && st.matches(e.to)));
                draw_edge(&p, st.node_rect(e.from), st.node_rect(e.to), e.kind, on, faded);
            }
            for i in 0..st.graph.docs.len() {
                let r = st.node_rect(i);
                let resp = ui.interact(r, Id::new(("doc_node", i)), Sense::click());
                if resp.hovered() {
                    hover = Some(i);
                }
                if resp.clicked() {
                    clicked = Some(i);
                }
                let faded = (filtering && !st.matches(i)) || focus.is_some_and(|f| !st.related(f, i));
                draw_node(&p, st, i, r, resp.hovered(), faded);
            }
        });
        st.scene = scene;
        st.hover = hover;
        if let Some(i) = clicked {
            acts.push(Act::SelectDoc(i, false));
        }

        // Legend and "fit" over the canvas.
        let bar = Rect::from_min_size(full.left_top() + vec2(12.0, 10.0), vec2(full.width() - 24.0, 30.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
            ui.horizontal(|ui| {
                egui::Frame::new().fill(pal().bg).stroke(Stroke::new(1.0_f32, pal().border)).corner_radius(0).inner_margin(Margin::symmetric(10, 5)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        for k in DocKind::ALL {
                            ui.label(RichText::new(format!("{} {}", kind_icon(k), k.label())).size(12.0).color(kind_color(k)));
                        }
                        ui.label(RichText::new("·").color(pal().faint));
                        let n = st.graph.edges.len();
                        ui.label(RichText::new(format!("{} files · {n} relations", st.graph.docs.len())).size(12.0).color(pal().muted))
                            .on_hover_text("Solid: declared dependency (front matter, \"Depends on:\" lines)\nDashed: folder order (requirements → design → tasks)\nDotted: link in the text\nArrows point from a dependency to what builds on it.");
                    });
                });
                if ui.add(egui::Button::new(RichText::new(format!("{}  Fit", icon::CORNERS_OUT)).size(12.0)).corner_radius(0)).on_hover_text("Show the whole graph").clicked() {
                    st.fit = true;
                }
            });
        });
    });
}

fn draw_node(p: &egui::Painter, st: &DocsState, i: usize, r: Rect, hovered: bool, faded: bool) {
    let d = &st.graph.docs[i];
    let a = if faded { 0.3 } else { 1.0 };
    let selected = st.selected == Some(i);
    let color = kind_color(d.kind);
    p.rect_filled(r.translate(vec2(0.0, 2.0)), CornerRadius::ZERO, pal().node_shadow.gamma_multiply(a));
    let stroke = if selected {
        Stroke::new(2.0_f32, pal().accent)
    } else {
        Stroke::new(1.0_f32, if hovered { pal().border_strong } else { pal().border }.gamma_multiply(a))
    };
    p.rect(r, CornerRadius::ZERO, pal().bg.gamma_multiply(a.max(0.85)), stroke, StrokeKind::Inside);
    let strip = Rect::from_min_size(r.left_top() + vec2(0.0, 10.0), vec2(3.0, r.height() - 20.0));
    p.rect_filled(strip, CornerRadius::same(2), color.gamma_multiply(a));
    p.text(pos2(r.left() + 18.0, r.top() + 20.0), Align2::CENTER_CENTER, kind_icon(d.kind), FontId::proportional(15.0), color.gamma_multiply(a));
    let title_font = bold_font(13.0);
    let title = elide(p, &d.title, &title_font, r.width() - 44.0);
    p.text(pos2(r.left() + 32.0, r.top() + 20.0), Align2::LEFT_CENTER, title, title_font, pal().text.gamma_multiply(a));

    let small = FontId::proportional(11.0);
    let right = match (d.tasks, &d.status) {
        ((done, total), _) if total > 0 => format!("{done}/{total}"),
        (_, Some(s)) => s.clone(),
        _ => String::new(),
    };
    let rw = if right.is_empty() { 0.0 } else { p.layout_no_wrap(right.clone(), small.clone(), pal().muted).size().x + 10.0 };
    let dir = if d.dir().is_empty() { "/".to_string() } else { d.dir().to_string() };
    let sub = elide(p, &dir, &small, r.width() - 44.0 - rw);
    p.text(pos2(r.left() + 32.0, r.top() + 38.0), Align2::LEFT_CENTER, sub, small.clone(), pal().faint.gamma_multiply(a));
    if !right.is_empty() {
        p.text(pos2(r.right() - 12.0, r.top() + 38.0), Align2::RIGHT_CENTER, right, small, pal().muted.gamma_multiply(a));
    }
    let (done, total) = d.tasks;
    if total > 0 {
        let track = Rect::from_min_size(pos2(r.left() + 32.0, r.bottom() - 9.0), vec2(r.width() - 44.0, 3.0));
        p.rect_filled(track, CornerRadius::same(2), pal().surface_hi.gamma_multiply(a));
        let filled = Rect::from_min_size(track.min, vec2(track.width() * done as f32 / total as f32, 3.0));
        p.rect_filled(filled, CornerRadius::same(2), pal().green.gamma_multiply(a));
    }
}

/// Curve from the dependency (`a`) to the doc that builds on it (`b`), with an arrowhead.
fn draw_edge(p: &egui::Painter, a: Rect, b: Rect, kind: EdgeKind, focused: bool, faded: bool) {
    let (start, c1, c2, end) = if b.left() > a.right() {
        let (s, e) = (a.right_center(), b.left_center());
        let dx = ((e.x - s.x) * 0.5).max(30.0);
        (s, s + vec2(dx, 0.0), e - vec2(dx, 0.0), e)
    } else {
        // Same column or pointing back (a cycle): loop around the left side.
        let (s, e) = (a.left_center(), b.left_center());
        let out = 40.0 + (e.y - s.y).abs() * 0.15;
        (s, s - vec2(out, 0.0), e - vec2(out, 0.0), e)
    };
    let base = match kind {
        EdgeKind::Depends => pal().edge_depends,
        EdgeKind::Implied => pal().edge_implied,
        EdgeKind::Link => pal().edge_link,
    };
    let color = if focused { pal().accent } else if faded { base.gamma_multiply(0.25) } else { base };
    let width = if focused { 2.0 } else { 1.4 };
    let stroke = Stroke::new(width, color);
    let curve = egui::epaint::CubicBezierShape::from_points_stroke([start, c1, c2, end], false, Color32::TRANSPARENT, stroke);
    match kind {
        EdgeKind::Depends => {
            p.add(curve);
        }
        EdgeKind::Implied => p.extend(egui::Shape::dashed_line(&curve.flatten(Some(0.5)), stroke, 6.0, 4.0)),
        EdgeKind::Link => p.extend(egui::Shape::dotted_line(&curve.flatten(Some(0.5)), color, 5.0, width * 0.6)),
    }
    let dir = (end - c2).normalized();
    let dir = if dir.is_finite() && dir != Vec2::ZERO { dir } else { vec2(1.0, 0.0) };
    let perp = vec2(-dir.y, dir.x);
    let tip = end - dir * 1.0;
    p.add(egui::Shape::convex_polygon(vec![tip, tip - dir * 8.0 + perp * 4.0, tip - dir * 8.0 - perp * 4.0], color, Stroke::NONE));
}

fn reader(ctx: &egui::Context, st: &mut DocsState, i: usize, repo: &Path, acts: &mut Vec<Act>) {
    egui::TopBottomPanel::bottom("doc_reader")
        .resizable(true)
        .default_height(400.0)
        .min_height(140.0)
        .frame(egui::Frame::new().fill(pal().bg).stroke(Stroke::new(1.0_f32, pal().border)))
        .show(ctx, |ui| {
            let DocsState { graph, md, .. } = st;
            let d = &graph.docs[i];
            egui::Frame::new().inner_margin(Margin { left: 16, right: 12, top: 10, bottom: 8 }).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(kind_icon(d.kind)).size(17.0).color(kind_color(d.kind)));
                    ui.label(bold(&d.title).size(16.0).color(pal().text));
                    if let Some(s) = &d.status {
                        ui.label(RichText::new(format!(" {s} ")).size(11.5).color(pal().muted).background_color(pal().surface_hi));
                    }
                    let (done, total) = d.tasks;
                    if total > 0 {
                        ui.label(RichText::new(format!("{done}/{total} done")).size(12.0).color(if done == total { pal().green } else { pal().muted }));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, icon::X, false).on_hover_text("Close").clicked() {
                            acts.push(Act::CloseDoc);
                        }
                        if ui.add(egui::Button::new(RichText::new(format!("{}  Open", icon::ARROW_SQUARE_OUT)).size(12.0)).corner_radius(0)).on_hover_text("Open in the default app").clicked() {
                            acts.push(Act::OpenFile(repo.join(&d.path)));
                        }
                        let ask = egui::Button::new(RichText::new(format!("{}  Ask Claude", icon::CHAT_CIRCLE_TEXT)).size(12.0)).corner_radius(0);
                        if ui.add(ask).on_hover_text("Type a question about this file into Claude Code").clicked() {
                            acts.push(Act::Prefill(format!("About {} ({}): ", d.title, d.path)));
                        }
                    });
                });
                ui.label(RichText::new(&d.path).size(12.0).color(pal().faint));
                let chips = |ui: &mut egui::Ui, label: &str, items: Vec<(usize, EdgeKind)>, acts: &mut Vec<Act>| {
                    if items.is_empty() {
                        return;
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                        ui.label(RichText::new(label).size(12.0).color(pal().muted));
                        for (j, kind) in items {
                            let o = &graph.docs[j];
                            let text = RichText::new(format!("{} {}", kind_icon(o.kind), o.title)).size(12.0).color(kind_color(o.kind));
                            let chip = egui::Button::new(text).fill(mix(kind_color(o.kind), pal().bg, 0.92)).stroke(Stroke::NONE).corner_radius(0);
                            if ui.add(chip).on_hover_text(format!("{}\n{}", o.path, relation(kind))).clicked() {
                                acts.push(Act::SelectDoc(j, true));
                            }
                        }
                    });
                };
                ui.add_space(4.0);
                chips(ui, "Depends on", graph.depends_on(i).map(|e| (e.from, e.kind)).collect(), acts);
                chips(ui, "Needed by", graph.needed_by(i).map(|e| (e.to, e.kind)).collect(), acts);
            });
            ui.separator();
            egui::ScrollArea::vertical().id_salt(("doc_scroll", i)).auto_shrink(false).show(ui, |ui| {
                egui::Frame::new().inner_margin(Margin { left: 18, right: 18, top: 4, bottom: 16 }).show(ui, |ui| {
                    ui.set_max_width(860.0);
                    egui_commonmark::CommonMarkViewer::new().show(ui, md, &d.body);
                });
            });

            // Links to other files in the repo open here instead of in the browser.
            let mut local = None;
            ui.ctx().output_mut(|o| {
                o.commands.retain(|c| match c {
                    egui::OutputCommand::OpenUrl(u) if !u.url.contains("://") && !u.url.starts_with("mailto:") => {
                        local = Some(u.url.clone());
                        false
                    }
                    _ => true,
                })
            });
            if let Some(url) = local {
                let target = docs::percent_decode(url.split(['#', '?']).next().unwrap_or(""));
                if !target.is_empty() {
                    let joined = match target.strip_prefix('/') {
                        Some(abs) => abs.to_string(),
                        None => format!("{}/{target}", d.dir()),
                    };
                    let path = docs::normalize(&joined);
                    match graph.find(&path).or_else(|| graph.find(&format!("{path}.md"))) {
                        Some(j) => acts.push(Act::SelectDoc(j, true)),
                        None => acts.push(Act::OpenFile(repo.join(&path))),
                    }
                }
            }
        });
}
