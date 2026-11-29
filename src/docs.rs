//! Spec, documentation and task files in a repository, and how they depend on each other.
//!
//! Every Markdown file git doesn't ignore is a doc. Dependencies come from:
//! - front matter: `depends_on`, `requires`, `blocked_by`, `parent`, … (ids, titles or paths)
//! - lines like `Depends on: [Auth](auth.md), billing` or `**Blocked by:** #12`
//! - Markdown links and `[[wiki links]]` to other docs (weaker "links")
//! - folder conventions (Kiro, Spec Kit): requirements/spec → design/plan → tasks

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

/// Larger files are cut here; they are rare and only slow the reader down.
const MAX_BYTES: usize = 512 * 1024;
const MAX_FILES: usize = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DocKind {
    Spec,
    Doc,
    Task,
}

impl DocKind {
    pub const ALL: [DocKind; 3] = [DocKind::Spec, DocKind::Doc, DocKind::Task];
    pub fn label(self) -> &'static str {
        match self {
            DocKind::Spec => "Specs",
            DocKind::Doc => "Docs",
            DocKind::Task => "Tasks",
        }
    }
}

/// Strongest first; when two docs are related in several ways the strongest wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EdgeKind {
    Depends,
    Implied,
    Link,
}

pub struct Doc {
    /// Repo-relative, `/`-separated.
    pub path: String,
    pub title: String,
    pub kind: DocKind,
    pub status: Option<String>,
    /// Checkboxes: (done, total).
    pub tasks: (usize, usize),
    /// The Markdown without its front matter.
    pub body: String,
}

impl Doc {
    pub fn dir(&self) -> &str {
        self.path.rsplit_once('/').map(|(d, _)| d).unwrap_or("")
    }
}

/// `from` comes first: the dependency, or the doc being linked to; `to` builds on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub kind: EdgeKind,
}

pub struct DocGraph {
    pub docs: Vec<Doc>,
    pub edges: Vec<Edge>,
    /// Grid position per doc: x = column (dependencies to the left), y = row.
    pub pos: Vec<(f32, f32)>,
    /// More Markdown files than MAX_FILES; the rest were skipped.
    pub truncated: bool,
}

impl DocGraph {
    pub fn depends_on(&self, i: usize) -> impl Iterator<Item = &Edge> {
        self.edges.iter().filter(move |e| e.to == i)
    }
    pub fn needed_by(&self, i: usize) -> impl Iterator<Item = &Edge> {
        self.edges.iter().filter(move |e| e.from == i)
    }
    pub fn find(&self, path: &str) -> Option<usize> {
        self.docs.iter().position(|d| d.path == path)
    }
}

/// Markdown files tracked by git or untracked but not ignored.
pub fn scan(repo: &Path) -> DocGraph {
    let list = crate::git::run(repo, &["ls-files", "-z", "--cached", "--others", "--exclude-standard"]).unwrap_or_default();
    let mut paths: Vec<&str> = list.split('\0').filter(|p| is_markdown(p)).collect();
    paths.sort();
    paths.dedup(); // a path can be listed once per merge stage
    let truncated = paths.len() > MAX_FILES;
    let files = paths
        .into_iter()
        .take(MAX_FILES)
        .filter_map(|p| {
            let bytes = std::fs::read(repo.join(p)).ok()?;
            let mut text = String::from_utf8_lossy(&bytes[..bytes.len().min(MAX_BYTES)]).into_owned();
            if bytes.len() > MAX_BYTES {
                text.push_str("\n\n*… (file truncated)*\n");
            }
            Some((p.to_string(), text))
        })
        .collect();
    let mut g = build(files);
    g.truncated = truncated;
    g
}

fn is_markdown(p: &str) -> bool {
    let l = p.to_ascii_lowercase();
    l.ends_with(".md") || l.ends_with(".markdown") || l.ends_with(".mdx")
}

/// Builds the graph from (path, contents) pairs.
pub fn build(files: Vec<(String, String)>) -> DocGraph {
    let mut docs = vec![];
    let mut meta = vec![]; // per doc: front matter
    for (path, text) in files {
        let (fm, body) = front_matter(&text);
        let get = |k: &str| fm.iter().find(|(key, _)| key == k).and_then(|(_, v)| v.first()).cloned();
        let title = get("title").or_else(|| first_heading(body)).unwrap_or_else(|| stem(&path).to_string());
        let kind = get("type").or_else(|| get("kind")).and_then(|t| kind_from_word(&t)).unwrap_or_else(|| kind_from_path(&path));
        let status = get("status").or_else(|| get("state"));
        docs.push(Doc { tasks: checkboxes(body), path, title, kind, status, body: body.to_string() });
        meta.push(fm);
    }

    // Names a doc can be referred to by.
    let mut exact: HashMap<String, usize> = HashMap::new(); // paths and ids: unique
    let mut loose: HashMap<String, Vec<usize>> = HashMap::new(); // stems and titles: only if unambiguous
    for (i, d) in docs.iter().enumerate() {
        exact.insert(d.path.to_lowercase(), i);
        exact.insert(strip_ext(&d.path).to_lowercase(), i);
        for (k, v) in &meta[i] {
            if k == "id" {
                if let Some(id) = v.first() {
                    exact.entry(id.to_lowercase().trim_start_matches('#').to_string()).or_insert(i);
                }
            }
        }
        for name in [stem(&d.path).to_lowercase(), d.title.to_lowercase()] {
            let v = loose.entry(name).or_default();
            if !v.contains(&i) {
                v.push(i);
            }
        }
    }
    let resolve_name = |name: &str| -> Option<usize> {
        let n = name.trim().trim_start_matches('#').trim_start_matches("./").to_lowercase();
        if n.is_empty() {
            return None;
        }
        exact.get(&n).copied().or_else(|| match loose.get(&n).map(|v| v.as_slice()) {
            Some([one]) => Some(*one),
            _ => None,
        })
    };
    // A link target relative to the linking doc (or to the repo root when it starts with /).
    let resolve_link = |from: &Doc, target: &str| -> Option<usize> {
        let joined = match target.strip_prefix('/') {
            Some(abs) => abs.to_string(),
            None if from.dir().is_empty() => target.to_string(),
            None => format!("{}/{target}", from.dir()),
        };
        let norm = normalize(&joined).to_lowercase();
        exact.get(&norm).copied().or_else(|| exact.get(&format!("{norm}.md")).copied())
    };

    let mut found: Vec<Edge> = vec![];
    for (i, d) in docs.iter().enumerate() {
        for (k, values) in &meta[i] {
            let kind = match k.as_str() {
                "depends_on" | "depends" | "dependencies" | "requires" | "blocked_by" | "blockedby" | "after" | "parent" | "implements"
                | "spec" | "specs" => EdgeKind::Depends,
                "related" | "see_also" | "links" => EdgeKind::Link,
                _ => continue,
            };
            for v in values {
                let target = if v.contains('/') || is_markdown(v) { resolve_link(d, v).or_else(|| resolve_name(v)) } else { resolve_name(v) };
                if let Some(t) = target {
                    found.push(Edge { from: t, to: i, kind });
                }
            }
        }
        let mut in_code = false;
        for line in d.body.lines() {
            if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
                in_code = !in_code;
                continue;
            }
            if in_code {
                continue;
            }
            let dep_rest = dependency_line(line);
            let kind = if dep_rest.is_some() { EdgeKind::Depends } else { EdgeKind::Link };
            let mut any_link = false;
            for target in links(line) {
                any_link = true;
                if let Some(t) = resolve_link(d, &target).or_else(|| if dep_rest.is_some() { resolve_name(&target) } else { None }) {
                    found.push(Edge { from: t, to: i, kind });
                }
            }
            for name in wiki_links(line) {
                any_link = true;
                if let Some(t) = resolve_name(&name) {
                    found.push(Edge { from: t, to: i, kind });
                }
            }
            if let (Some(rest), false) = (dep_rest, any_link) {
                for name in rest.split([',', ';']).flat_map(|s| s.split(" and ")) {
                    let name = name.trim().trim_matches(|c: char| "*_`'\"[]().".contains(c));
                    if let Some(t) = resolve_name(name) {
                        found.push(Edge { from: t, to: i, kind: EdgeKind::Depends });
                    }
                }
            }
        }
    }

    // Folder conventions: requirements/spec → design/plan → tasks, within one folder.
    let mut by_dir: BTreeMap<&str, Vec<(u8, usize)>> = BTreeMap::new();
    for (i, d) in docs.iter().enumerate() {
        if let Some(r) = stage(stem(&d.path)) {
            by_dir.entry(d.dir()).or_default().push((r, i));
        }
    }
    for group in by_dir.values() {
        for &(r, i) in group {
            let prev = group.iter().filter(|(pr, _)| *pr < r).map(|(pr, _)| *pr).max();
            for &(pr, j) in group {
                if Some(pr) == prev {
                    found.push(Edge { from: j, to: i, kind: EdgeKind::Implied });
                }
            }
        }
    }

    // One edge per pair, the strongest kind; no self-references.
    let mut best: BTreeMap<(usize, usize), EdgeKind> = BTreeMap::new();
    for e in found.into_iter().filter(|e| e.from != e.to) {
        let k = best.entry((e.from, e.to)).or_insert(e.kind);
        *k = (*k).min(e.kind);
    }
    let edges: Vec<Edge> = best.into_iter().map(|((from, to), kind)| Edge { from, to, kind }).collect();
    let pairs: Vec<(usize, usize)> = edges.iter().map(|e| (e.from, e.to)).collect();
    let pos = layout(docs.len(), &pairs);
    DocGraph { docs, edges, pos, truncated: false }
}

/// Front matter between leading `---` lines: `key: value`, `key: [a, b]` and `- item` lists.
fn front_matter(src: &str) -> (Vec<(String, Vec<String>)>, &str) {
    let s = src.strip_prefix('\u{feff}').unwrap_or(src);
    let Some(after) = s.strip_prefix("---\n").or_else(|| s.strip_prefix("---\r\n")) else { return (vec![], s) };
    let mut off = 0;
    let mut end = None;
    for line in after.split_inclusive('\n') {
        let t = line.trim_end();
        if t == "---" || t == "..." {
            end = Some((off, off + line.len()));
            break;
        }
        off += line.len();
    }
    let Some((fm_end, body_start)) = end else { return (vec![], s) };
    let unquote = |v: &str| v.trim().trim_matches(|c| c == '"' || c == '\'').to_string();
    let mut out: Vec<(String, Vec<String>)> = vec![];
    for line in after[..fm_end].lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if let Some(item) = t.strip_prefix("- ") {
            if line.starts_with([' ', '\t', '-']) {
                if let Some((_, v)) = out.last_mut() {
                    v.push(unquote(item));
                }
            }
            continue;
        }
        if let Some((k, v)) = t.split_once(':') {
            let v = v.trim();
            let values = match v.strip_prefix('[').and_then(|x| x.strip_suffix(']')) {
                Some(list) => list.split(',').map(unquote).filter(|x| !x.is_empty()).collect(),
                None if v.is_empty() => vec![],
                None => vec![unquote(v)],
            };
            out.push((k.trim().to_lowercase(), values));
        }
    }
    (out, &after[body_start..])
}

fn first_heading(body: &str) -> Option<String> {
    let mut best: Option<(usize, String)> = None;
    for line in body.lines() {
        let t = line.trim_start();
        let level = t.chars().take_while(|&c| c == '#').count();
        if (1..=6).contains(&level) && t[level..].starts_with(' ') {
            let text = t[level..].trim().trim_end_matches('#').trim().to_string();
            if level == 1 {
                return Some(text);
            }
            if best.as_ref().is_none_or(|(l, _)| level < *l) {
                best = Some((level, text));
            }
        }
    }
    best.map(|(_, t)| t).filter(|t| !t.is_empty())
}

fn checkboxes(body: &str) -> (usize, usize) {
    let (mut done, mut total) = (0, 0);
    let mut in_code = false;
    for line in body.lines() {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            continue;
        }
        let rest = t
            .strip_prefix("- ")
            .or_else(|| t.strip_prefix("* "))
            .or_else(|| t.strip_prefix("+ "))
            .or_else(|| {
                let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
                (digits > 0).then(|| t[digits..].strip_prefix(". ").or_else(|| t[digits..].strip_prefix(") "))).flatten()
            });
        match rest.map(|r| r.get(..3)) {
            Some(Some("[ ]")) => total += 1,
            Some(Some("[x]" | "[X]")) => {
                total += 1;
                done += 1;
            }
            _ => {}
        }
    }
    (done, total)
}

/// For "Depends on: …" style lines, the text after the colon.
fn dependency_line(line: &str) -> Option<&str> {
    let t = line.trim().trim_start_matches(['-', '*', '+', '>', '_', ' ']);
    let lower = t.to_lowercase();
    for p in ["depends on", "dependencies", "blocked by", "requires", "prerequisites", "prereqs"] {
        if let Some(rest) = lower.strip_prefix(p) {
            let skip = t.len() - rest.len();
            let rest = t[skip..].trim_start_matches(['*', '_', ' ']);
            return rest.strip_prefix(':').map(|r| r.trim_start_matches(['*', '_', ' ']));
        }
    }
    None
}

/// Targets of `[text](target)` links to local files (no URLs, no in-page anchors).
fn links(line: &str) -> Vec<String> {
    let mut out = vec![];
    let mut rest = line;
    while let Some(i) = rest.find("](") {
        rest = &rest[i + 2..];
        let Some(end) = rest.find(')') else { break };
        let inner = rest[..end].trim();
        // <path with spaces> "title"  or  path "title"
        let raw = match inner.strip_prefix('<') {
            Some(r) => r.split('>').next().unwrap_or(""),
            None => inner.split_whitespace().next().unwrap_or(""),
        };
        rest = &rest[end..];
        if raw.is_empty() || raw.starts_with('#') || raw.contains("://") || raw.starts_with("mailto:") {
            continue;
        }
        let path = raw.split(['#', '?']).next().unwrap_or("");
        if !path.is_empty() {
            out.push(percent_decode(path));
        }
    }
    out
}

/// Names in `[[name]]` / `[[name|label]]`.
fn wiki_links(line: &str) -> Vec<String> {
    let mut out = vec![];
    let mut rest = line;
    while let Some(i) = rest.find("[[") {
        rest = &rest[i + 2..];
        let Some(end) = rest.find("]]") else { break };
        let name = rest[..end].split(['|', '#']).next().unwrap_or("").trim();
        if !name.is_empty() {
            out.push(name.to_string());
        }
        rest = &rest[end + 2..];
    }
    out
}

pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(x) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(x);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Resolves `.` and `..` in a `/`-separated path.
pub fn normalize(p: &str) -> String {
    let mut parts: Vec<&str> = vec![];
    for seg in p.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

fn stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.').map(|(s, _)| s).unwrap_or(name)
}

fn strip_ext(path: &str) -> &str {
    match path.rsplit_once('.') {
        Some((s, ext)) if !ext.contains('/') => s,
        _ => path,
    }
}

fn kind_from_word(w: &str) -> Option<DocKind> {
    let w = w.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|x| w.contains(x));
    if has(&["task", "todo", "issue", "ticket", "story", "bug", "chore", "epic"]) {
        Some(DocKind::Task)
    } else if has(&["spec", "rfc", "adr", "design", "requirement", "proposal", "prd", "decision", "plan"]) {
        Some(DocKind::Spec)
    } else if has(&["doc", "guide", "readme", "note", "reference", "manual"]) {
        Some(DocKind::Doc)
    } else {
        None
    }
}

fn kind_from_path(path: &str) -> DocKind {
    let lower = path.to_lowercase();
    let segs: Vec<&str> = lower.split('/').collect();
    let (dirs, file) = segs.split_at(segs.len() - 1);
    let name = stem(file[0]);
    let task_words = ["task", "tasks", "todo", "todos", "backlog", "issues", "issue", "tickets", "ticket", "stories", "checklist"];
    let spec_words = [
        "spec", "specs", "specification", "specifications", "requirements", "design", "plan", "prd", "rfc", "rfcs", "adr", "adrs",
        "decisions", "proposal", "proposals", ".kiro",
    ];
    let name_is = |words: &[&str]| words.contains(&name) || words.iter().any(|w| name.starts_with(&format!("{w}-")) || name.starts_with(&format!("{w}_")));
    if name_is(&task_words) {
        DocKind::Task
    } else if name_is(&spec_words) {
        DocKind::Spec
    } else if dirs.iter().any(|d| task_words.contains(d)) {
        DocKind::Task
    } else if dirs.iter().any(|d| spec_words.contains(d)) {
        DocKind::Spec
    } else {
        DocKind::Doc
    }
}

/// Order of files in a feature folder (Kiro / Spec Kit style).
fn stage(stem: &str) -> Option<u8> {
    match stem.to_lowercase().as_str() {
        "requirements" | "spec" | "prd" | "proposal" | "rfc" => Some(0),
        "design" | "plan" | "architecture" | "research" | "data-model" => Some(1),
        "tasks" | "todo" | "checklist" => Some(2),
        _ => None,
    }
}

/// Layered layout. Each connected group is laid out on its own (dependencies to the
/// left, longest path decides the column, rows ordered to reduce crossings) and the
/// groups are stacked; docs without any relation go in a grid underneath.
pub fn layout(n: usize, edges: &[(usize, usize)]) -> Vec<(f32, f32)> {
    let mut pos = vec![(0.0, 0.0); n];
    let mut adj: Vec<Vec<usize>> = vec![vec![]; n]; // undirected, for components
    let mut succ: Vec<Vec<usize>> = vec![vec![]; n];
    for &(a, b) in edges {
        adj[a].push(b);
        adj[b].push(a);
        succ[a].push(b);
    }

    // Connected components, largest first.
    let mut comp = vec![usize::MAX; n];
    let mut comps: Vec<Vec<usize>> = vec![];
    for s in 0..n {
        if comp[s] != usize::MAX || adj[s].is_empty() {
            continue;
        }
        let id = comps.len();
        let mut stack = vec![s];
        let mut members = vec![];
        comp[s] = id;
        while let Some(v) = stack.pop() {
            members.push(v);
            for &w in &adj[v] {
                if comp[w] == usize::MAX {
                    comp[w] = id;
                    stack.push(w);
                }
            }
        }
        members.sort();
        comps.push(members);
    }
    comps.sort_by_key(|c| std::cmp::Reverse(c.len()));

    let mut top = 0.0f32;
    let mut widest = 0usize;
    for members in &comps {
        // Drop edges that close a cycle (DFS back edges) so columns are well defined.
        let set: HashSet<usize> = members.iter().copied().collect();
        let mut state = HashMap::new(); // 1 = on stack, 2 = done
        let mut forward: Vec<(usize, usize)> = vec![];
        for &s in members {
            if state.contains_key(&s) {
                continue;
            }
            let mut stack = vec![(s, 0usize)];
            state.insert(s, 1);
            while let Some(&mut (v, ref mut k)) = stack.last_mut() {
                if let Some(&w) = succ[v].get(*k) {
                    *k += 1;
                    if !set.contains(&w) {
                        continue;
                    }
                    match state.get(&w) {
                        Some(1) => {} // back edge
                        Some(_) => forward.push((v, w)),
                        None => {
                            forward.push((v, w));
                            state.insert(w, 1);
                            stack.push((w, 0));
                        }
                    }
                } else {
                    state.insert(v, 2);
                    stack.pop();
                }
            }
        }
        // Column = longest path from a source.
        let mut indeg: HashMap<usize, usize> = members.iter().map(|&v| (v, 0)).collect();
        let mut fwd: HashMap<usize, Vec<usize>> = HashMap::new();
        let mut pred: HashMap<usize, Vec<usize>> = HashMap::new();
        for &(a, b) in &forward {
            *indeg.get_mut(&b).unwrap() += 1;
            fwd.entry(a).or_default().push(b);
            pred.entry(b).or_default().push(a);
        }
        let mut col: HashMap<usize, usize> = members.iter().map(|&v| (v, 0)).collect();
        let mut queue: Vec<usize> = members.iter().copied().filter(|v| indeg[v] == 0).collect();
        while let Some(v) = queue.pop() {
            for &w in fwd.get(&v).into_iter().flatten() {
                let c = col[&v] + 1;
                if col[&w] < c {
                    col.insert(w, c);
                }
                let d = indeg.get_mut(&w).unwrap();
                *d -= 1;
                if *d == 0 {
                    queue.push(w);
                }
            }
        }
        let ncols = col.values().max().map_or(1, |m| m + 1);
        widest = widest.max(ncols);
        let mut layers: Vec<Vec<usize>> = vec![vec![]; ncols];
        for &v in members {
            layers[col[&v]].push(v);
        }
        // Barycenter sweeps: order each column by the average row of its neighbours.
        let mut row: HashMap<usize, f32> = HashMap::new();
        let renumber = |layers: &Vec<Vec<usize>>, row: &mut HashMap<usize, f32>| {
            for l in layers {
                for (i, &v) in l.iter().enumerate() {
                    row.insert(v, i as f32);
                }
            }
        };
        renumber(&layers, &mut row);
        for sweep in 0..6 {
            let down = sweep % 2 == 0;
            let order: Vec<usize> = if down { (1..ncols).collect() } else { (0..ncols.saturating_sub(1)).rev().collect() };
            for c in order {
                let nb = if down { &pred } else { &fwd };
                let mut keyed: Vec<(f32, usize)> = layers[c]
                    .iter()
                    .map(|&v| {
                        let ns: Vec<f32> = nb.get(&v).into_iter().flatten().filter_map(|w| row.get(w)).copied().collect();
                        let key = if ns.is_empty() { row[&v] } else { ns.iter().sum::<f32>() / ns.len() as f32 };
                        (key, v)
                    })
                    .collect();
                keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
                layers[c] = keyed.into_iter().map(|(_, v)| v).collect();
                renumber(&layers, &mut row);
            }
        }
        let tallest = layers.iter().map(|l| l.len()).max().unwrap_or(1) as f32;
        for (c, l) in layers.iter().enumerate() {
            let offset = (tallest - l.len() as f32) / 2.0;
            for (i, &v) in l.iter().enumerate() {
                pos[v] = (c as f32, top + offset + i as f32);
            }
        }
        top += tallest + 0.6;
    }

    // Docs with no relations: a grid underneath.
    let alone: Vec<usize> = (0..n).filter(|&v| adj[v].is_empty()).collect();
    if !alone.is_empty() {
        let cols = widest.clamp(4, 6);
        if !comps.is_empty() {
            top += 0.4;
        }
        for (i, &v) in alone.iter().enumerate() {
            pos[v] = ((i % cols) as f32, top + (i / cols) as f32);
        }
    }
    pos
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph(files: &[(&str, &str)]) -> DocGraph {
        build(files.iter().map(|(p, t)| (p.to_string(), t.to_string())).collect())
    }
    fn edge(g: &DocGraph, from: &str, to: &str) -> Option<EdgeKind> {
        let (a, b) = (g.find(from)?, g.find(to)?);
        g.edges.iter().find(|e| e.from == a && e.to == b).map(|e| e.kind)
    }

    #[test]
    fn reads_kind_title_status_and_progress() {
        let g = graph(&[
            ("docs/guide.md", "# User guide\nhello"),
            ("tasks/login.md", "---\ntitle: \"Login form\"\nstatus: in-progress\n---\n- [x] fields\n- [ ] submit\n```\n- [ ] not a task\n```\n"),
            ("notes.md", "---\ntype: RFC\n---\n## Caching\n"),
        ]);
        let d = &g.docs[g.find("docs/guide.md").unwrap()];
        assert_eq!((d.title.as_str(), d.kind), ("User guide", DocKind::Doc));
        let t = &g.docs[g.find("tasks/login.md").unwrap()];
        assert_eq!((t.title.as_str(), t.kind, t.status.as_deref(), t.tasks), ("Login form", DocKind::Task, Some("in-progress"), (1, 2)));
        let n = &g.docs[g.find("notes.md").unwrap()];
        assert_eq!((n.title.as_str(), n.kind), ("Caching", DocKind::Spec));
    }

    #[test]
    fn finds_dependencies_from_front_matter_lines_links_and_folders() {
        let g = graph(&[
            ("specs/auth/requirements.md", "# Auth requirements"),
            ("specs/auth/design.md", "# Auth design"),
            ("specs/auth/tasks.md", "# Auth tasks\n- [ ] do it"),
            ("tasks/billing.md", "---\nid: T-2\ndepends_on:\n  - T-1\n---\n# Billing\nSee [the design](../specs/auth/design.md#flow)."),
            ("tasks/signup.md", "---\nid: T-1\n---\n# Signup\n**Depends on:** Auth requirements"),
            ("tasks/report.md", "# Report\nBlocked by: [[billing]], T-1"),
        ]);
        assert_eq!(edge(&g, "specs/auth/requirements.md", "specs/auth/design.md"), Some(EdgeKind::Implied));
        assert_eq!(edge(&g, "specs/auth/design.md", "specs/auth/tasks.md"), Some(EdgeKind::Implied));
        assert_eq!(edge(&g, "specs/auth/requirements.md", "specs/auth/tasks.md"), None, "only the nearest stage");
        assert_eq!(edge(&g, "tasks/signup.md", "tasks/billing.md"), Some(EdgeKind::Depends), "front matter id");
        assert_eq!(edge(&g, "specs/auth/design.md", "tasks/billing.md"), Some(EdgeKind::Link), "relative link with anchor");
        assert_eq!(edge(&g, "specs/auth/requirements.md", "tasks/signup.md"), Some(EdgeKind::Depends), "dependency line by title");
        assert_eq!(edge(&g, "tasks/billing.md", "tasks/report.md"), Some(EdgeKind::Depends), "wiki link on a dependency line");
        assert_eq!(edge(&g, "tasks/signup.md", "tasks/report.md"), None, "plain names are ignored once the line has links");
        // Ambiguous stems ("tasks") don't resolve by name.
        assert!(graph(&[("a/tasks.md", ""), ("b/tasks.md", ""), ("c.md", "Depends on: tasks")]).edges.is_empty());
    }

    #[test]
    fn layout_puts_dependencies_left_and_survives_cycles() {
        // 0 -> 1 -> 2, 0 -> 2, 3 <-> 4 (cycle), 5 alone
        let pos = layout(6, &[(0, 1), (1, 2), (0, 2), (3, 4), (4, 3)]);
        assert!(pos[0].0 < pos[1].0 && pos[1].0 < pos[2].0);
        assert_ne!(pos[3].0, pos[4].0);
        let bottom = pos[..5].iter().map(|p| p.1).fold(0.0, f32::max);
        assert!(pos[5].1 > bottom, "unrelated docs go underneath");
    }

    #[test]
    fn scans_markdown_git_does_not_ignore() {
        let dir = std::env::temp_dir().join(format!("kestrel-docs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".kiro/specs/login")).unwrap();
        std::fs::create_dir_all(dir.join("target")).unwrap();
        let write = |p: &str, t: &str| std::fs::write(dir.join(p), t).unwrap();
        write(".gitignore", "target/\n");
        write(".kiro/specs/login/requirements.md", "# Login requirements");
        write(".kiro/specs/login/tasks.md", "# Login tasks\n- [x] a\n- [ ] b");
        write("target/ignored.md", "# ignored");
        write("main.rs", "fn main() {}");
        let git = std::process::Command::new("git").arg("init").arg("-q").arg(&dir).status().unwrap();
        assert!(git.success());
        let g = scan(&dir);
        let paths: Vec<&str> = g.docs.iter().map(|d| d.path.as_str()).collect();
        assert_eq!(paths, [".kiro/specs/login/requirements.md", ".kiro/specs/login/tasks.md"]);
        assert_eq!(g.docs[1].kind, DocKind::Task);
        assert_eq!(g.edges, [Edge { from: 0, to: 1, kind: EdgeKind::Implied }]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn helpers() {
        assert_eq!(normalize("a/b/../c/./d.md"), "a/c/d.md");
        assert_eq!(percent_decode("my%20doc.md"), "my doc.md");
        assert_eq!(links("[a](x.md) [b](https://e.com) [c](#top) [d](<y z.md> \"t\")"), vec!["x.md", "y z.md"]);
        assert_eq!(dependency_line("- **Depends on:** a, b"), Some("a, b"));
        assert_eq!(dependency_line("Requirements are listed below"), None);
    }
}
