# chuhui

a small Wayland UI toolkit in Rust that renders on the CPU. it draws layer shell surfaces, windows and popups with no Qt, GTK or GPU stack.

I wrote it inside [chuhshell](https://github.com/chuh420/chuhshell), my desktop shell, and moved it out when my music player needed the same code. both run on it every day.

## status

chuhui is at 0.1.0 and has two users, both mine. I change the API when one of them needs it, so pin a commit. it is not on crates.io.

I use it on Hyprland at output scale 1. surfaces have no fractional scale support.

## features

- **surfaces**: layer shell surfaces, xdg windows and popups, subsurfaces, keyboard modes, input regions, idle inhibit.
- **buffers**: up to three shm buffers per surface with per-buffer damage, so a frame copies only the regions that changed.
- **input**: pointer, wheel, keyboard with xkb and key repeat, cursor shapes, hover and press tracking for areas tied to nodes.
- **tree**: nodes with position, scale, rotation, opacity and clipping. the tree collects damage from what you change.
- **painting**: rectangles with borders and shadows, arcs, paths, polygons, svg and raster images through tiny-skia.
- **text**: shaping, fallback fonts, wrapping, ellipsis and rich spans through cosmic-text, plus a single-line text field.
- **animation**: tweens with Qt and Material 3 curves, springs, sequences and wheel flicks.
- **widgets**: label, chip, slider, sparkline, tooltip, ripple and a text swap.
- **look**: one process-wide setting for corners, shadows, motion, antialiasing and a pixel text grid. it restyles an app without touching its layout code.
- **glitch**: an effect over a finished frame with shifted bands, RGB split, scanlines, noise and a CRT collapse.
- **capture**: a frame of an output through wlr-screencopy, when the compositor offers it.

## crates

| package | role |
| --- | --- |
| `chuhui-platform` | the Wayland connection: outputs, surfaces, buffers, damage, input, capture |
| `chuhui` | the node tree, layout helpers, painting, text, images, animation, input dispatch and widgets |

`chuhui` depends on `chuhui-platform`. the platform crate knows nothing about nodes or widgets, so you can use it alone and draw your own pixels.

## use

you need Rust 1.99 or newer and libxkbcommon.

```toml
[dependencies]
platform = { package = "chuhui-platform", git = "https://github.com/chuh420/chuhui", rev = "COMMIT" }
ui = { package = "chuhui", git = "https://github.com/chuh420/chuhui", rev = "COMMIT" }
calloop = "0.14"
```

you own the event loop. chuhui hands you a calloop source and a list of events, and you decide when to draw:

```rust
let (platform, source) = Platform::connect()?;
event_loop.handle().insert_source(source, |_, queue, app: &mut App| {
    queue.dispatch_pending(&mut app.platform)
})?;
let mut app = App::new(platform);
while app.running {
    for event in app.platform.take_events() {
        app.handle(event);
    }
    app.draw();
    event_loop.dispatch(None, &mut app)?;
}
```

drawing a frame takes three steps: collect the damage, render it, present it.

```rust
let damage = tree.collect_damage();
if !damage.is_empty() {
    canvas.render(&mut tree, &mut engine, &damage);
    platform.present(window, canvas.data(), &damage, false);
}
```

the last argument of `present` asks for a frame callback. pass `true` while something animates and handle `Event::Frame`; pass `false` otherwise and the process sleeps until the next event.

[counter.rs](crates/ui/examples/counter.rs) is a complete window with a button:

```sh
cargo run --example counter
```

### look

`set_look` changes how the same tree is painted. this turns rounded, springy widgets into hard-edged ones:

```rust
ui::set_look(ui::Look {
    corners: 0.0,
    corner_floor: 0.0,
    shadow: ui::ShadowStyle::None,
    ripple: false,
    motion: ui::Motion {
        overshoot: false,
        cascade: false,
        ..ui::Motion::default()
    },
    ..ui::Look::default()
});
```

`Look::default()` leaves your radii, shadows and curves as you wrote them. chuhshell builds its three styles on this.

### glitch

`Canvas::glitched` returns a distorted copy of the last render and leaves the canvas clean. pass a new seed to get a new pattern, present the copy with full damage, and present the canvas once more when the effect ends.

```rust
let glitch = ui::Glitch { seed: 7, amount: 0.6, split: 4.0, scan: true, ..ui::Glitch::default() };
platform.present(window, canvas.glitched(&glitch), &full, true);
```

## development

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

GitHub Actions runs the same three commands in an Arch container on every push and pull request.

to try a toolkit change in an app before you push it, point the app at your checkout for one command:

```sh
cargo build \
  --config 'patch."https://github.com/chuh420/chuhui".chuhui.path="../chuhui/crates/ui"' \
  --config 'patch."https://github.com/chuh420/chuhui".chuhui-platform.path="../chuhui/crates/platform"'
```

cargo rewrites the app's `Cargo.lock` during such a build. restore it before you commit.

## license

licensed under either of [Apache License 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
