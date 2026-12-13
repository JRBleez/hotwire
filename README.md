# Hotwire

An easy, controller-friendly Windows launcher for playing your own copy of the Xbox Series
version of GTA VI on PC. It ships with its own engine, **hotwire-core** (built from **VODKA**, with
features from **LarpCity** ported in; see [ENGINE.md](ENGINE.md)), and keeps plain VODKA as a backup.

> Hotwire is unofficial and not affiliated with Rockstar Games, Take-Two Interactive, LarpCity or VODKA.
> It contains no game files, code or assets. Bring your own legally owned copy. Story mode only.

**Hotwire runs on other people's work.** See [CREDITS.md](CREDITS.md). The same credits open the first time Hotwire starts.

## What it does (v0.5, in progress)

- Plays on **Hotwire's own engine** (`engine\hotwire-core.exe`, shipped in the same zip), with plain **VODKA** as a
  backup you can download, update and roll back from its official releases (checksum-verified).
- Pages: Play, Game settings, Controls, Saves, Mods & DLLs, Updates, Tools, with tooltips and full controller navigation.
- Streamline / DLSS / FSR / XeSS downloads, one-click Kerosene mod menu install and updates, drag-and-drop `.asi`
  add-ons, save import and backup (including from LarpCity and other launchers).
- Clean look by default, with optional themes (including *Neon Coast*), and a first-start credits screen.

### Planned (engine features, one at a time)

- LarpCity's keyboard and mouse model in Hotwire's engine, keeping VODKA's live controller / keyboard button prompts.
- A customizable F9 FPS counter: position, opacity, size, colours (in the launcher and the in-game F10 menu).
- Built-in Hotwire updates.

## Building

The engine is in `engine/` (how to build it and merge new VODKA releases: [ENGINE.md](ENGINE.md)).
The launcher is a [Tauri 2](https://tauri.app) app in `launcher/` (Rust backend, TypeScript UI).

```powershell
cd launcher
npm ci
npx tauri build --no-bundle   # -> launcher\src-tauri\target\release\hotwire.exe
```

Every push builds both on GitHub Actions into one `Hotwire-windows-x64.zip` (`Hotwire.exe` plus `engine\hotwire-core.exe`). Tags like `v0.5.0` publish a release.

## License

GPL-3.0-or-later, like the projects it is built on ([LICENSE](LICENSE)). The launcher in `launcher/` started
as VODKA's launcher by skuza (GPL-3.0-or-later). Its history is credited in [CREDITS.md](CREDITS.md).
Every release is published together with its complete source.
