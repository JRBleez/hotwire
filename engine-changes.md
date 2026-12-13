# hotwire-core changes from VODKA

Base: VODKA 0.7.0. Each line is one `engine:` commit. Newest first.

## 0.2.1

- FPS counter laid out as `FPS 30 | FG 120 | ms 33.3 | 1% 29` (label, then number; `|` dividers; FG only with frame
  generation, ms and 1% with `counter_detail`). Numbers, labels and dividers each have their own colour:
  `counter_text`, `counter_labels` (new), `counter_dividers` (new), from one list of 12 colours. Settings renamed
  "FPS counter ..." in F10 -> Picture and the launcher.

## 0.2.0

- **Small F9 counter** (LarpCity's): F9 now goes Off -> small counter -> full panel -> Off. One line (FPS, with frame
  generation the rate shown, then frame time and 1% low), painted with Windows' fonts and blended over the picture
  with a see-through background. Ported from LarpCity (`overlay/painted*`, the overlay's blend pass) into new files
  `crates/larp-gpu/src/overlay/hotwire_counter.rs` + `hotwire_counter/{canvas,small,blend}.rs`.
- Hotwire's own settings for it (F10 -> Picture, settings.ini, the launcher): `counter_x`, `counter_y` (anywhere on
  the screen, 0-100%), `counter_opacity`, `counter_background`, `counter_text`, `counter_size`, `counter_detail`.
- VODKA files touched: `larp-gpu/src/overlay.rs` (module, `shown()`, `record()`: 3 lines), `overlay/perf.rs` (route
  the simple size to the counter: 3 spots), `larp-gpu/Cargo.toml` (`Win32_Graphics_Gdi`), `larp-game/src/settings.rs`
  (`Target::Counter`, `Counter`, 7 table rows, choices, a test), `larp-hle/src/settings.rs` (apply + 4 match arms).

## 0.1.0

- Imported VODKA 0.7.0 unchanged. Shipped as `hotwire-core.exe` (renamed when packaged; the engine finds its
  files and its NVIDIA driver profile from its own path, so the name is safe to change).
