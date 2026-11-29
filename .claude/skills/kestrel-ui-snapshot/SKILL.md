---
name: kestrel-ui-snapshot
description: Render a Kestrel view (History, Docs, with a chosen repo and selection) off-screen to a PNG with egui_kittest and wgpu, so UI changes can be looked at when screenshots of the running app are unavailable. Temporary - the dependency and test are removed afterwards. Use after changing layout, drawing, colors or panels.
---

# Look at the UI without screenshots

Screen capture often fails in this environment ("could not create image from display"). Instead,
render the real `App` in a headless egui harness on the GPU and read the PNG.

Nothing here is committed: the dev-dependency would slow every CI build and needs a GPU.

## 1. Back up the manifest and add the harness

```sh
SCRATCH=<a scratch directory>
cp Cargo.toml Cargo.lock "$SCRATCH"/
cargo add --dev egui_kittest@<egui version, e.g. 0.31.1> --features wgpu,snapshot,eframe
```

The `egui_kittest` version must match `egui`/`eframe` in `Cargo.toml`.

## 2. Add a temporary test at the end of `src/app/mod.rs`

```rust
// TEMPORARY: renders the app to a PNG for a visual check. Not committed.
#[cfg(test)]
mod render_check {
    use super::*;

    #[test]
    #[ignore]
    fn render_view() {
        let repo = std::env::var("KESTREL_SAMPLE").unwrap();
        let out = std::env::var("KESTREL_OUT").unwrap();
        let mut h = egui_kittest::Harness::builder()
            .with_size(vec2(1440.0, 900.0))
            .with_pixels_per_point(1.0)
            .wgpu()
            .build_eframe(|cc| App::new(cc));
        h.state_mut().open(Path::new(&repo));
        h.state_mut().view = View::Docs; // or View::History
        if std::env::var("KESTREL_NOCHAT").is_ok() {
            h.state_mut().chat_open = false;
        }
        h.run_steps(3);
        // Optional: select something, e.g. a doc by path
        if let Ok(p) = std::env::var("KESTREL_SELECT") {
            let st = h.state_mut().docs.as_mut().unwrap();
            st.selected = st.graph.find(&p);
        }
        h.run_steps(4); // let panels settle (several frames)
        h.render().unwrap().save(out).unwrap();
    }
}
```

Use `run_steps(n)`, not `run()`: `run()` waits until nothing requests a repaint, and spinners keep
requesting it.

## 3. Render and look

```sh
KESTREL_SAMPLE=/path/to/repo KESTREL_OUT=$SCRATCH/shot.png cargo test render_view -- --ignored
```

Then open `shot.png` with the Read tool. Render the same view in several states (panels open/closed,
something selected, empty repo) and check sizes, clipping, contrast and alignment. Iterate on the code
and re-render.

For the Docs view, a small sample repo with Kiro-style folders, Spec Kit folders, ADRs and tasks using
front matter ids and "Depends on:" lines exercises everything.

Known artifacts: a red toast "render_view is not a git repository" (the app treats the test runner's
argument as a path to open) and a "Personal" profile. They come from the test harness, not the app.

## 4. Remove everything

```sh
cp "$SCRATCH"/Cargo.toml "$SCRATCH"/Cargo.lock .
```

Delete the `render_check` module, then confirm
`grep -n "kittest\|render_check" Cargo.toml src/app/mod.rs` prints nothing and
`cargo clippy --locked --all-targets -- -D warnings` passes.
