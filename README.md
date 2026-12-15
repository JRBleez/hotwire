# Hotwire

An easy, controller-friendly Windows launcher for playing your own copy of the Xbox Series
version of GTA VI on PC. It ships with its own engine, **hotwire-core** (built from **VODKA**, with
features from **LarpCity** ported in; see [ENGINE.md](ENGINE.md)), and keeps plain VODKA as a backup.

> Hotwire is unofficial and not affiliated with Rockstar Games, Take-Two Interactive, LarpCity or VODKA.
> It contains no game files, code or assets. Bring your own legally owned copy. Story mode only.

**Hotwire runs on other people's work.** See [CREDITS.md](CREDITS.md). The same credits open the first time Hotwire starts.

## Get started

1. Download `Hotwire-windows-x64.zip` from [Releases](../../releases/latest) and check it against `SHA256SUMS.txt`
   if you like (`Get-FileHash Hotwire-windows-x64.zip`).
2. Extract it anywhere (not inside the game folder) and run `Hotwire.exe`. Windows SmartScreen may warn about an
   unsigned app: **More info → Run anyway**.
3. On the **Play** page, point Hotwire at your own dump of the game (the folder with `game_scarlett_master.exe`).
4. Open **Tools** and look at **PC check**: fix anything it flags (each item has its own button).
5. Press **Play**. The first start prepares shaders and takes several minutes; later starts are quick.

**Needs:** Windows 10 or 11 (64-bit), a CPU with AVX2, and a Direct3D 12 GPU with Shader Model 6.6 and a current
driver (hardware ray tracing needs DXR). NVIDIA cards get the most testing. 16 GB of RAM and an 8 GB card or better
are recommended.

**Known issues:** the first start is slow while shaders build; some pop-up tips keep keyboard icons while you use a
controller; ultrawide screens can show small HUD offsets. If the game crashes, Hotwire saves a crash report: attach
its zip to a [GitHub issue](../../issues).

## What it does (v0.8)

- **Updates itself**: Updates shows new Hotwire releases (and checks at start if you like). One click downloads
  the release, checks it against its `SHA256SUMS.txt`, replaces Hotwire and its engine in the same folder and
  starts again. Settings, saves, your key file, mods and the Steam entry stay as they are.

- Plays on **Hotwire's own engine** (`engine\hotwire-core.exe`, shipped in the same zip, on VODKA 0.7.3), with
  plain **VODKA** as a backup you can download, update and roll back from its official releases (checksum-verified).
- Pages: Play, Game settings, Controls, Saves, Mods & DLLs, Updates, Tools, with tooltips and full controller navigation.
- Streamline / DLSS / FSR / XeSS downloads, one-click Kerosene mod menu install and updates, drag-and-drop `.asi`
  add-ons, save import and backup (including from LarpCity and other launchers).
- An FPS counter on F9 (`FPS 30 | FG 120 | ms 33.3 | 1% 29`) you can drag anywhere on the screen, with its own
  colours for numbers, labels, dividers and background, opacity and size (launcher and in-game F10 menu).
- **Separate keys for each situation**: on foot, driving, flying, menus & map and everywhere each get their own
  binds (walk forward and gas can be different keys), LarpCity's natural PC feel by default, any key or mouse button
  (F13-F24 for extra mouse buttons). The Controls page shows your keyboard and mouse for each situation.
- A mouse that feels native: no cursor in gameplay; on the map, drag to move, scroll to zoom, right-drag to turn and
  point at the side list to pick from it; Hotwire's own pointer in menus in your menu colour, hidden while you use
  the controller. Launcher settings apply while the game runs.
- Live controller / keyboard button prompts, a pink in-game menu (or a colour you pick), Kerosene with its extra
  hotkeys (clean screen, Ghost Observer, noclip, first person) left unbound until you set them.
- Clean look by default, with optional themes (including *Neon Coast*), and a first-start credits screen.
- **Crash catcher**: when the game crashes, a window says what happened and what to try, and a crash report is
  saved (summary, the session's crash log, launcher log, settings, key file and a crash dump; your Windows user
  name hidden) as a folder and a zip. Tools shows crashes per hour of play over the last 30 days.
- **Add to Steam** in one click (Play page): a non-Steam game entry with Hotwire's own artwork (capsule, wide,
  hero and logo), so it's in your library on this PC and on a Steam Deck through Remote Play. Steam can open the
  launcher or start the game straight away with your saved settings. It always starts the newest Hotwire you've
  opened, and the entry is repointed if the folder it used is gone. Artwork source: `tools/steam-art.py`.

### Planned (one at a time)

- Separate keys in the in-game F10 menu too.
- A built-in benchmark (the prologue and downtown Vice City) and auto-tuning for your PC.

## Building

The engine is in `engine/` (how to build it and merge new VODKA releases: [ENGINE.md](ENGINE.md)).
The launcher is a [Tauri 2](https://tauri.app) app in `launcher/` (Rust backend, TypeScript UI).

```powershell
cd launcher
npm ci
npx tauri build --no-bundle   # -> launcher\src-tauri\target\release\hotwire.exe
```

Every push builds both on GitHub Actions into one `Hotwire-windows-x64.zip` (`Hotwire.exe` plus `engine\hotwire-core.exe`). Tags like `v0.8.0` publish a release with the zip and its `SHA256SUMS.txt`.

## License

GPL-3.0-or-later, like the projects it is built on ([LICENSE](LICENSE)). The launcher in `launcher/` started
as VODKA's launcher by skuza (GPL-3.0-or-later). Its history is credited in [CREDITS.md](CREDITS.md).
Every release is published together with its complete source.
