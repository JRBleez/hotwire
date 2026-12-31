# Credits

Hotwire is a launcher and an engine built from other people's work. Everything that actually runs the game was built by the people below,
for free, and shared under open-source licenses. Hotwire is unofficial. It isn't made by, or
affiliated with, any of them, Rockstar Games or Take-Two Interactive, and it contains no game files.

The same list opens full-screen the first time Hotwire starts, and is always under **Credits**.
It lives in `launcher/src/credits.ts`. Keep the two in step.

## The engines

- **LarpCity** by the LarpCity team and contributors (GPL-3.0-or-later): [github.com/larpcity/larp](https://github.com/larpcity/larp).
  Hotwire's engine takes chosen LarpCity features, ported in one at a time: first its keyboard and mouse
  model, then the F9 performance panel, the in-game F10 menu and its AMD / Intel Arc work.
- **VODKA** by skuza (GPL-3.0-or-later): [git.gtahub.st mirror](https://git.gtahub.st/github/git.vodka.build--skuza--vodka).
  The base of Hotwire's engine (`engine/`, shipped as `hotwire-core.exe`), Hotwire's backup engine, and the
  base of Hotwire's launcher itself (the Tauri app in `launcher/`, PC Setup, runtime downloads, live
  controller / keyboard button prompts and more).
  [Support skuza on Ko-fi](https://ko-fi.com/skuza) · [VODKA community on Fluxer](https://fluxer.gg/KWtkSeP9)

- **VODKA Continued** by ClemEsBot1, Sinkleberg, Ibn_razzi, Sanjxz and contributors (GPL-3.0-or-later):
  crash, memory and sound fixes for the same engine base, merged into Hotwire's engine.
  [git.gtahub.st/ClemEsBot1/vodka-continued](https://git.gtahub.st/ClemEsBot1/vodka-continued)

## Built on

- **VIctory** by Marvisak and contributors (GPL-3.0-or-later): the original Xbox Series compatibility layer. [github.com/Marvisak/VIctory](https://github.com/Marvisak/VIctory)
- **larp (CNF build)** by CNF and contributors (GPL-3.0-or-later): the direct source base of LarpCity and VODKA. [github.com/roystonfernz21/CNF-larp-GTA-6](https://github.com/roystonfernz21/CNF-larp-GTA-6)
- **Darner** by TrustNo1 and contributors (GPL-3.0-or-later): mouse and keyboard bindings, 1:1 mouse look, DualSense, button prompts, HDR10, the NVIDIA shader-heap profile, AMD fixes and screen-effect toggles. [git.gtahub.st/TrustNo1/Darner](https://git.gtahub.st/TrustNo1/Darner) · [github.com/tyr0nsur/Darner](https://github.com/tyr0nsur/Darner)
- **XCL** by ivall and contributors (GPL-2.0-only): a reference for title behavior; the fixes were written in VIctory. [github.com/ivall/xcl](https://github.com/ivall/xcl)
- **Community Enhanced larp** by gamingwithhomie and contributors (GPL-3.0-or-later). [github.com/gamingwithhomie/larp](https://github.com/gamingwithhomie/larp)
- **OceanDrive** by SpaYco and contributors (GPL-3.0). [oceanport.site/SpaYco/OceanDrive](https://oceanport.site/SpaYco/OceanDrive)
- **GIMZZY** (GPL-3.0-or-later): audio crackling fixes, RAM / VRAM leak and hitch cures, GPU overlap and ray-tracing improvements.
- **VI-Ultrawide** by outcome: ultrawide and any-resolution support. [github.com/outcome/VI-Ultrawide](https://github.com/outcome/VI-Ultrawide)
- **MiniXS** (Androtim), **DropItLikeItsHot** (RicerBoy) and **Boxon** (CaullenOmdahl) (GPL-3.0-or-later).
- **CNF-Mouse-Keyboard** and **NativeKeyboardandMouse** (Night6767) (GPL-3.0-or-later): native PC controls and the live F10 controls editor.
- **Universal MFG-Unlocker** by dashdogy. [github.com/dashdogy/MFG-Unlocker](https://github.com/dashdogy/MFG-Unlocker)
- **Tequila** by recompdev (GPL): scheduling, pipeline retention and long-frame diagnostics, through VODKA, and the PS5 Pro detail set behind Hotwire's Pro picture level. [github.com/recompdev/tequila](https://github.com/recompdev/tequila)
- **larp-more-better** by its contributors, on CuddlyBlanket's larp-frontier (GPL-3.0-or-later): the 16-bit depth-bias fix for headlight and lamp shadow ripples (found by Beer) and the PS5 Pro detail set. [github.com/larp-more-better/larp-more-better](https://github.com/larp-more-better/larp-more-better)
- **Vertex** by Neon and the Vertex Team (GPL-3.0-or-later): the DLSS input cleaner against black squares and blooms (adapted by them from Tequila), and the NVIDIA shader heap and own shader cache values (adapted by them from larp by CNF and larp-rtx by Darner). [git.gtahub.st/proneon/Vertex](https://git.gtahub.st/proneon/Vertex)

- **Clancy** by ka1qux (GPL-3.0-or-later): most of the names of the game's controls. [github.com/ka1qux/clancy-larp](https://github.com/ka1qux/clancy-larp)
- **PengVIn** by joshdude and contributors (GPL-3.0): more control names, the idea of a key being an input of its own, and the Fast Lighting shortcuts. [git.gtahub.st/joshdude/PengVIn](https://git.gtahub.st/joshdude/PengVIn)

## Mods Hotwire can install

- **Kerosene** by ACDevkit, built on the ViceHook SDK. Downloaded from [kerosene.gg](https://kerosene.gg/), never bundled.
- **aVIary** by CrumbleCode and the list's volunteers (MIT): the signed mod list behind the mod browser, and the pack codes. [github.com/CrumbleCode/aVIary-registry](https://github.com/CrumbleCode/aVIary-registry)
- **PortWatch** by its team and testers: players' reports on which mods work, shown in the mod browser. [portwatch-vi.xyz](https://portwatch-vi.xyz/mods/)
- **FasterMP** by the FasterMP team (GPL-3.0-or-later): the multiplayer mod. Downloaded from its own site when a player installs it, never bundled. [fastermp.app](https://fastermp.app)
- **VISE** by letilav0 (MIT) and **ViceHook** by 0x000NULL (MIT): the script loaders most mods run on. Downloaded when a mod needs them, never bundled. [github.com/letilav0/VISE](https://github.com/letilav0/VISE), [github.com/0x000NULL/vicehook](https://github.com/0x000NULL/vicehook)

## LarpCity contributors (as LarpCity's README credits them)

- **Core review, GPU, shaders, memory and stability:** vanya890, ZerefDragnee1l, Kal0s-design, weidana678-star, snakeed, erdtreefaithful, yyc160, kadiratesdev, ambrosia-works, Lakanya, smacket-dev, prikhi, SteamEngineAmur, ExzoTikStyle, unluckiestly, mikakod, az1111mb, HolyRoses, DriifterSelf, Logan1h, iws322112, rtho782, kirksw, talfour, Sans0001010, owsware, Bud-Open, Mitto
- **AMD debugging and community forks:** Dyll-Dot, Skilletz-ttv, Spo7ty, iceboerg00, Bov3rs, Zelbrad, StormicK, MrStuffnStuff
- **Linux, SteamOS and Proton:** cadae, r32601366
- **Controls, input, ultrawide, UI and localisation:** greedtv92, IndianStalker, Kassadd, 860776819, Logard0, Lynat1k, Wraithstalker90, H-Bole, Magn-coder, SheppardX, Omnicrash, compl3xity1337
- **Community moderators:** Xinsys, NotPecunia

## Runtimes and libraries

NVIDIA DLSS and Streamline, AMD FidelityFX (FSR), Intel XeSS, SDL3, D3D12 Memory Allocator, libdeflate, Opus,
Tauri, and the Archivo typeface (SIL Open Font License, `launcher/src/fonts/OFL.txt`). Each keeps its own license.

## Hotwire

Put together by JRadBleez and friends, from the LarpCity Launcher we made first and VODKA's launcher.
If you made something listed here and want it described differently, or added, open an issue.
