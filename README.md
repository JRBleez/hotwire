# Hotwire

An easy, controller-friendly Windows launcher for playing your own copy of the Xbox Series
version of GTA VI on PC, through the community compatibility layers **LarpCity** and **VODKA**.

> Hotwire is unofficial and not affiliated with Rockstar Games, Take-Two Interactive, LarpCity or VODKA.
> It contains no game files, code or assets. Bring your own legally owned copy. Story mode only.

**Hotwire runs on other people's work.** See [CREDITS.md](CREDITS.md). The same credits open the first time Hotwire starts.

## What it does (v0.1, in progress)

- Starts the game on **LarpCity** or **VODKA**: one launcher, both engines.
- Clean look by default, with optional themes (including *Neon Coast*).
- First-start credits screen for every project and contributor it builds on.

### Planned

- Layout like our LarpCity Launcher: Play, Game settings, Controls, Saves, Mods & DLLs, Updates, Tools.
- A tooltip on every option, full controller navigation, a game-like feel.
- Download, update and roll back LarpCity and VODKA in one click from their official GitHub releases (checksum-verified). LarpCity gets the right NVIDIA / AMD / Intel Arc build automatically; saves, settings and mods are never replaced. Streamline / DLSS / FSR / XeSS downloads too.
- One-click Kerosene mod menu install and updates (official release, checksum-verified), drag-and-drop `.asi` add-ons with on/off switches, save import and backup between launchers.
- LarpCity-style keyboard and mouse with live controller / keyboard button prompts.
- A customizable F9 FPS counter: position, opacity, size, colours.

## Building

Hotwire is a [Tauri 2](https://tauri.app) app in `launcher/` (Rust backend, TypeScript UI).

```powershell
cd launcher
npm ci
npx tauri build --no-bundle   # -> launcher\src-tauri\target\release\hotwire.exe
```

Every push builds on GitHub Actions. Tags like `v0.1.0` publish a release with `Hotwire-windows-x64.zip`.

## License

GPL-3.0-or-later, like the projects it is built on ([LICENSE](LICENSE)). The launcher in `launcher/` started
as VODKA's launcher by skuza (GPL-3.0-or-later). Its history is credited in [CREDITS.md](CREDITS.md).
Every release is published together with its complete source.
