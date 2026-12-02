# chuhui

A small Wayland UI toolkit that renders on the CPU. It started inside [chuhshell](https://github.com/chuh420/chuhshell) and now serves chuhshell and chuhtune.

- `chuhui-platform`: Wayland connection, layer shell surfaces, xdg windows and popups, subsurfaces, shm buffers with damage tracking, pointer, keyboard, cursor shapes, idle inhibit.
- `chuhui`: node tree, layout helpers, painting with tiny-skia, text with cosmic-text, svg and raster images, animation, input dispatch, text fields and a few widgets.

There is no GPU stack, no GTK and no Qt. The caller drives everything from a calloop event loop and redraws only damaged regions.

## use

```toml
[dependencies]
platform = { package = "chuhui-platform", git = "https://github.com/chuh420/chuhui" }
ui = { package = "chuhui", git = "https://github.com/chuh420/chuhui" }
```

## license

MIT or Apache-2.0, at your option.
