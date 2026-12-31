/* ============================================================================
 * Hotwire — credits
 * ----------------------------------------------------------------------------
 * Hotwire is a launcher. The game runs on compatibility layers other people
 * built. This file is shown full-screen the first time Hotwire starts, and
 * stays reachable from the Credits tab. Keep it in step with CREDITS.md.
 *
 * Every link here must also be listed in COMMUNITY_LINKS (src-tauri/src/main.rs):
 * the launcher only opens links it knows.
 * ============================================================================ */

export interface CreditLink {
  key: string
  label: string
}

export interface Credit {
  name: string
  by: string
  what: string
  license?: string
  links?: CreditLink[]
}

/** The two engines Hotwire starts the game with. */
export const ENGINES: Credit[] = [
  {
    name: 'LarpCity',
    by: 'The LarpCity team and contributors',
    what:
      "Hotwire's engine takes chosen LarpCity features, ported in one at a time: first its keyboard and mouse model, then the F9 performance panel, the in-game F10 menu and its AMD / Intel Arc work.",
    license: 'GPL-3.0-or-later',
    links: [{ key: 'credit-larpcity', label: 'github.com/larpcity/larp' }],
  },
  {
    name: 'VODKA',
    by: 'skuza',
    what:
      "The base of Hotwire's own engine (hotwire-core), Hotwire's backup engine, and the base of Hotwire's launcher itself: the Tauri app, PC Setup checks, runtime downloads, live controller / keyboard button prompts and much more.",
    license: 'GPL-3.0-or-later',
    links: [
      { key: 'credit-vodka', label: 'github.com/skuza-oss/vodka' },
      { key: 'kofi', label: 'Support skuza on Ko-fi' },
      { key: 'fluxer', label: 'VODKA community on Fluxer' },
    ],
  },
  {
    name: 'VODKA Continued',
    by: 'ClemEsBot1, Sinkleberg, Ibn_razzi, Sanjxz and contributors',
    what: "Crash, memory and sound fixes for the same engine base, merged into Hotwire's engine.",
    license: 'GPL-3.0-or-later',
  },
]

/** The work both engines are built on. */
export const FOUNDATIONS: Credit[] = [
  {
    name: 'VIctory',
    by: 'Marvisak and contributors',
    what: 'The original Xbox Series compatibility layer that every engine here grew out of.',
    license: 'GPL-3.0-or-later',
    links: [{ key: 'credit-victory', label: 'github.com/Marvisak/VIctory' }],
  },
  {
    name: 'larp (CNF build)',
    by: 'CNF and contributors',
    what: 'The direct source base of both LarpCity and VODKA.',
    license: 'GPL-3.0-or-later',
    links: [{ key: 'credit-cnf', label: 'github.com/roystonfernz21/CNF-larp-GTA-6' }],
  },
  {
    name: 'Darner',
    by: 'TrustNo1 and contributors',
    what:
      'Mouse and keyboard bindings, 1:1 mouse look, DualSense support, button prompts, HDR10, the NVIDIA shader-heap profile, AMD fixes and screen-effect toggles, ported into both engines.',
    license: 'GPL-3.0-or-later',
    links: [
      { key: 'credit-darner', label: 'git.gtahub.st/TrustNo1/Darner' },
      { key: 'credit-darner-gh', label: 'github.com/tyr0nsur/Darner' },
    ],
  },
  {
    name: 'XCL',
    by: 'ivall and contributors',
    what: 'A reference for how the title behaves; the resulting fixes were written in VIctory.',
    license: 'GPL-2.0-only',
    links: [{ key: 'credit-xcl', label: 'github.com/ivall/xcl' }],
  },
  {
    name: 'Community Enhanced larp',
    by: 'gamingwithhomie and contributors',
    what: 'Save recovery, stability and performance fixes and screen-effect toggles ported into VODKA.',
    license: 'GPL-3.0-or-later',
    links: [{ key: 'credit-cel', label: 'github.com/gamingwithhomie/larp' }],
  },
  {
    name: 'OceanDrive',
    by: 'SpaYco and contributors',
    what: 'Async pipeline compilation, stall diagnostics, the Series S upscaler fallback and the automatic NVIDIA shader-heap setup.',
    license: 'GPL-3.0',
    links: [{ key: 'credit-oceandrive', label: 'oceanport.site/SpaYco/OceanDrive' }],
  },
  {
    name: 'GIMZZY',
    by: 'GIMZZY',
    what: 'The audio crackling fixes, RAM / VRAM leak and hitch cures, and GPU overlap and ray-tracing improvements.',
    license: 'GPL-3.0-or-later',
  },
  {
    name: 'VI-Ultrawide',
    by: 'outcome',
    what: 'Ultrawide and any-resolution support with a scaled HUD.',
    links: [{ key: 'credit-ultrawide', label: 'github.com/outcome/VI-Ultrawide' }],
  },
  {
    name: 'MiniXS, DropItLikeItsHot and Boxon',
    by: 'Androtim, RicerBoy and CaullenOmdahl',
    what: 'Memory, descriptor and frame-pacing fixes ported into VODKA.',
    license: 'GPL-3.0-or-later',
  },
  {
    name: 'CNF-Mouse-Keyboard and NativeKeyboardandMouse',
    by: 'their authors, and Night6767',
    what: 'Native PC keyboard and mouse controls and the live F10 controls editor, ported into VODKA.',
    license: 'GPL-3.0-or-later',
  },
  {
    name: 'Universal MFG-Unlocker',
    by: 'dashdogy',
    what: 'Unlocks DLSS multi-frame generation on more RTX cards.',
    links: [{ key: 'credit-mfg', label: 'github.com/dashdogy/MFG-Unlocker' }],
  },
  {
    name: 'Tequila',
    by: 'recompdev',
    what: 'Scheduling, pipeline retention and long-frame diagnostics, through VODKA.',
    links: [{ key: 'credit-tequila', label: 'github.com/recompdev/tequila' }],
  },
  {
    name: 'Clancy and PengVIn',
    by: 'ka1qux, and joshdude and contributors',
    what: "The names of the game's controls, which let a key go straight on one of them.",
    license: 'GPL-3.0',
  },
]

/** Mods Hotwire can install for you (downloaded from their own sites, never bundled). */
export const MODS: Credit[] = [
  {
    name: 'Kerosene',
    by: 'ACDevkit',
    what: 'The story-mode mod menu Hotwire installs on request, built on the ViceHook SDK.',
    links: [{ key: 'credit-kerosene', label: 'kerosene.gg' }],
  },
  {
    name: 'aVIary',
    by: 'CrumbleCode and the list\'s volunteers',
    what: 'The signed mod list behind the mod browser, and the pack codes.',
    license: 'MIT',
    links: [{ key: 'credit-aviary', label: 'github.com/CrumbleCode/aVIary-registry' }],
  },
  {
    name: 'PortWatch',
    by: 'The PortWatch team and its testers',
    what: "Players' reports on which mods work, shown in the mod browser.",
    links: [{ key: 'credit-portwatch', label: 'portwatch-vi.xyz' }],
  },
  {
    name: 'FasterMP',
    by: 'The FasterMP team',
    what: 'The multiplayer mod Hotwire installs on request, from its own site.',
    license: 'GPL-3.0',
    links: [{ key: 'credit-fastermp', label: 'fastermp.app' }],
  },
  {
    name: 'VISE and ViceHook',
    by: 'letilav0, and 0x000NULL',
    what: 'The script loaders most mods run on, installed when a mod needs them.',
    license: 'MIT',
    links: [{ key: 'credit-vise', label: 'github.com/letilav0/VISE' }],
  },
]

/** People credited by name in LarpCity's own README, grouped as it groups them. */
export const LARPCITY_PEOPLE: { area: string; names: string }[] = [
  {
    area: 'Core review, GPU, shaders, memory and stability',
    names:
      'vanya890, ZerefDragnee1l, Kal0s-design, weidana678-star, snakeed, erdtreefaithful, yyc160, kadiratesdev, ambrosia-works, Lakanya, smacket-dev, prikhi, SteamEngineAmur, ExzoTikStyle, unluckiestly, mikakod, az1111mb, HolyRoses, DriifterSelf, Logan1h, iws322112, rtho782, kirksw, talfour, Sans0001010, owsware, Bud-Open, Mitto',
  },
  {
    area: 'AMD debugging and community forks',
    names: 'Dyll-Dot, Skilletz-ttv, Spo7ty, iceboerg00, Bov3rs, Zelbrad, StormicK, MrStuffnStuff',
  },
  { area: 'Linux, SteamOS and Proton', names: 'cadae, r32601366' },
  {
    area: 'Controls, input, ultrawide, UI and localisation',
    names:
      'greedtv92, IndianStalker, Kassadd, 860776819, Logard0, Lynat1k, Wraithstalker90, H-Bole, Magn-coder, SheppardX, Omnicrash, compl3xity1337',
  },
  { area: 'Community moderators', names: 'Xinsys, NotPecunia' },
]

/** Libraries and runtimes the launcher and engines use or download. */
export const RUNTIMES =
  'NVIDIA DLSS and Streamline, AMD FidelityFX (FSR), Intel XeSS, SDL3, D3D12 Memory Allocator, libdeflate, Opus, Tauri, and the Archivo typeface (SIL Open Font License). Each keeps its own license.'

function esc(text: string): string {
  return text.replace(/[&<>"']/g, ch => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[ch]!)
}

function card(c: Credit, big = false): string {
  const links = (c.links ?? [])
    .map(
      l =>
        `<button type="button" class="credit-link" data-action="open-link" data-link="${esc(l.key)}" title="Open in your browser">${esc(l.label)}</button>`,
    )
    .join('')
  return `
    <article class="credit-card${big ? ' big' : ''}" tabindex="0">
      <header>
        <strong>${esc(c.name)}</strong>
        ${c.license ? `<span class="credit-license">${esc(c.license)}</span>` : ''}
      </header>
      <div class="credit-by">by ${esc(c.by)}</div>
      <p>${esc(c.what)}</p>
      ${links ? `<div class="credit-links">${links}</div>` : ''}
    </article>`
}

/**
 * The credits. `welcome` is the first-start screen: it adds the greeting and
 * the button that moves on to setup.
 */
export function renderCredits(welcome: boolean): string {
  return `
    <section class="credits${welcome ? ' is-welcome' : ''}" aria-label="Credits">
      <div class="credits-hero">
        <div class="credits-brand">HOTWIRE</div>
        <h2>${welcome ? 'Before you start: the people who made this possible' : 'Credits'}</h2>
        <p class="credits-lede">
          Hotwire is a launcher. Everything that actually runs the game was built by the people below,
          for free, and shared under open-source licenses. Hotwire is unofficial and not made by, or
          affiliated with, any of them, Rockstar Games or Take-Two Interactive. It contains no game files.
        </p>
      </div>

      <h3 class="credits-h">The engines</h3>
      <div class="credits-grid two">${ENGINES.map(c => card(c, true)).join('')}</div>

      <h3 class="credits-h">Built on</h3>
      <div class="credits-grid">${FOUNDATIONS.map(c => card(c)).join('')}</div>

      <h3 class="credits-h">Mods</h3>
      <div class="credits-grid">${MODS.map(c => card(c)).join('')}</div>

      <h3 class="credits-h">LarpCity contributors</h3>
      <div class="credits-people">
        ${LARPCITY_PEOPLE.map(p => `<div><span>${esc(p.area)}</span><p>${esc(p.names)}</p></div>`).join('')}
      </div>

      <h3 class="credits-h">Runtimes and libraries</h3>
      <p class="credits-small">${esc(RUNTIMES)}</p>

      <h3 class="credits-h">Hotwire</h3>
      <p class="credits-small">
        Put together by JRadBleez and friends, from the LarpCity Launcher we made first and VODKA's launcher.
        Licensed GPL-3.0-or-later like everything it is built on; the full source is published with every release.
        If you made something listed here and want it described differently, or added, open an issue.
      </p>

      ${
        welcome
          ? `<div class="credits-continue">
              <button type="button" class="btn primary lg" data-action="credits-continue" autofocus>
                <span>Respect. Let's go</span>
              </button>
              <small>You can see this again any time from Credits.</small>
            </div>`
          : ''
      }
    </section>`
}
