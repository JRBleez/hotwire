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

## Why Hotwire

- **Easy mode for everyone else.** A switch at the bottom of the sidebar: Easy shows just Play, Controls, Saves, the
  graphics files you need, and updates, in plain words. Advanced keeps every setting and tool.
- **Settings that fit your PC.** Hotwire reads your graphics card, video memory, RAM and screen and recommends the
  settings that fit (texture detail, console profile, frame generation, resolution). One click applies them, and
  settings copied from a friend's PC are noticed.
- **Separate keys for every situation.** On foot, driving, flying, menus & map and everywhere each get their own
  binds, so W can walk and Up can be the gas. Any key or mouse button, a live map of your binds on a keyboard and
  mouse, and updates never overwrite your key file.
- **Layouts to start from.** GTA V Classic (V's PC keys, with GTA VI's new actions where V had spare keys), the
  same with every G502 button in use, or Hotwire's own. Save your own keys by name and switch between them; your
  keys are saved before any layout replaces them.
- **A mouse that feels native.** No cursor in gameplay. In the pause menu and Settings, point at an option and click
  it. On the map, drag to move, scroll to zoom and right-drag to turn; click a category in the icon strip, click
  through its list and click a mission or place to set its destination. In shops, scroll, tilt the wheel for tabs and
  click to buy. Esc backs out of menus and shops. The pointer takes your menu colour and hides while you use a
  controller.
- **Live button prompts** that follow whichever you're using, controller or keyboard.
- **Changes apply while you play.** Most game settings take effect in the running game the moment you save.
- **Add to Steam in one click**, with Hotwire's own artwork. Steam can open the launcher or go straight into the
  game, which suits a Steam Deck over Remote Play.
- **A crash catcher.** When the game crashes, Hotwire says what happened and what to try, and saves a report with
  the logs, settings and a crash dump (your Windows user name hidden). Tools shows your crashes per hour of play.
- **Updates itself.** One click downloads a new release, checks it against its published checksum and installs it
  in place. Settings, saves, your key file, mods and the Steam entry stay as they are.
- **Everything in one place:** game settings with quick presets, DLSS / FSR / XeSS / Streamline and Frame Warp
  downloads, the Kerosene mod menu in one click, drag-and-drop `.asi` add-ons, save import and backup, an F9 FPS
  counter you can place and colour, PC checks with one-click fixes (including the right resolution for your
  monitor, TV or projector), themes, and full controller navigation.

## Always current, then more

Hotwire's engine, **hotwire-core**, is built on [VODKA](https://git.gtahub.st/github/git.vodka.build--skuza--vodka). Every VODKA release is
merged into Hotwire, so you get all of its fixes and speed-ups. On top of that come Hotwire's own improvements:
better keyboard and mouse play, menus and controls that feel native on PC, and the launcher features above. Bigger
engine work (performance, loading and stability) is next. Today's engine: hotwire-core on VODKA 0.9.2.

Prefer plain VODKA? Hotwire can download it as a backup engine, keep it updated and switch to it in one click.

## Screenshots

<table>
  <tr>
    <td><img src="docs/images/controls.png" alt="Controls: separate keys per situation"></td>
    <td><img src="docs/images/game-settings.png" alt="Game settings"></td>
  </tr>
  <tr>
    <td align="center">Controls: separate keys for each situation</td>
    <td align="center">Game settings with quick presets</td>
  </tr>
  <tr>
    <td><img src="docs/images/mods.png" alt="Mods and DLLs"></td>
    <td><img src="docs/images/updates.png" alt="Updates"></td>
  </tr>
  <tr>
    <td align="center">Upscalers, frame generation and mods</td>
    <td align="center">Hotwire and VODKA updates</td>
  </tr>
  <tr>
    <td><img src="docs/images/tools.png" alt="Tools: PC check and crash reports"></td>
    <td><img src="docs/images/play.png" alt="Play"></td>
  </tr>
  <tr>
    <td align="center">PC check and crash reports</td>
    <td align="center">Play, quick options and Steam</td>
  </tr>
</table>

## Get started

1. Download `Hotwire-windows-x64.zip` from [Releases](../../releases/latest). You can check it against
   `SHA256SUMS.txt` with `Get-FileHash Hotwire-windows-x64.zip`.
2. Extract it anywhere outside the game folder and run `Hotwire.exe`. If Windows SmartScreen warns about an unsigned
   app, choose **More info → Run anyway**.
3. On **Play**, point Hotwire at your own dump of the game (the folder with `game_scarlett_master.exe`).
4. On **Play**, press **Scan my PC** under Recommended settings, then **Apply recommended**. Played on another
   launcher? **Saves → Import** brings your story saves over.
5. Press **Play**. The first start prepares shaders and takes several minutes; later starts are quick.

**Needs:** Windows 10 or 11 (64-bit), a CPU with AVX2, and a Direct3D 12 GPU with Shader Model 6.6 and a current
driver (ray tracing needs DXR). NVIDIA cards get the most testing. 16 GB of RAM and an 8 GB graphics card or better
are recommended.

**Known issues:** the first start is slow while shaders build; Settings sliders and left/right arrows don't take the
mouse yet (use the keys or the scroll wheel); in shops the mouse scrolls, switches tabs and clicks but can't point at
an item yet; shop prompts can show Tab / Ctrl for the tabs; some pop-up tips keep keyboard icons while you use a
controller; ultrawide screens can show small HUD offsets.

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

The engine is in `engine/` (how to build it and merge new VODKA releases: [ENGINE.md](ENGINE.md); Hotwire's changes
to it: [engine-changes.md](engine-changes.md)). The launcher is a [Tauri 2](https://tauri.app) app in `launcher/`
(Rust backend, TypeScript UI).

```powershell
cd launcher
npm ci
npx tauri build --no-bundle   # -> launcher\src-tauri\target\release\hotwire.exe
```

Every push builds both on GitHub Actions; the download is the `Hotwire` folder (`Hotwire.exe` plus
`engine\hotwire-core.exe`). Tags like `v0.8.3` publish a release with `Hotwire-windows-x64.zip` and its
`SHA256SUMS.txt`.

## Credits and license

Hotwire stands on the work of others: [VODKA](https://git.gtahub.st/github/git.vodka.build--skuza--vodka) by skuza, the
[VIctory](https://github.com/Marvisak/VIctory) layer it grew from, LarpCity and its contributors, and
more. The full list is in [CREDITS.md](CREDITS.md) and on Hotwire's first-start credits screen.

GPL-3.0-or-later, like the projects it is built on ([LICENSE](LICENSE)). The launcher began as VODKA's launcher by
skuza. Every release is published together with its complete source.
