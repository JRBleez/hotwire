# hotwire-core (Hotwire's engine)

`engine/` is Hotwire's own build of **VODKA** by skuza ([git.gtahub.st mirror](https://git.gtahub.st/github/git.vodka.build--skuza--vodka),
GPL-3.0-or-later), with chosen features from **LarpCity** ([github.com/larpcity/larp](https://github.com/larpcity/larp),
GPL-3.0-or-later) ported in. Both come from the same larp / VIctory code. All credit for the engine goes to
them and their contributors (see [CREDITS.md](CREDITS.md)).

- Base: VODKA **0.9.2** (`git-subtree-split: 330ec3044bb28214297d22537148ecd81efd78fd`).
- Merged on top: the engine fixes of **VODKA Continued 1.1.5** (`c978c885`), from
  [git.gtahub.st/ClemEsBot1/vodka-continued](https://git.gtahub.st/ClemEsBot1/vodka-continued). Taken: `crates/`,
  `apps/`, `shaders/`, `patches/`. Kept as Hotwire's: the F9 / F10 drawing (`larp-overlay`), the F10 menu
  (`larp-hle/src/settings/menu`) and all keyboard, mouse and controller input (`gameinput`, `mouselook`,
  `native_actions`). Left out: its second renderer (`native/`), its launcher and its multiplayer page.
- The launcher compiles the engine's own settings table (`engine/crates/larp-game/src/settings.rs`), so its Game
  settings page always matches what hotwire-core reads.
- Our version: [`hotwire-core.version`](hotwire-core.version). What we changed: [`engine-changes.md`](engine-changes.md).
- The package ships the engine as `engine\hotwire-core.exe` beside `Hotwire.exe`, with its shaders,
  runtime downloader, licenses and `BUILD.txt` (`hotwire-core <version> (VODKA <base>) <commit>`).

## Rules for changes

1. **Keep VODKA's files as close to upstream as we can.** Every Hotwire change is its own small commit with a
   message starting `engine:`, listed in `engine-changes.md`. New code goes in new files where possible
   (a new module, wired in with a few lines) so VODKA updates merge cleanly.
2. One feature at a time. Each one is tested in game before the next starts.
3. VODKA's own files that we don't use (`engine/launcher/`, `engine/.github/`, `engine/linux/`) stay in
   place, untouched, so merges don't conflict over deleted files. GitHub ignores workflows outside the
   root `.github/`.
4. Credits and GPL notices stay as they are.

## Updating to a new VODKA release

```bash
git fetch https://git.gtahub.st/github/git.vodka.build--skuza--vodka.git main
git subtree merge --prefix=engine FETCH_HEAD --squash -m "engine: merge VODKA v0.9.2"
```

Fix any conflicts in our changed files, update the base version above, run the CI build, then test in game.

## Building on Windows

Needs Rust (the version in `engine/rust-toolchain.toml` installs itself through rustup), Visual Studio
Build Tools (C++ x64 + Windows SDK), and DXC (found in the Windows SDK, the Vulkan SDK, `DXC`, or PATH).

```powershell
cd engine
$env:RUSTFLAGS = '-C target-cpu=x86-64-v3'
cargo build --release --locked -p larp --target x86_64-pc-windows-msvc
cd ..
.\tools\package-engine.ps1 -Out out\engine
```

CI does the same on every push (`.github/workflows/build.yml`, job `engine`) and packages it with the launcher.
