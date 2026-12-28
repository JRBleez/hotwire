<p align="center">
  <img src="docs/images/banner.jpg" alt="Hotwire" width="100%">
</p>

<p align="center">
  <b>GTA VI on PC, the easy way.</b><br>
  An easy, controller-friendly launcher with its own engine for playing <b>your own copy</b> of the Xbox Series version on Windows.
</p>

<p align="center">
  <a href="../../releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/JRBleez/hotwire?style=for-the-badge&color=e5383b&label=download"></a>
  <a href="../../releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/JRBleez/hotwire/Hotwire-windows-x64.zip?style=for-the-badge&color=2f6bff&label=downloads&displayAssetName=false"></a>
  <a href="LICENSE"><img alt="License" src="https://img.shields.io/badge/license-GPL--3.0-333?style=for-the-badge"></a>
</p>

<p align="center">
  <img src="docs/images/play.png" alt="Hotwire's Play page" width="92%">
</p>

> Hotwire is unofficial and not affiliated with Rockstar Games or Take-Two Interactive. It contains no game files,
> code or assets: bring your own legally owned copy. Story mode only.

## Highlights

**Plays like a PC game**

- **Keys for every situation.** On foot, driving, flying, swimming, the parachute, menus, shops and the weapon wheel
  each have their own binds, so W can walk and Up can be the gas.
- **A key editor that warns you.** Two slots an action, search, and any key, mouse button or wheel. If a key is already
  taken, choose to swap, take it or keep both, and Hotwire points out binds that get in each other's way.
- **Layouts to start from.** Hotwire's own, GTA V Classic, GTA V / FiveM, and one that uses every button on a G502.
  Your own keys are saved before any layout replaces them.
- **A native mouse.** Point and click in the pause menu, Settings, the map and shops. The pointer never appears while
  you play with a controller.
- **The right button prompts** for whatever you're holding. On a keyboard they name your own keys, and change when you do.

**Looks right, runs right**

- **Picture levels.** Console, Sharp or Pro, switchable while you play from the F10 menu.
- **Settings that fit your PC.** Hotwire reads your graphics card, memory and screen, and applies what fits in one click.
- **DLSS, FSR and XeSS**, with frame generation, and frame rate limits up to 240.
- **Its own engine**, hotwire-core, which ships with the launcher and updates with it.

**Easy to live with**

- **Easy and Advanced modes.** Easy shows only what you need to play. Advanced has every setting and tool.
- **Saves you can see.** Every save's mission, date and completion, with snapshots you can restore.
- **Updates itself.** One click downloads a release, checks it and installs it. You can go back to an older one too.
- **Crash catcher.** It says what happened and what to try, and saves a report you can send.
- **Everything else:** changes that apply while you play, Add to Steam, Discord status, the Kerosene mod menu,
  drag-and-drop mods, an FPS counter, themes and full controller navigation.

## Screenshots

Hotwire's own pages and in-game menu, shown with sample data.

<table>
  <tr>
    <td><img src="docs/images/controls.png" alt="Controls: a key editor for every situation"></td>
    <td><img src="docs/images/game-settings.png" alt="Game settings"></td>
  </tr>
  <tr>
    <td align="center">Controls: a key editor for every situation</td>
    <td align="center">Game settings with quick presets</td>
  </tr>
  <tr>
    <td><img src="docs/images/mods.png" alt="Mods and DLLs"></td>
    <td><img src="docs/images/updates.png" alt="Updates"></td>
  </tr>
  <tr>
    <td align="center">Upscalers, frame generation and mods</td>
    <td align="center">Updates</td>
  </tr>
  <tr>
    <td><img src="docs/images/tools.png" alt="Tools: PC check and screens"></td>
    <td><img src="docs/images/f10-menu.png" alt="The F10 menu"></td>
  </tr>
  <tr>
    <td align="center">PC check and screens</td>
    <td align="center">The in-game menu (F10)</td>
  </tr>
</table>

## Get started

1. Download `Hotwire-windows-x64.zip` from [Releases](../../releases/latest). You can check it against
   `SHA256SUMS.txt` with `Get-FileHash Hotwire-windows-x64.zip`.
2. Extract it anywhere outside the game folder and run `Hotwire.exe`. If Windows SmartScreen warns about an unsigned
   app, choose **More info → Run anyway**.
3. On **Play**, point Hotwire at your own dump of the game (the folder with `game_scarlett_master.exe`).
4. Press **Scan my PC** under Recommended settings, then **Apply recommended**. Played on another launcher?
   **Saves → Import** brings your story saves over.
5. Press **Play**. The first start prepares shaders and takes several minutes; later starts are quick.

**Needs:** Windows 10 or 11 (64-bit), a CPU with AVX2, and a Direct3D 12 GPU with Shader Model 6.6 and a current
driver (ray tracing needs DXR). NVIDIA cards get the most testing. 16 GB of RAM and an 8 GB graphics card or better
are recommended.

**Known issues**

- The first start is slow while shaders build. Once in a while the first start after an update crashes: start it again.
- Sliders in the game's Settings don't take the mouse yet. Use the keys or the scroll wheel.
- Swimming, the parachute and rental scooters don't have keys of their own yet.
- Some pop-up tips keep keyboard icons while you use a controller, and some shop prompts show the wrong key.
- Ultrawide screens can show small HUD offsets.

## Help finish the controls

GTA VI switches between dozens of control situations, and Hotwire is still learning the rare ones. It asks once whether
you want to help. If you say yes, it sends the situations your game used that Hotwire hadn't sent from your PC before:
control codes, button prompts that had no key to show, where you were (such as "driving, radio wheel open"), your
Hotwire version and a random ID. It never sends names, files or folders, and Hotwire's server doesn't store your IP
address. You can change your answer in **Tools → Controls atlas**. Once every situation is covered, this will be removed
or switched off by default.

## FAQ

**NVIDIA Instant Replay or Record turns itself off in the game.** The NVIDIA app doesn't recognise Hotwire as a
game, so it can only record it through desktop capture. In the game, press **Alt+Z**, open **Instant Replay →
Configure video capture** (the gear), turn **Desktop capture** on, then turn Instant Replay on again. With desktop
capture on, protected video playing on the same PC (a streaming site in your browser, a Discord stream) can still
switch recording off, so close it while you record. OBS with Game Capture, or Windows' own recorder (**Win+Alt+R**),
also work.

**How do I set up my G502 for the GTA V Classic + G502 layout?** Out of the box only its two side buttons reach
games. In Logitech G Hub, give the others keys: **G6** (thumb) 5, **G4** 6, **G5** 7, **G7** 8, **G8** 9 and **G9**
Esc. Then pick the layout on the Controls page. In game, G6 is Focus (the horn in a car), G4 cover (the radio),
G5 quick throw (headlights), G7 the phone, G8 the map and G9 pause. The keys those buttons send show on the keyboard in the
Controls page's picture.

## Found a bug?

Press **Report a bug** in Hotwire (Tools, or the crash window). It saves a report zip with your logs, settings and
PC details, and opens the [bug form](../../issues/new?template=bug_report.yml) with your versions and hardware
already filled in. Drag the zip into the form and say what happened. Every report helps make the next release
steadier.

## Building

The engine is in `engine/` (how to build it: [ENGINE.md](ENGINE.md); Hotwire's changes
to it: [engine-changes.md](engine-changes.md)). The launcher is a [Tauri 2](https://tauri.app) app in `launcher/`
(Rust backend, TypeScript UI).

```powershell
cd launcher
npm ci
npx tauri build --no-bundle   # -> launcher\src-tauri\target\release\hotwire.exe
```

Every push builds both on GitHub Actions; the download is the `Hotwire` folder (`Hotwire.exe` plus
`engine\hotwire-core.exe`). Tags like `v0.8.3.60` publish a release with `Hotwire-windows-x64.zip` and its
`SHA256SUMS.txt`.

## Credits and license

Hotwire stands on the work of others. Its engine and launcher grew from
[VODKA](https://git.gtahub.st/github/git.vodka.build--skuza--vodka) by skuza, which grew from the
[VIctory](https://github.com/Marvisak/VIctory) layer, with fixes and features from LarpCity and other open-source
builds. Everyone is listed in [CREDITS.md](CREDITS.md) and on Hotwire's Credits page.

GPL-3.0-or-later, like the projects it is built on ([LICENSE](LICENSE)). Every release is published together with its
complete source.
