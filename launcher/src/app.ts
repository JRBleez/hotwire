/* ============================================================================
 * Hotwire — the app: window shell, pages, events, controller navigation.
 * Backend commands come from the Tauri side (src-tauri/src/main.rs).
 * ============================================================================ */
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { open } from '@tauri-apps/plugin-dialog'
import iconUrl from './assets/icon.png'
import { renderCredits } from './credits'
import { PALETTE_PRESETS, buildThemeForPreset, detectActivePreset } from './palette'
import {
  ENGINE_INFO, S, applyTheme, askText, confirmDialog, dispatch, easy, resolutionName, drawNotice, el, engine, errorText, esc, formatBytes, usesHotwireControls,
  formatDuration, icons, ingestLog, notice, on, redraw, refreshReady, row, saveConfig, select, setRenderer, stars, toggle,
  type PageId,
} from './core'
import { loadSettings, renderSettings, resetSettingsState, settingsDirty } from './page-settings'
import { cancelCapture, captureKey, captureMouse, captureWheel, controlsDirty, forgetControls, loadControls, renderControls } from './page-controls'
import { forgetMods, importFiles, refreshMods, renderModsSection, setDragOver } from './page-mods'
import { autoCheck, renderUpdates, updateChip, updatesBadge, whatsNew } from './page-updates'
import { loadSteam, renderSteamSection } from './page-steam'
import { loadCrashes, renderCrashSection, showCrash } from './page-crashes'
import type { Bootstrap, DisplayInfo, EngineId, Hardware, LaunchOptions, LogLine, NvHeap, Package, Paths, ProcessStatus, RuntimeProgress, PictureLevel, SaveSlot, SaveSource, SetupCheck, Snapshot, TuneChange, Tuning } from './types'
import './ui.css'

const PAGES: { id: PageId; name: string; icon: string; sub: string }[] = [
  { id: 'play', name: 'Play', icon: icons.play, sub: '' },
  { id: 'settings', name: 'Game settings', icon: icons.sliders, sub: 'The game\'s graphics and picture options, saved to settings.ini.' },
  { id: 'controls', name: 'Controls', icon: icons.keyboard, sub: 'Keyboard and mouse keys for the engine you play on.' },
  { id: 'saves', name: 'Saves', icon: icons.save, sub: 'Bring your story saves over from other launchers.' },
  { id: 'mods', name: 'Mods & DLLs', icon: icons.puzzle, sub: 'Upscaler and frame-generation files, and mods.' },
  { id: 'updates', name: 'Updates', icon: icons.refresh, sub: 'Hotwire and its engine, and older versions.' },
  { id: 'tools', name: 'Tools', icon: icons.wrench, sub: 'PC checks, folders, launch options, look and logs.' },
  { id: 'credits', name: 'Credits', icon: icons.heart, sub: 'Hotwire runs on other people\'s work. Here they are.' },
]

/* ============================================================================
 * Shell
 * ============================================================================ */
function mountShell(): void {
  el('app')!.innerHTML = `
    <div class="app">
      <aside class="side" data-tauri-drag-region>
        <div class="brand" data-tauri-drag-region>
          <img src="${iconUrl}" alt="" data-tauri-drag-region>
          <div data-tauri-drag-region><div class="brand-name" data-tauri-drag-region>HOTWIRE</div><div class="brand-stars">${stars(5, 6)}</div></div>
        </div>
        <nav class="nav" id="nav"></nav>
        <div class="side-foot">
          <div class="mode-switch" id="mode-switch"></div>
          <div class="side-engine" id="side-engine"></div>
          <div class="side-ver" id="side-ver"></div>
        </div>
      </aside>
      <main class="main">
        <header class="topbar" data-tauri-drag-region>
          <div data-tauri-drag-region><h1 id="page-title" data-tauri-drag-region></h1><div class="sub" id="page-sub" data-tauri-drag-region></div></div>
          <div class="win">
            <button data-action="win-min" aria-label="Minimize">${icons.min}</button>
            <button data-action="win-max" aria-label="Maximize">${icons.max}</button>
            <button class="close" data-action="win-close" aria-label="Close">${icons.x}</button>
          </div>
        </header>
        <div id="notice-slot"></div>
        <div class="page" id="page"></div>
      </main>
    </div>`
}

function drawChrome(): void {
  const nav = el('nav')
  if (nav) {
    const dirtySet = settingsDirty()
    const dirtyCtl = controlsDirty()
    const bad = S.checks.filter(c => c.status === 'bad').length
    const sep = easy() ? 'credits' : 'tools'
    nav.innerHTML = visiblePages().map(p => {
      const badge = p.id === 'settings' && dirtySet ? dirtySet : p.id === 'controls' && dirtyCtl ? dirtyCtl : p.id === 'tools' && bad ? bad : p.id === 'updates' ? updatesBadge() : 0
      return `${p.id === sep ? '<div class="nav-sep"></div>' : ''}<button class="nav-btn" data-action="page" data-page="${p.id}" aria-current="${p.id === S.page ? 'page' : 'false'}">${p.icon}<span>${esc(p.name)}</span>${badge ? `<span class="nav-badge">${badge}</span>` : ''}</button>`
    }).join('') + `<button class="nav-btn" data-action="report-bug" data-tip="Saves a report zip with your logs and PC details, and opens the bug form on GitHub">${icons.bug}<span>Report a bug</span></button>`
  }
  const ms = el('mode-switch')
  if (ms) {
    const b = (on: boolean, name: string, tip: string) => `<button data-action="mode" data-value="${on ? 'easy' : 'advanced'}" aria-pressed="${easy() === on}" data-tip="${esc(tip)}">${name}</button>`
    ms.innerHTML = `<div class="seg mode-seg">${b(true, 'Easy', 'The basics: play, recommended settings, controls, saves and updates.')}${b(false, 'Advanced', 'Everything: every game setting, launch options, PC checks, logs and older versions.')}</div>`
  }
  const info = ENGINE_INFO[engine()]
  const se = el('side-engine')
  if (se) se.innerHTML = `<span class="dot ${S.process?.active ? 'live' : S.ready ? 'ok' : 'warn'}"></span><span>Engine <strong>${esc(info.name)}</strong></span>`
  const sv = el('side-ver')
  if (sv) sv.title = `Build ${__HOTWIRE_BUILD__}`
  if (sv) sv.textContent = `Hotwire ${__HOTWIRE_EDIT__ || (S.boot?.appVersion ?? '')} · ${__HOTWIRE_STABLE__ ? 'Stable' : 'Test build'}`
  const page = PAGES.find(p => p.id === S.page)!
  const title = el('page-title')
  const sub0 = easy() ? EASY_SUBS[S.page] : undefined
  if (title) title.textContent = S.page === 'play' ? (S.process?.active ? 'Playing' : S.ready ? 'Ready to play' : 'Set up') : page.name
  const sub = el('page-sub')
  if (sub) sub.textContent = S.page === 'play' ? (easy() ? '' : `On ${info.name}`) : sub0 ?? page.sub
}

/** Pages Easy mode leaves out: every game setting and the Tools page live in Advanced. */
const ADVANCED_ONLY: PageId[] = ['settings', 'tools']

/** Easy mode's plainer page descriptions. */
const EASY_SUBS: Partial<Record<PageId, string>> = {
  saves: 'Bring your story saves over from another launcher.',
  mods: 'The graphics files your settings need, and mods.',
  updates: 'Keep Hotwire up to date.',
}

function visiblePages(): typeof PAGES {
  return easy() ? PAGES.filter(p => !ADVANCED_ONLY.includes(p.id)) : PAGES
}

function render(): void {
  if (easy() && ADVANCED_ONLY.includes(S.page)) S.page = 'play'
  drawChrome()
  drawNotice()
  const page = el('page')
  if (!page) return
  const html: Record<PageId, () => string> = {
    play: renderPlay,
    settings: renderSettings,
    controls: renderControls,
    saves: renderSaves,
    mods: renderMods,
    updates: renderUpdates,
    tools: renderTools,
    credits: () => renderCredits(false),
  }
  page.innerHTML = html[S.page]()
}

async function goto(id: PageId): Promise<void> {
  if (S.page === 'controls' && id !== 'controls') cancelCapture()
  S.page = id
  render()
  el('page')?.scrollTo({ top: 0 })
  if (id === 'settings') { await loadSettings(); render() }
  if (id === 'controls') { await loadControls(); render() }
  if (id === 'saves') { void findSaves(); void loadSlots() }
  if (id === 'mods') { void refreshRuntimes(); void refreshMods(); if (easy()) void loadSettings().then(() => { if (S.page === 'mods') render() }) }
  if (id === 'tools' && !S.checks.length) { void runChecks() }
}

/* ============================================================================
 * Play
 * ============================================================================ */
function playButton(): string {
  if (S.process?.active) {
    const what = S.process.kind === 'shaders' ? 'Preparing shaders' : 'Running'
    return `<button class="play-btn stop" data-action="stop">${icons.stop}<span>STOP</span></button>
      <div><b>${what}</b><div class="small" id="run-line">${S.startedAt ? formatDuration(Date.now() - S.startedAt) : ''}${S.fps != null ? ` · ${S.fps.toFixed(0)} fps` : ''}</div></div>`
  }
  return `<button class="play-btn" data-action="play"${S.ready ? '' : ' disabled'} data-tip="${S.ready ? 'Start GTA VI on ' + esc(ENGINE_INFO[engine()].name) : 'Finish the setup steps first'}">${icons.play}<span>PLAY</span></button>
    <button class="btn" data-action="shaders"${S.ready ? '' : ' disabled'} data-tip="Builds the shader cache ahead of time, so the first start stutters less. Optional.">Prepare shaders</button>`
}

function renderSetupSteps(): string {
  const st = (key: keyof Paths) => S.paths[key]
  const g = st('gameDir')
  const x = st('larpExe')
  const steps: [keyof Paths, string, string, string][] = [
    ['gameDir', 'Choose your game folder', 'The folder with game_scarlett_master.exe in it', 'Choose folder'],
    ['larpExe', `Find ${ENGINE_INFO[engine()].exe}`, 'In the engine folder next to Hotwire.exe (engine\\hotwire-core.exe). Its data and cache are filled in for you.', 'Browse'],
    ['dataDir', 'Data folder (saves and settings)', 'Usually filled in for you from the engine\'s folder', 'Choose folder'],
    ['cacheDir', 'Shader cache folder', 'Usually filled in for you from the engine\'s folder', 'Choose folder'],
  ]
  let nowSet = false
  return `<div class="section-h">Setup</div><div class="steps">${steps
    .map(([key, title, hint, btn], i) => {
      const s = st(key)
      const done = !!s?.ok
      const now = !done && !nowSet
      if (now) nowSet = true
      const small = done ? S.config.paths[key] : S.config.paths[key] && s ? s.detail : hint
      return `<div class="step${done ? ' done' : now ? ' now' : ''}"><span class="step-n">${done ? '✓' : i + 1}</span>
        <div style="flex:1;min-width:0"><b>${esc(title)}</b><small class="${!done && S.config.paths[key] ? 'bad' : ''}">${esc(small)}</small></div>
        <button class="btn ${now ? 'primary' : 'sm'}" data-action="pick" data-key="${key}">${icons.folder}<span>${done ? 'Change' : btn}</span></button></div>`
    })
    .join('')}</div>${g?.ok && !x?.ok ? '' : ''}`
}

/** Recommended for this PC on the Play page: scan and apply in one place. */
function renderPlayTuning(): string {
  if (!S.ready) return ''
  const t = S.tuning
  const scanning = tuningBusy
  const buttons = `<button class="btn sm${t?.changes.length ? '' : ' primary'}" data-action="tune-scan"${scanning ? ' disabled' : ''} data-tip="Reads your graphics card, video memory, RAM and screen, and checks your settings against them">${icons.refresh} ${scanning ? 'Scanning…' : t ? 'Scan again' : 'Scan my PC'}</button>
    ${t?.changes.length ? `<button class="btn sm primary" data-action="tune-apply" data-tip="Changes the settings listed here. Nothing else changes.">Apply recommended</button>` : ''}`
  let body = '<div class="small">Scan your PC and Hotwire picks the graphics settings that fit your card: texture detail, console profile, frame generation and resolution.</div>'
  if (t) {
    const list = t.changes.map(c => `<li data-tip="${esc(c.why)}"><b>${esc(c.label)}</b>: ${esc(tuneValue(c, c.from))} → ${esc(tuneValue(c, c.to))}</li>`).join('')
    body = `<div class="small">${esc(machineLine(t))}</div>
      ${t.changes.length
        ? `<div class="small" style="margin-top:8px">Recommended for your PC (hover for why):</div><ul class="tune-list">${list}</ul>`
        : `<div style="margin-top:8px"><span class="chip ok"><span class="dot ok"></span>Your settings fit this PC</span></div>`}
      ${t.notes.map(n => `<div class="small warn-text" style="margin-top:6px">${esc(n)}</div>`).join('')}`
  }
  return `<div class="section-h">Recommended settings for this PC</div>
    <div class="card">${body}<div class="hstack" style="margin-top:10px">${buttons}</div></div>`
}

/* Hotwire: the NVIDIA shader heap upgrade card (nvheap.rs), high on Play while it has something to do. */
let nvHeapBusy = false
async function loadNvHeap(): Promise<void> {
  if (!S.ready || !S.config.paths.larpExe) return
  try {
    S.nvHeap = await invoke<NvHeap>('nv_heap', { config: S.config })
  } catch {
    S.nvHeap = null
  }
  if (S.page === 'play') render()
}

function renderNvHeap(): string {
  const h = S.nvHeap
  if (!S.ready || !h || !h.nvidia || h.done || S.config.nvHeapDismissed) return ''
  const raise = h.heapMib < h.targetMib
  const title = raise ? `NVIDIA Shader Heap Upgrade (${h.heapMib} → ${h.targetMib} MiB)` : 'NVIDIA Shader Cache Upgrade'
  const what = [
    raise ? `Raises NVIDIA's shader heap for the game to ${h.targetMib} MiB, which prevents the driver crashes (0x887A0005) in long sessions.` : '',
    h.cacheOwn && h.cacheUnlimited ? '' : 'Gives Hotwire its own NVIDIA shader cache with no size limit, so other games never push out your warm shaders and they don\'t recompile.',
    'One Admin prompt. Takes effect the next time the game starts.',
  ].filter(Boolean).join(' ')
  const label = raise ? `Apply ${h.targetMib} MiB + own shader cache (Admin)` : 'Give Hotwire its own shader cache (Admin)'
  return `<div class="card nvheap">
      <div class="nvheap-head"><b>${esc(title)}</b><span class="badge-rec">Recommended</span></div>
      <div class="small">${esc(what)}</div>
      <div class="hstack" style="margin-top:12px">
        <button class="btn primary nvheap-apply" data-action="nvheap-apply"${nvHeapBusy ? ' disabled' : ''}>${nvHeapBusy ? 'Waiting for the Admin prompt…' : esc(label)}</button>
        <button class="btn ghost" data-action="nvheap-dismiss">Dismiss</button>
      </div>
    </div>`
}

/** Easy mode: a plain pointer to the Saves page once setup is done. */
function renderSavesHint(): string {
  if (!S.ready) return ''
  return `<div class="card saves-hint"><div style="flex:1;min-width:220px"><b>Played on another launcher?</b><div class="small">Bring your story saves over in a couple of clicks. Your saves here are backed up first.</div></div>
    <button class="btn sm" data-action="page" data-page="saves">${icons.save} Import my saves</button></div>`
}

function renderPlay(): string {
  const l = S.config.launch
  const gpu = S.hardware?.gpu
  const simple = easy()
  const quick = [
    pictureRow(),
    simple ? '' : row('Console', 'Which Xbox the game thinks it runs on. Series X looks better; Series S uses less video memory.', `<div class="seg">${[['series-x', 'Series X'], ['series-s', 'Series S']].map(([v, n]) => `<button data-seg="launch:console" data-value="${v}" aria-pressed="${l.console === v}">${n}</button>`).join('')}</div>`),
    row('Skip the intro videos', 'Goes straight to the game\'s menu.', toggle('launch:skipIntro', l.skipIntro)),
    row('FPS counter at start', 'Shows the small FPS counter when the game starts (also on the FPS Counter page). F9 changes it in game.', toggle('launch:perfOverlay', l.perfOverlay)),
    simple ? '' : row('Frame-generation unlocker', 'More generated frames on RTX cards (MFG). Needs the Streamline files from Mods & DLLs.', toggle('launch:useMfgUnlocker', l.useMfgUnlocker)),
    row('V-Sync', 'Stops screen tearing; adds a little input delay.', toggle('launch:vsync', l.vsync)),
    row('DualSense adaptive triggers', 'Trigger resistance on a PlayStation 5 controller.', toggle('launch:dsTriggers', l.dsTriggers)),
  ]
  return `
    <section class="hero">
      <div class="hero-name">HOTWIRE</div>
      <div class="hero-tag">GTA VI on PC, the easy way.${simple ? '' : ` Running on ${esc(ENGINE_INFO[engine()].name)}.`}</div>
      ${stars(5, 6)}
      <div class="hero-chips">
        <span class="chip ${S.ready ? 'ok' : 'warn'}"><span class="dot ${S.ready ? 'ok' : 'warn'}"></span>${S.ready ? 'Ready' : 'Setup needed'}</span>
        ${simple ? '' : `<span class="chip">${esc(ENGINE_INFO[engine()].name)}</span>`}
        ${gpu ? `<span class="chip">${esc(gpu)}${S.hardware?.vramBytes ? ` · ${formatBytes(S.hardware.vramBytes)}` : ''}</span>` : ''}
        <span class="chip">${esc(l.console === 'series-s' ? 'Series S' : 'Series X')}</span>
        ${updateChip()}
      </div>
      <div class="play-row" id="play-row">${playButton()}</div>
      ${S.process?.active && S.process.kind === 'play' ? `<div class="live" id="live"><div><span>Frame rate</span><b id="live-fps">${S.fps != null ? S.fps.toFixed(0) : '—'}</b></div><div><span>Frame time</span><b id="live-ms">${S.frameMs != null ? S.frameMs.toFixed(1) + ' ms' : '—'}</b></div><div><span>Session</span><b id="live-time">${S.startedAt ? formatDuration(Date.now() - S.startedAt) : '00:00'}</b></div></div>` : ''}
      ${S.process?.active && S.process.kind === 'shaders' && S.process.total ? `<div class="small" style="margin-top:10px">Shaders: ${S.process.done ?? 0} of ${S.process.total}</div>` : ''}
    </section>
    ${S.ready ? '' : renderSetupSteps()}
    ${renderNvHeap()}
    ${renderPlayTuning()}
    ${renderSavesHint()}
    <div class="section-h">Quick options</div>
    <div class="grid2">${quick.join('')}</div>
    ${simple ? '' : `<div class="small" style="margin-top:10px">More in <a href="#" data-action="page" data-page="settings" style="color:var(--fg)">Game settings</a> and <a href="#" data-action="page" data-page="tools" style="color:var(--fg)">Tools → Launch options</a>.</div>`}
    ${renderSteamSection()}`
}

async function pickPath(key: keyof Paths): Promise<void> {
  const isExe = key === 'larpExe'
  const isIni = key === 'bindings'
  const picked = await open({
    directory: !isExe && !isIni,
    multiple: false,
    title: isExe ? `Select ${ENGINE_INFO[engine()].exe}` : isIni ? 'Select the key file' : 'Select a folder',
    filters: isExe ? [{ name: 'Program', extensions: ['exe'] }] : isIni ? [{ name: 'Settings', extensions: ['ini'] }] : undefined,
  })
  if (typeof picked !== 'string' || !picked) return
  await setPath(key, picked)
}

async function setPath(key: keyof Paths, value: string): Promise<boolean> {
  try {
    await invoke<void>('check_path', { key, path: value })
  } catch (error) {
    notice(error, true)
    return false
  }
  S.config.paths[key] = value
  if (key === 'larpExe') {
    try {
      const suggested = await invoke<Paths>('engine_defaults', { engine: engine(), exe: value })
      for (const k of ['gameDir', 'dataDir', 'cacheDir', 'bindings'] as (keyof Paths)[]) {
        if (!S.config.paths[k] && suggested[k]) {
          try { await invoke<void>('check_path', { key: k, path: suggested[k] }); S.config.paths[k] = suggested[k] } catch { /* leave for the user */ }
        }
      }
    } catch { /* optional */ }
    S.packages = []
  }
  if (key === 'dataDir') resetSettingsState()
  if (key === 'bindings' || key === 'gameDir' || key === 'larpExe') forgetControls()
  await saveConfig()
  await refreshReady()
  notice(S.ready ? 'All set. Press Play.' : 'Saved.')
  render()
  return true
}

/* ============================================================================
 * Saves
 * ============================================================================ */
let saveSources: SaveSource[] = []
let savesLoading = false
/** Hotwire: the story slots here, in each other launcher's folder (by data folder) and the snapshots. */
let mySlots: SaveSlot[] = []
const sourceSlots = new Map<string, SaveSlot[]>()
const openSources = new Set<string>()
let snapshots: Snapshot[] = []
const openSnapshots = new Set<string>()

async function loadSlots(): Promise<void> {
  const dir = S.config.paths.dataDir
  if (!dir) return
  try {
    ;[mySlots, snapshots] = await Promise.all([
      invoke<SaveSlot[]>('save_slots', { dataDir: dir }),
      invoke<Snapshot[]>('snapshot_list', { dataDir: dir }),
    ])
  } catch { /* shown as empty */ }
  if (S.page === 'saves') render()
}

function when(t: number): string {
  return t ? new Date(t * 1000).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' }) : ''
}

/** One save slot: its mission, when, and how far along. */
function slotRow(s: SaveSlot): string {
  const pct = s.completion ?? null
  const bar = pct === null ? '' : `<div class="slot-bar" data-tip="Game completion: ${pct.toFixed(2)}%"><span style="width:${Math.max(2, Math.min(100, pct))}%"></span></div><span class="slot-pct">${pct.toFixed(1)}%</span>`
  const tag = s.autosave ? '<span class="tag">Autosave</span>' : `<span class="tag" data-tip="${esc(s.name)}">Slot ${s.number}</span>`
  return `<div class="slot"><div class="slot-main"><div class="slot-title">${esc(s.mission || 'Unnamed save')}${tag}</div><div class="small">${esc(when(s.saved))}</div></div><div class="slot-side">${bar}</div></div>`
}

function slotList(slots: SaveSlot[], empty = 'No story saves here yet.'): string {
  return slots.length ? `<div class="slots">${slots.map(slotRow).join('')}</div>` : `<div class="small" style="margin:6px 0">${empty}</div>`
}
async function findSaves(extra?: string): Promise<void> {
  if (!S.config.paths.dataDir) return
  savesLoading = true
  if (S.page === 'saves') render()
  const found = new Map<string, SaveSource>()
  for (const ex of [undefined, extra].filter((v, i) => i === 0 || v)) {
    try {
      for (const s of await invoke<SaveSource[]>('find_saves', { dataDir: S.config.paths.dataDir, extra: ex ?? null })) {
        found.set(s.dataDir.toLowerCase(), s)
      }
    } catch { /* ignore */ }
  }
  saveSources = [...found.values()].sort((a, b) => b.newest - a.newest)
  savesLoading = false
  await Promise.all(saveSources.map(async src => {
    try { sourceSlots.set(src.dataDir, await invoke<SaveSlot[]>('save_slots', { dataDir: src.dataDir })) } catch { /* none */ }
  }))
  if (S.page === 'saves') render()
}

function renderSaves(): string {
  if (!S.config.paths.dataDir) return `<div class="card empty"><strong>Set up the engine first</strong>Saves live in the engine's data folder.</div>`
  const found = saveSources.length
  const importer = `
    <div class="card import-card">
      <div class="import-head"><b>Import saves from another launcher</b>
        <div class="small">Played GTA VI with another launcher or a friend's setup? Hotwire looks for those saves on its own. Pick one below and press <b>Import</b>. Your saves here are backed up first, so nothing is lost.</div></div>
      <ol class="import-steps small">
        <li>${savesLoading ? 'Looking for saves on this PC…' : found ? `Found ${found} place${found === 1 ? '' : 's'} with saves (newest first).` : 'No saves found in the usual places.'}</li>
        <li>Press <b>Import</b> next to the one you want.</li>
        <li>Not listed? Press <b>Find my saves folder</b> and pick the other launcher's folder. Any folder with the saves somewhere inside works.</li>
      </ol>
      ${savesLoading ? '' : found
        ? saveSources.map(src => {
            const slots = sourceSlots.get(src.dataDir) ?? []
            const newest = slots[0]
            const desc = newest ? `${src.slots} save${src.slots === 1 ? '' : 's'} · newest: ${newest.mission}${newest.completion !== null ? ` (${newest.completion.toFixed(1)}%)` : ''}, ${when(newest.saved)}` : `${src.slots} story save slot(s) · newest ${when(src.newest)}`
            const opened = openSources.has(src.dataDir)
            return `${row(src.label, desc, `${slots.length ? `<button class="btn sm ghost" data-action="saves-toggle" data-dir="${esc(src.dataDir)}">${opened ? 'Hide saves' : 'Show saves'}</button>` : ''}<button class="btn sm primary" data-action="import-saves" data-dir="${esc(src.dataDir)}" data-tip="${esc(src.dataDir)}">Import</button>`)}${opened ? slotList(slots) : ''}`
          }).join('')
        : ''}
      <div class="hstack" style="margin-top:10px"><button class="btn sm${found ? '' : ' primary'}" data-action="saves-browse" data-tip="Pick the other launcher's folder, its data folder or the saves folder itself">${icons.folder} Find my saves folder…</button><button class="btn sm ghost" data-action="saves-refresh">${icons.refresh} Look again</button></div>
    </div>`
  const mine = `
    <div class="section-h">Your saves</div>
    <div class="card">
      <div class="upd-head"><div><b>Story saves in Hotwire</b><div class="small">Newest first. Completion is the game's own percentage.</div></div>
        <button class="btn sm ghost" data-action="open-folder" data-which="saves" data-tip="${esc(`${S.config.paths.dataDir}\\7952987A\\saves`)}">${icons.folder} Open folder</button></div>
      ${slotList(mySlots, 'No story saves yet. Play, or import saves above.')}
    </div>`
  const snaps = `
    <div class="section-h">Snapshots</div>
    <div class="card">
      <div class="upd-head"><div><b>Save snapshots</b><div class="small">A copy of all your saves right now, to come back to later: before a big mission, before trying a mod, before editing. Restoring one keeps your current saves as a snapshot too.</div></div>
        <button class="btn sm primary" data-action="snap-take"${mySlots.length ? '' : ' disabled'}>${icons.save} Take snapshot</button></div>
      ${snapshots.length ? snapshots.map(sn => {
        const newest = sn.slots[0]
        const desc = `${when(sn.taken)} · ${sn.slots.length} save${sn.slots.length === 1 ? '' : 's'}${newest ? ` · newest: ${newest.mission}${newest.completion !== null ? ` (${newest.completion.toFixed(1)}%)` : ''}` : ''}`
        const opened = openSnapshots.has(sn.id)
        return `${row(sn.label, desc, `<button class="btn sm ghost" data-action="snap-toggle" data-id="${esc(sn.id)}">${opened ? 'Hide' : 'Show'}</button><button class="btn sm" data-action="snap-restore" data-id="${esc(sn.id)}">Restore</button><button class="icon-btn" data-action="snap-delete" data-id="${esc(sn.id)}" data-tip="Delete this snapshot">${icons.x}</button>`)}${opened ? slotList(sn.slots) : ''}`
      }).join('') : '<div class="small" style="margin-top:6px">No snapshots yet.</div>'}
    </div>`
  return `${importer}${mine}${snaps}`
}

on.action['saves-toggle'] = t => {
  const dir = t.dataset.dir ?? ''
  if (openSources.has(dir)) openSources.delete(dir)
  else openSources.add(dir)
  render()
}
on.action['snap-toggle'] = t => {
  const id = t.dataset.id ?? ''
  if (openSnapshots.has(id)) openSnapshots.delete(id)
  else openSnapshots.add(id)
  render()
}
on.action['snap-take'] = async () => {
  const label = await askText('Take a snapshot', 'Name it so you know it later, like "Before the bank job".', mySlots[0] ? `Before ${mySlots[0].mission}` : 'Snapshot', 'Take snapshot')
  if (label === null) return
  try {
    const snap = await invoke<Snapshot>('snapshot_take', { dataDir: S.config.paths.dataDir, label })
    notice(`Snapshot "${snap.label}" taken: ${snap.slots.length} save${snap.slots.length === 1 ? '' : 's'}.`)
  } catch (error) {
    notice(error, true)
  }
  await loadSlots()
}
on.action['snap-restore'] = async t => {
  const sn = snapshots.find(x => x.id === t.dataset.id)
  if (!sn) return
  if (S.process?.active) { notice('Close the game before restoring a snapshot.', true); return }
  if (!(await confirmDialog('Restore snapshot', `Put the saves from "${sn.label}" (${when(sn.taken)}) back? Your saves now are kept as a snapshot first, so nothing is lost.`, 'Restore'))) return
  try {
    notice(await invoke<string>('snapshot_restore', { dataDir: S.config.paths.dataDir, id: sn.id }))
  } catch (error) {
    notice(error, true)
  }
  await loadSlots()
}
on.action['snap-delete'] = async t => {
  const sn = snapshots.find(x => x.id === t.dataset.id)
  if (!sn) return
  if (!(await confirmDialog('Delete snapshot', `Delete the snapshot "${sn.label}" (${when(sn.taken)})? This can't be undone.`, 'Delete'))) return
  try {
    await invoke('snapshot_delete', { dataDir: S.config.paths.dataDir, id: sn.id })
  } catch (error) {
    notice(error, true)
  }
  await loadSlots()
}

/* ============================================================================
 * Mods & DLLs
 * ============================================================================ */
let runtimesBusy = false
async function refreshRuntimes(): Promise<void> {
  if (!S.config.paths.larpExe) return
  try {
    S.packages = await invoke<Package[]>('runtime_status', { larpExe: S.config.paths.larpExe })
  } catch (error) {
    notice(`Could not check the runtime files: ${errorText(error)}`, true)
  }
  if (S.page === 'mods') render()
}

/** Easy mode: the runtime packages the current settings use, and why. */
function neededRuntimes(): Map<string, string> {
  const v = (k: string) => S.values[k] ?? 'default'
  const nvidia = S.tuning?.machine.nvidia ?? /nvidia|geforce|rtx/i.test(S.hardware?.gpu ?? '')
  const need = new Map<string, string>([['agility', 'Needed to run the game'], ['sdl', 'Needed for the window and controllers']])
  const fgOn = !['off', 'default'].includes(v('frame_generation'))
  const fgWith = v('frame_generator') === 'default' ? (nvidia ? 'dlss' : 'fsr') : v('frame_generator')
  if (nvidia || v('upscaler') === 'dlss') need.set('dlss', 'DLSS upscaling')
  if (nvidia) need.set('dlss-rr', 'DLSS ray reconstruction')
  if (nvidia && (fgOn && fgWith === 'dlss' || !['off', 'default'].includes(v('reflex')))) need.set('streamline', 'DLSS frame generation and Reflex')
  if (!nvidia || v('upscaler') === 'fsr' || fgOn && fgWith === 'fsr') need.set('fsr', 'FSR upscaling and frame generation')
  if (v('upscaler') === 'xess' || fgOn && fgWith === 'xess') need.set('xess', 'XeSS upscaling')
  if (v('frame_warp') === 'on') need.set('dlss-latewarp', 'Reflex 2 Frame Warp')
  if (S.config.launch.useMfgUnlocker) need.set('mfg', 'Frame-generation unlocker')
  return need
}

async function installNeeded(): Promise<void> {
  const need = neededRuntimes()
  const missing = S.packages.filter(p => need.has(p.id) && p.status !== 'Verified')
  runtimesBusy = true
  redraw()
  try {
    for (const p of missing) S.packages = await invoke<Package[]>('install_runtimes', { larpExe: S.config.paths.larpExe, id: p.id })
    notice(missing.length ? 'Graphics files downloaded and checked.' : 'Everything your settings need is already here.')
  } catch (error) {
    notice(error, true)
  }
  runtimesBusy = false
  S.runtimeProgress = undefined
  redraw()
}

function renderEasyRuntimes(): string {
  const need = neededRuntimes()
  const used = S.packages.filter(p => need.has(p.id))
  const missing = used.filter(p => p.status !== 'Verified')
  const prog = S.runtimeProgress
  const status = !S.packages.length ? '<span class="chip">Checking…</span>'
    : missing.length ? `<span class="chip warn">${missing.length} to get</span>` : '<span class="chip ok"><span class="dot ok"></span>All ready</span>'
  const list = used.map(p => `<li data-tip="${esc(p.title)}">${p.status === 'Verified' ? '✓' : '•'} ${esc(need.get(p.id) ?? p.title)}${p.status === 'Verified' ? '' : ' <span class="warn-text">(missing)</span>'}</li>`).join('')
  return `
    <div class="section-h">Graphics files</div>
    <div class="card">
      <div class="upd-head"><div><b>Upscaler and frame-generation files</b><div class="small">The files your current settings use, from NVIDIA, AMD, Intel and Microsoft. Downloaded from the official sources and checked before they're used.</div></div>${status}</div>
      ${list ? `<ul class="tune-list plain">${list}</ul>` : ''}
      ${runtimesBusy && prog ? `<div class="small">${esc(prog.message)}</div>` : ''}
      <div class="hstack" style="margin-top:10px"><button class="btn sm${missing.length ? ' primary' : ''}" data-action="rt-install-needed"${runtimesBusy ? ' disabled' : ''}>${icons.download} ${missing.length ? 'Get what\'s needed' : 'Check again'}</button></div>
    </div>
    ${renderModsSection()}`
}

function renderMods(): string {
  if (!S.ready) return `<div class="card empty"><strong>Set up the engine first</strong>These files go next to the engine.</div>`
  if (easy()) return renderEasyRuntimes()
  const prog = S.runtimeProgress
  const pk = S.packages.map(p => {
    const chip = p.status === 'Verified' ? '<span class="chip ok">Ready</span>' : p.status === 'Installed' ? '<span class="chip warn">Installed, not verified</span>' : '<span class="chip warn">Missing</span>'
    const busy = runtimesBusy && prog?.id === p.id
    return row(p.title, `${p.detail}${busy ? ` · ${prog?.message ?? ''}` : ''}`, `${chip}<button class="btn sm" data-action="rt-install" data-id="${esc(p.id)}"${runtimesBusy ? ' disabled' : ''}>${p.status === 'Missing' ? icons.download + ' Get' : icons.refresh + ' Repair'}</button>`)
  }).join('')
  return `
    <div class="section-h">Upscaler &amp; frame-generation files</div>
    <div class="small" style="margin:-4px 0 10px">Downloaded from the official sources and checked before they are used. They go next to ${esc(ENGINE_INFO[engine()].exe)}.</div>
    ${pk || '<div class="card empty">Checking...</div>'}
    <div class="hstack" style="margin-top:10px"><button class="btn sm primary" data-action="rt-install-all"${runtimesBusy ? ' disabled' : ''}>${icons.download} Get everything missing</button><button class="btn sm ghost" data-action="rt-refresh">${icons.refresh} Check again</button></div>
    ${renderModsSection()}`
}

/* ============================================================================
 * Updates
 * ============================================================================ */
/* ============================================================================
 * Tools
 * ============================================================================ */
async function runChecks(): Promise<void> {
  if (!S.ready) return
  S.checksLoading = true
  if (S.page === 'tools') redraw()
  try {
    const [checks, displays] = await Promise.all([
      invoke<SetupCheck[]>('pc_checks', { config: S.config, console: S.config.launch.console, texture: S.values.texture_detail ?? 'default' }),
      invoke<DisplayInfo[]>('displays'),
    ])
    S.checks = checks
    S.displays = displays
    await loadTuning()
  } catch (error) {
    notice(error, true)
  }
  S.checksLoading = false
  if (S.page === 'tools') redraw()
  drawChrome()
}

/* Hotwire: Recommended for this PC (tuning.rs). */

/** How a stored value reads: an empty launch value is Auto, `default` the game's own. */
function tuneValue(c: TuneChange, v: string): string {
  if (c.place === 'picture') return S.pictureLevels.find(l => l.id === v)?.label ?? v
  if (v === '') return 'Auto'
  if (v === 'default') return c.key === 'texture_detail' ? 'Full' : 'Default'
  if (c.key === 'console') return v === 'series-x' ? 'Series X' : v === 'series-s' ? 'Series S' : v
  if (c.key === 'resolution') return resolutionName(v)
  return v.charAt(0).toUpperCase() + v.slice(1)
}

function machineLine(t: Tuning): string {
  const m = t.machine
  const parts = [m.gpu || 'Graphics card not read']
  if (m.vramGb > 0) parts.push(`${Math.round(m.vramGb)} GB VRAM`)
  if (m.ramGb > 0) parts.push(`${Math.round(m.ramGb)} GB RAM`)
  const cpu = m.cpu.replace(/\((R|TM|C)\)/gi, '').replace(/\s+/g, ' ').trim()
  if (cpu) parts.push(m.threads ? `${cpu} (${m.threads} threads)` : cpu)
  return parts.join(' · ')
}

let tuningBusy = false
async function loadTuning(): Promise<Tuning | null> {
  if (!S.config.paths.dataDir) return null
  await loadSettings()
  tuningBusy = true
  try {
    S.tuning = await invoke<Tuning>('pc_tuning', { config: S.config, values: S.values })
  } catch (error) {
    notice(error, true)
  }
  tuningBusy = false
  return S.tuning
}

/** Applies every recommended change: the settings to settings.ini, the rest to the launch options. */
async function applyTuning(t: Tuning): Promise<void> {
  const settings: Record<string, string> = {}
  const launch = S.config.launch as unknown as Record<string, unknown>
  for (const c of t.changes) {
    if (c.place === 'setting') settings[c.key] = c.to
    else if (c.place === 'picture') Object.assign(settings, pictureChanges(c.to))
    else launch[c.key] = c.to === '' ? null : c.to
  }
  if (Object.keys(settings).length) {
    S.values = await invoke<typeof S.values>('save_settings', { dataDir: S.config.paths.dataDir, changes: settings })
    resetSettingsState()
  }
  if (t.machine.gpu) S.config.tunedFor = t.machine.gpu
  await saveConfig()
  const running = S.process?.active ? ' Restart the game for them to take effect.' : ''
  notice(`Applied ${t.changes.length} recommended setting${t.changes.length === 1 ? '' : 's'} for ${t.machine.gpu || 'this PC'}.${running}`)
  await loadTuning()
}

function renderTuning(): string {
  const t = S.tuning
  if (!t) return S.checksLoading ? '' : `<div class="card empty">${S.ready ? 'Not checked yet.' : 'Finish setup on the Play page first.'}</div>`
  const rows = t.changes.map(c => row(c.label, c.why, `<span class="chip warn">${esc(tuneValue(c, c.from))} → ${esc(tuneValue(c, c.to))}</span>`)).join('')
  const notes = t.notes.map(n => row('Note', n, '<span class="chip info">Info</span>')).join('')
  const fits = t.changes.length ? '' : row('Your settings', `They fit this PC (${esc(t.tier)}).`, '<span class="chip ok"><span class="dot ok"></span>OK</span>')
  return `${row('This PC', machineLine(t), `<span class="chip info">${esc(t.tier)}</span>`)}${fits}${rows}${notes}
    ${t.changes.length ? `<div class="hstack" style="margin-top:10px"><button class="btn sm primary" data-action="tune-apply">Apply recommended</button></div>` : ''}`
}

/** Settings tuned on another card (copied from a friend's PC) or never tuned: offer the
 * recommendations once for this card. */
/** Hotwire: asks once whether the player will share atlas data (atlas_share.rs). */
async function askAtlasSharing(): Promise<void> {
  if (!S.boot?.atlasSharingActive || S.config.atlasSharing !== undefined) return
  const yes = await confirmDialog(
    'Help finish the controls atlas?',
    'Hotwire is still learning every control situation in GTA VI: vehicles, swimming, shops, minigames and more, so the keyboard and mouse feel right everywhere.\n\n'
      + 'If you say yes, after each session Hotwire sends the situations your game used that it doesn\'t know yet, and any button prompt that had no key to show. That is only control codes and where you were (for example "driving, radio wheel open"), never your own keys. No names, no files, and no IP address is kept.\n\n'
      + 'This is only for improving the launcher. Once every situation\'s controls are built into Hotwire, this feature will be removed, or switched off by default in an update in case it is needed again later.\n\n'
      + 'You can change this any time in Tools → Controls atlas.',
    'Yes, share',
    'No thanks',
  )
  S.config.atlasSharing = yes
  await saveConfig().catch(() => undefined)
  if (S.page === 'tools') render()
}

async function offerTuning(): Promise<void> {
  const t = await loadTuning()
  const gpu = t?.machine.gpu
  if (!t || !gpu || S.config.tunedFor === gpu) return
  if (t.changes.length) {
    const from = S.config.tunedFor ? `These settings were tuned on ${S.config.tunedFor}.` : 'Some of your settings ask more of this PC than it has.'
    const list = t.changes.map(c => `• ${c.label}: ${tuneValue(c, c.from)} → ${tuneValue(c, c.to)}`).join('\n')
    const ok = await confirmDialog(
      'Recommended settings for this PC',
      `${from} Hotwire found ${machineLine(t)}.\n\nRecommended:\n${list}\n\nYou can see and apply these any time in Tools → Recommended for this PC.`,
      'Apply',
      'Not now',
    )
    if (ok) { await applyTuning(t); return }
  }
  S.config.tunedFor = gpu
  await saveConfig().catch(() => undefined)
}

/* Hotwire: picture levels (picture.rs). */

/** settings.ini changes that put a picture level in place: its values, the game's own for the rest. */
function pictureChanges(id: string): Record<string, string> {
  const level = S.pictureLevels.find(l => l.id === id)
  const keys = new Set(S.pictureLevels.flatMap(l => l.settings.map(([k]) => k)))
  const out: Record<string, string> = {}
  for (const k of keys) out[k] = level?.settings.find(([key]) => key === k)?.[1] ?? 'default'
  return out
}

/** The level the game settings are at, or '' for a mix set by hand. */
function currentPicture(): string {
  const keys = new Set(S.pictureLevels.flatMap(l => l.settings.map(([k]) => k)))
  const level = S.pictureLevels.find(l => [...keys].every(k => (S.values[k] ?? 'default') === (l.settings.find(([key]) => key === k)?.[1] ?? 'default')))
  return level?.id ?? ''
}

function pictureRow(): string {
  if (!S.pictureLevels.length || !S.config.paths.dataDir) return ''
  const now = currentPicture()
  const buttons = S.pictureLevels.map((l: PictureLevel) => `<button data-seg="picture" data-value="${esc(l.id)}" aria-pressed="${now === l.id}" data-tip="${esc(l.about)}">${esc(l.label)}</button>`).join('')
  const desc = now ? (S.pictureLevels.find(l => l.id === now)?.about ?? '') : 'Set by hand in Game settings. Pick a level to use its settings.'
  return row('Picture', desc, `<div class="seg">${buttons}</div>`)
}

on.seg.picture = async (_t, value) => {
  if (!S.config.paths.dataDir) return
  try {
    S.values = await invoke<typeof S.values>('save_settings', { dataDir: S.config.paths.dataDir, changes: pictureChanges(value) })
    resetSettingsState()
    const label = S.pictureLevels.find(l => l.id === value)?.label ?? value
    notice(`Picture: ${label}.${S.process?.active ? ' It changes in the running game.' : ''}`)
    if (S.tuning) void loadTuning().then(() => redraw())
  } catch (error) {
    notice(error, true)
  }
  redraw()
}

/** The engine's F10 menu colours (config.rs MENU_ACCENTS). */
const MENU_ACCENTS: [string, string, string][] = [
  ['pink', 'Pink', '#ff4f9a'], ['purple', 'Purple', '#a855f7'], ['blue', 'Blue', '#3b82f6'], ['teal', 'Teal', '#14b8a6'],
  ['green', 'Green', '#22c55e'], ['white', 'White', '#e5e7eb'], ['orange', 'Orange', '#f97316'],
]

const LAUNCH_FIELDS: [keyof LaunchOptions, 'bool' | 'num' | 'select', string, string, [string, string][]?, boolean?][] = [
  ['autoMinimize', 'bool', 'Minimize Hotwire while playing', 'Hotwire gets out of the way when the game starts.'],
  ['discordPresence', 'bool', 'Show in Discord', 'While you play, Discord shows the game on your profile with the mission you\'re on and how long you\'ve played. Needs the Discord app running.'],
  ['minimizeToTray', 'bool', 'Minimize to the system tray', 'While you play, Hotwire waits in the system tray by the clock instead of on the taskbar, and comes back when the game closes. Off: the taskbar.'],
  ['allowTearing', 'bool', 'Allow tearing (no V-Sync)', 'Lowest input delay on screens without G-Sync / FreeSync.'],
  ['asyncCompute', 'bool', 'Async compute', 'Lets the GPU run some work in parallel. Turn off if you see flicker.'],
  ['weatherFix', 'bool', 'Weather fix', 'Fixes the game\'s weather getting stuck.'],
  ['ultrawide', 'bool', 'Ultrawide support', 'Any-resolution and ultrawide picture with a scaled HUD.', undefined, true],
  ['hidePipelineBanner', 'bool', 'Hide the shader banner', 'Hides the "compiling pipelines" note in game.', undefined, true],
  ['lazyPipelines', 'bool', 'Lazy pipelines', 'Builds shaders only when first needed: faster start, more stutter.', undefined, true],
  ['dsHaptics', 'bool', 'DualSense haptics', 'Rumble through the PS5 controller\'s haptic motors.'],
  ['dsTriggerStrength', 'select', 'DualSense trigger strength', '', [['weak', 'Weak'], ['medium', 'Medium'], ['strong', 'Strong']]],
  ['dsLightbar', 'select', 'DualSense light bar', '', [['dynamic', 'Dynamic'], ['static', 'Static'], ['off', 'Off']]],
  ['rt', 'select', 'Ray tracing', 'Hardware ray tracing (needs a DXR card).', [['hardware', 'Hardware']], true],
  ['dlssPreset', 'select', 'DLSS model preset', 'Which DLSS model the upscaler uses.', [['default', 'Default'], ['j', 'J'], ['k', 'K'], ['l', 'L'], ['m', 'M']], true],
  ['subrenderWorkers', 'num', 'Render worker threads', 'How many CPU threads build the frame (5–8).', undefined, true],
  ['streamBudget', 'num', 'Streaming budget (MB)', 'Memory for streamed textures and geometry. Empty is the console\'s own. Lower it for a card with little video memory.'],
  ['cardBudget', 'num', 'Video memory budget (MB)', 'How much of the card the engine plans for. Empty is what Windows reports.'],
]

/** Questions on Tools that the user has opened, so a redraw doesn't fold them back up. */
const faqOpen = new Set<string>()
document.addEventListener('toggle', e => {
  const d = e.target as HTMLDetailsElement
  const id = d instanceof HTMLDetailsElement ? d.dataset.faq : undefined
  if (id) { if (d.open) faqOpen.add(id); else faqOpen.delete(id) }
}, true)

/** Tools → Screens: each display, and which one the game plays on. */
function renderDisplays(): string {
  if (!S.displays.length) return ''
  const kinds: Record<DisplayInfo['kind'], string> = { monitor: 'Monitor', tv: 'TV', projector: 'Projector', laptop: 'Laptop screen' }
  const rows = S.displays.map(d => {
    const facts = [
      kinds[d.kind] ?? 'Screen',
      d.connection,
      `${d.width}×${d.height}${d.refreshHz ? ` at ${Math.round(d.refreshHz)} Hz` : ''}`,
    ]
    if (d.nativeWidth && d.nativeHeight && (d.nativeWidth !== d.width || d.nativeHeight !== d.height)) facts.push(`native ${d.nativeWidth}×${d.nativeHeight}`)
    if (d.hdr != null) facts.push(d.hdr ? 'HDR on' : 'HDR available, off')
    const chip = d.primary ? '<span class="chip ok"><span class="dot ok"></span>Game plays here</span>' : ''
    return row(d.name, facts.join(' · '), chip)
  }).join('')
  return `
    <div class="section-h">Screens</div>
    <div class="small" style="margin:-4px 0 10px">The game opens on your main display. Resolution for your screen (above) compares the two.</div>
    ${rows}`
}

function renderTools(): string {
  const l = S.config.launch as unknown as Record<string, unknown>
  const checks = S.checksLoading
    ? '<div class="card empty">Checking your PC...</div>'
    : S.checks.length
      ? S.checks.map(c => row(c.title, c.detail, `<span class="chip ${c.status === 'ok' ? 'ok' : c.status === 'info' ? 'info' : c.status === 'bad' ? 'bad' : 'warn'}"><span class="dot ${c.status === 'ok' ? 'ok' : c.status === 'bad' ? 'bad' : 'warn'}"></span>${c.status === 'ok' ? 'OK' : c.status === 'bad' ? 'Fix this' : c.status === 'info' ? 'Info' : 'Check'}</span>${c.fix ? `<button class="btn sm" data-action="fix" data-id="${esc(c.id)}">${esc(c.fix)}${c.admin ? ' (admin)' : ''}</button>` : ''}`)).join('')
      : `<div class="card empty">${S.ready ? 'Not checked yet.' : 'Finish setup on the Play page first.'}</div>`
  const paths: [keyof Paths, string, string][] = [
    ['gameDir', 'Game folder', 'The folder with game_scarlett_master.exe.'],
    ['larpExe', 'Engine program', ENGINE_INFO[engine()].exe],
    ['dataDir', 'Data folder', 'Saves and settings.ini.'],
    ['cacheDir', 'Shader cache', 'Compiled shaders. Safe to delete; it rebuilds.'],
    ['bindings', usesHotwireControls() ? 'Key file (hotwire-controls.ini)' : 'Key file (bindings.ini)', usesHotwireControls() ? 'Empty: beside the game.' : 'Empty: found automatically.'],
  ]
  // Both engines are VODKA-based now, so every launch option applies to both.
  const launch = LAUNCH_FIELDS.map(([key, kind, title, desc, opts]) => {
    const tag = ''
    if (kind === 'bool') return row(title, desc, toggle(`launch:${key}`, !!l[key]), tag)
    if (kind === 'select') return row(title, desc, select(`launch:${key}`, String(l[key] ?? ''), opts!.some(o => o[0] === String(l[key])) ? opts! : [...opts!, [String(l[key]), String(l[key])]]), tag)
    return row(title, desc, `<input class="text" style="width:110px" type="number" data-input="launchnum:${key}" value="${l[key] == null ? '' : esc(l[key])}" placeholder="Auto">`, tag)
  }).join('')
  const active = detectActivePreset(S.config.theme)
  const themes = PALETTE_PRESETS.map(p => `<button class="pill" data-action="theme" data-theme="${p.id}" aria-pressed="${p.id === active}" data-tip="${esc(p.tagline)}"><span style="display:inline-block;width:10px;height:10px;border-radius:50%;background:${p.tokens.accent};margin-right:6px;vertical-align:-1px"></span>${esc(p.name)}</button>`).join('')
  const logTail = S.logs.slice(-300).map(lg => `<div${lg.err ? ' class="err"' : ''}>${esc(lg.text)}</div>`).join('')
  return `
    <div class="section-h">Recommended for this PC</div>
    <div class="small" style="margin:-4px 0 10px">Settings for your graphics card's video memory, RAM and screen. Handy after copying settings from another PC.</div>
    ${renderTuning()}

    <div class="section-h">PC check</div>
    <div class="small" style="margin:-4px 0 10px">The usual causes of crashes and low frame rates, with one-click fixes.</div>
    ${checks}
    <div class="hstack" style="margin-top:10px"><button class="btn sm" data-action="checks"${S.ready ? '' : ' disabled'}>${icons.refresh} Check again</button></div>
    ${renderDisplays()}

    ${renderCrashSection()}

    <div class="section-h">Look</div>
    ${row('Theme', 'Colours for Hotwire and the in-game overlays.', `<div class="hstack">${themes}</div>`)}
    ${row('In-game menu colour', 'The highlight on the chosen row in the game\'s F10 menu. Takes effect the next time the game starts.', `<div class="seg">${MENU_ACCENTS.map(([id, name, hex]) => `<button data-seg="menuaccent" data-value="${id}" aria-pressed="${(S.config.menuAccent ?? 'pink') === id}"><span class="swatch" style="background:${hex}"></span>${name}</button>`).join('')}</div>`)}
    ${row('Wanted lights', 'Red and blue police lights flash softly around the edge of Hotwire. Turn off for a still window.', toggle('lights', S.config.policeLights !== false))}
    ${S.boot?.atlasSharingActive ? `
    <div class="section-h">Controls atlas</div>
    ${row('Help finish the controls atlas', 'After each session, send the control situations your game used that Hotwire doesn\'t know yet, and button prompts that had no key to show: control codes and where you were, nothing personal. Only to improve the launcher; removed or switched off once the atlas is complete.', toggle('atlas', S.config.atlasSharing === true))}` : ''}

    <div class="section-h">Folders</div>
    ${paths.map(([key, title, hint]) => row(title, S.config.paths[key] || hint, `${S.paths[key] && !S.paths[key]!.ok && S.config.paths[key] ? '<span class="chip warn">Problem</span>' : ''}<button class="btn sm" data-action="pick" data-key="${key}">${icons.folder} Change</button>${key === 'bindings' && S.config.paths[key] ? `<button class="btn sm ghost" data-action="clear-path" data-key="bindings">Auto</button>` : ''}`)).join('')}
    <div class="hstack" style="margin-top:10px">
      <button class="btn sm ghost" data-action="open-folder" data-which="game">${icons.folder} Game</button>
      <button class="btn sm ghost" data-action="open-folder" data-which="engine">${icons.folder} Engine</button>
      <button class="btn sm ghost" data-action="open-folder" data-which="data">${icons.folder} Data</button>
      <button class="btn sm ghost" data-action="open-folder" data-which="cache">${icons.folder} Shader cache</button>
    </div>

    <div class="section-h">Launch options</div>
    ${launch}

    <div class="section-h">Questions</div>
    <details class="faq" data-faq="nvidia-record"${faqOpen.has('nvidia-record') ? ' open' : ''}>
      <summary>NVIDIA Instant Replay or Record turns itself off in the game</summary>
      <div>The NVIDIA app doesn't recognise Hotwire as a game, so it can only record it through desktop capture. In the game, press <b>Alt+Z</b>, open <b>Instant Replay → Configure video capture</b> (the gear), turn <b>Desktop capture</b> on, then turn Instant Replay on again. Protected video playing on the same PC, like a streaming site or a Discord stream, can still switch recording off. OBS with Game Capture, or Windows' own recorder (<b>Win+Alt+R</b>), also work.</div>
    </details>
    <details class="faq" data-faq="g502"${faqOpen.has('g502') ? ' open' : ''}>
      <summary>Setting up a Logitech G502 for the GTA V Classic + G502 layout</summary>
      <div>Out of the box only its two side buttons reach games. In Logitech G Hub, give the others keys: <b>G6</b> (thumb) 5, <b>G4</b> 6, <b>G5</b> 7, <b>G7</b> 8, <b>G8</b> 9 and <b>G9</b> Esc. Then pick the layout on the Controls page. In game, G6 is Focus (the horn in a car), G4 cover (the radio), G5 quick throw (headlights), G7 the phone, G8 the map and G9 pause.</div>
    </details>

    <div class="section-h">Log</div>
    <div class="log" id="log">${logTail || '<span class="muted">The game\'s log shows up here while it runs.</span>'}</div>
    <div class="hstack" style="margin-top:10px"><button class="btn sm ghost" data-action="open-folder" data-which="logs">${icons.folder} Open logs folder</button><button class="btn sm ghost" data-action="clear-log">Clear</button><button class="btn sm ghost" data-action="credits-again">Show the welcome credits again</button></div>`
}

/* ============================================================================
 * Credits overlay and wanted lights
 * ============================================================================ */
function showWelcomeCredits(): void {
  if (el('welcome-credits')) return
  const layer = document.createElement('div')
  layer.id = 'welcome-credits'
  layer.className = 'welcome-credits'
  layer.setAttribute('role', 'dialog')
  layer.innerHTML = `<div class="welcome-credits-scroll">${renderCredits(true)}</div>`
  el('app')!.appendChild(layer)
  layer.querySelector<HTMLButtonElement>('[data-action="credits-continue"]')?.focus({ preventScroll: true })
}

function applyLights(): void {
  let layer = el('police-lights')
  if (S.config.policeLights === false) { layer?.remove(); return }
  if (!layer) {
    layer = document.createElement('div')
    layer.id = 'police-lights'
    layer.className = 'police-lights'
    layer.setAttribute('aria-hidden', 'true')
    layer.innerHTML = '<span class="pl-edge pl-left"></span><span class="pl-edge pl-right"></span><span class="pl-edge pl-top"></span><span class="pl-edge pl-bottom"></span>'
    document.body.appendChild(layer)
  }
}

/* ============================================================================
 * Actions
 * ============================================================================ */
on.action['notice-close'] = () => notice()
on.action.page = t => goto((t.dataset.page as PageId) ?? 'play')
on.action['win-min'] = () => getCurrentWindow().minimize()
on.action['win-max'] = () => getCurrentWindow().toggleMaximize()
on.action['win-close'] = async () => {
  if ((settingsDirty() || controlsDirty()) && !(await confirmDialog('Unsaved changes', 'Some game settings or controls are changed but not saved. Close anyway and lose them?', 'Close anyway'))) return
  await getCurrentWindow().close()
}
on.action.pick = t => pickPath(t.dataset.key as keyof Paths)
on.action['clear-path'] = async t => { S.config.paths[t.dataset.key as keyof Paths] = ''; forgetControls(); await saveConfig(); await refreshReady(); render() }
on.action.play = () => startProcess('play')
on.action.shaders = () => startProcess('shaders')
on.action.stop = async () => { try { await invoke('stop_process') } catch (error) { notice(error, true) } }
on.action.link = async t => { try { await invoke('open_link', { name: t.dataset.link ?? '' }) } catch (error) { notice(error, true) } }
on.action['open-link'] = on.action.link
on.action['open-folder'] = async t => { try { await invoke('open_folder', { config: S.config, which: t.dataset.which ?? '' }) } catch (error) { notice(error, true) } }
on.action['credits-continue'] = async () => {
  const layer = el('welcome-credits')
  if (layer) { layer.classList.add('is-leaving'); window.setTimeout(() => layer.remove(), 260) }
  S.config.creditsSeen = true
  await saveConfig()
  void askAtlasSharing()
}
on.action['credits-again'] = () => showWelcomeCredits()
on.action.checks = () => runChecks()
on.action['nvheap-apply'] = async () => {
  if (nvHeapBusy) return
  nvHeapBusy = true
  render()
  try {
    const before = S.nvHeap
    S.nvHeap = await invoke<NvHeap>('nv_heap_apply', { config: S.config })
    if (S.nvHeap.done) notice(`NVIDIA: ${S.nvHeap.heapMib} MiB shader heap and Hotwire's own shader cache are set. They take effect the next time the game starts.`)
    else if (before && S.nvHeap.heapMib === before.heapMib && S.nvHeap.cacheOwn === before.cacheOwn) notice('Nothing changed: the Admin prompt was declined, or the driver refused. Try again, or Dismiss.', true)
    else notice(`NVIDIA: the shader heap is ${S.nvHeap.heapMib} MiB now.`)
  } catch (error) {
    notice(error, true)
  }
  nvHeapBusy = false
  render()
}

on.action['nvheap-dismiss'] = async () => {
  S.config.nvHeapDismissed = true
  await saveConfig().catch(() => undefined)
  render()
}

on.action['tune-scan'] = async () => {
  tuningBusy = true
  redraw()
  await loadTuning()
  redraw()
}
on.action.mode = async t => {
  const next = t.dataset.value === 'easy'
  if (next === easy()) return
  S.config.easyMode = next
  await saveConfig().catch(() => undefined)
  notice(next ? 'Easy mode: just the basics. Switch to Advanced in the sidebar for every setting and tool.' : 'Advanced mode: every setting and tool.')
  render()
}
on.action['tune-apply'] = async () => {
  if (!S.tuning?.changes.length) return
  try { await applyTuning(S.tuning) } catch (error) { notice(error, true) }
  redraw()
}
on.action.fix = async t => {
  // The resolution is the launcher's own setting: set it here.
  const check = S.checks.find(c => c.id === t.dataset.id)
  if (check?.id === 'resolution' && check.value) {
    S.config.launch.resolution = check.value
    await saveConfig()
    notice(`Resolution set to ${check.value.replace('x', '×')}. It applies the next time the game starts.`)
    await runChecks()
    return
  }
  try {
    const msg = await invoke<string>('pc_fix', { config: S.config, id: t.dataset.id ?? '' })
    notice(msg)
  } catch (error) {
    notice(error, true)
  }
  await runChecks()
}
on.action['clear-log'] = () => { S.logs = []; redraw() }
on.action.theme = async t => {
  S.config.theme = buildThemeForPreset((t.dataset.theme ?? 'ember') as Parameters<typeof buildThemeForPreset>[0])
  applyTheme(S.config.theme)
  await saveConfig()
  redraw()
}
on.seg.menuaccent = async (_t, value) => { S.config.menuAccent = value; await saveConfig(); redraw() }
on.toggle.atlas = async t => { S.config.atlasSharing = (t as HTMLInputElement).checked; await saveConfig() }
on.toggle.lights = async t => { S.config.policeLights = (t as HTMLInputElement).checked; applyLights(); await saveConfig() }
on.toggle.launch = async (t, _v, key) => {
  ;(S.config.launch as unknown as Record<string, unknown>)[key] = (t as HTMLInputElement).checked
  await saveConfig()
}
on.seg.launch = async (_t, value, key) => {
  ;(S.config.launch as unknown as Record<string, unknown>)[key] = value
  await saveConfig()
  redraw()
}
on.select.launch = async (_t, value, key) => {
  ;(S.config.launch as unknown as Record<string, unknown>)[key] = value
  await saveConfig()
}
on.input.launchnum = async (_t, value, key) => {
  const n = value.trim() === '' ? null : Number(value)
  if (n !== null && !Number.isFinite(n)) return
  ;(S.config.launch as unknown as Record<string, unknown>)[key] = key === 'subrenderWorkers' ? Math.min(8, Math.max(5, n ?? 8)) : n
  try { await saveConfig() } catch { /* shown */ }
}
on.action['import-saves'] = async t => {
  const dir = t.dataset.dir ?? ''
  if (!(await confirmDialog('Import saves', `Copy the story saves from\n${dir}\ninto ${ENGINE_INFO[engine()].name}'s data folder? The saves there now are backed up first.`, 'Import'))) return
  try {
    notice(await invoke<string>('import_saves', { source: dir, dataDir: S.config.paths.dataDir }))
  } catch (error) {
    notice(error, true)
  }
  void findSaves()
  void loadSlots()
}
on.action['saves-browse'] = async () => {
  const picked = await open({ directory: true, multiple: false, title: 'Select another launcher\'s folder (or its data folder)' })
  if (typeof picked === 'string' && picked) await findSaves(picked)
}
on.action['saves-refresh'] = () => findSaves()
on.action['rt-refresh'] = () => refreshRuntimes()
async function installRuntimes(id: string | null): Promise<void> {
  runtimesBusy = true
  redraw()
  try {
    S.packages = await invoke<Package[]>('install_runtimes', { larpExe: S.config.paths.larpExe, id })
    notice('Files downloaded and checked.')
  } catch (error) {
    notice(error, true)
  }
  runtimesBusy = false
  S.runtimeProgress = undefined
  redraw()
}
on.action['rt-install'] = t => installRuntimes(t.dataset.id ?? null)
on.action['rt-install-all'] = () => installRuntimes(null)
on.action['rt-install-needed'] = async () => {
  if (!S.packages.some(p => neededRuntimes().has(p.id) && p.status !== 'Verified')) { await refreshRuntimes(); notice('Everything your settings need is here.'); return }
  await installNeeded()
}

async function startProcess(kind: 'play' | 'shaders'): Promise<void> {
  if (!S.ready) { notice('Finish the setup steps first.', true); return }
  if (settingsDirty() && !(await confirmDialog('Unsaved game settings', 'Some game settings are changed but not saved. Start without them?', 'Start anyway'))) return
  try {
    S.fps = null
    S.frameMs = null
    await invoke<void>('start_process', { config: S.config, kind, changes: {} })
  } catch (error) {
    notice(error, true)
  }
}

/* ============================================================================
 * Events
 * ============================================================================ */
function wireEvents(): void {
  const app = el('app')!
  app.addEventListener('click', async event => {
    const target = event.target as HTMLElement
    const button = target.closest<HTMLElement>('[data-action],[data-seg]')
    if (!button) return
    if (button.tagName === 'A') event.preventDefault()
    try {
      if (button.dataset.seg) await dispatch('seg', button.dataset.seg, button, button.dataset.value ?? '')
      else await dispatch('action', button.dataset.action!, button, button.dataset.value ?? '')
    } catch (error) {
      notice(error, true)
    }
  })
  app.addEventListener('change', async event => {
    const t = event.target as HTMLInputElement
    try {
      if (t.dataset.toggle) await dispatch('toggle', t.dataset.toggle, t, t.checked ? '1' : '0')
      else if (t.dataset.select) await dispatch('select', t.dataset.select, t, t.value)
      else if (t.dataset.input && t.type !== 'range' && t.type !== 'text' && t.type !== 'search') await dispatch('input', t.dataset.input, t, t.value)
    } catch (error) {
      notice(error, true)
    }
  })
  app.addEventListener('input', async event => {
    const t = event.target as HTMLInputElement
    if (!t.dataset.input || t.type === 'number') return
    try { await dispatch('input', t.dataset.input, t, t.value) } catch (error) { notice(error, true) }
  })
  // Controls page: keys and mouse buttons go to a waiting Change first.
  window.addEventListener('keydown', e => { if (captureKey(e)) return; padUsed(false) }, true)
  window.addEventListener('mousedown', e => { captureMouse(e) }, true)
  window.addEventListener('wheel', e => { captureWheel(e) }, { capture: true, passive: false })
  window.addEventListener('contextmenu', e => { if ((e.target as HTMLElement | null)?.closest('.ed-capture')) e.preventDefault() }, true)
  window.addEventListener('auxclick', e => { if (e.button === 3 || e.button === 4) e.preventDefault() }, true)
  window.addEventListener('mousemove', () => padUsed(false))
}

/* ============================================================================
 * Controller navigation: D-pad / left stick move, A presses, B goes back,
 * LB / RB switch pages.
 * ============================================================================ */
function padUsed(on: boolean): void {
  document.body.classList.toggle('pad', on)
}
function focusables(): HTMLElement[] {
  const root = el('welcome-credits') ?? document.querySelector('.dialog-back') ?? document
  return [...root.querySelectorAll<HTMLElement>('button:not([disabled]),select,input:not([type=hidden]),[tabindex="0"]')].filter(e => e.offsetParent !== null)
}
function moveFocus(dx: number, dy: number): void {
  const items = focusables()
  const cur = document.activeElement as HTMLElement | null
  if (!cur || !items.includes(cur)) { items[0]?.focus(); return }
  const r = cur.getBoundingClientRect()
  const cx = r.left + r.width / 2
  const cy = r.top + r.height / 2
  let best: HTMLElement | null = null
  let bestScore = Infinity
  for (const it of items) {
    if (it === cur) continue
    const b = it.getBoundingClientRect()
    const x = b.left + b.width / 2 - cx
    const y = b.top + b.height / 2 - cy
    const along = dx ? x * dx : y * dy
    if (along <= 4) continue
    const across = dx ? Math.abs(y) : Math.abs(x)
    const score = along + across * 2.5
    if (score < bestScore) { bestScore = score; best = it }
  }
  if (best) { best.focus(); best.scrollIntoView({ block: 'nearest' }) }
}
function pollPad(): void {
  const prev = new Map<number, boolean>()
  let lastMove = 0
  const tick = () => {
    const pad = [...(navigator.getGamepads?.() ?? [])].find(p => p && p.connected)
    if (pad && document.hasFocus()) {
      const pressed = (i: number) => !!pad.buttons[i]?.pressed
      const edge = (i: number) => { const now = pressed(i); const was = prev.get(i) ?? false; prev.set(i, now); return now && !was }
      const ax = pad.axes[0] ?? 0
      const ay = pad.axes[1] ?? 0
      const now = performance.now()
      let dx = 0
      let dy = 0
      if (pressed(14) || ax < -0.6) dx = -1
      else if (pressed(15) || ax > 0.6) dx = 1
      else if (pressed(12) || ay < -0.6) dy = -1
      else if (pressed(13) || ay > 0.6) dy = 1
      if ((dx || dy) && now - lastMove > 170) { lastMove = now; padUsed(true); moveFocus(dx, dy) }
      if (!dx && !dy) lastMove = 0
      if (edge(0)) { padUsed(true); (document.activeElement as HTMLElement | null)?.click() }
      if (edge(1)) {
        padUsed(true)
        const back = document.querySelector<HTMLButtonElement>('.dialog-back button[data-r="0"]')
        if (back) back.click()
        else if (S.page !== 'play') void goto('play')
      }
      const order = PAGES.map(p => p.id)
      if (edge(4)) { padUsed(true); void goto(order[(order.indexOf(S.page) + order.length - 1) % order.length]) }
      if (edge(5)) { padUsed(true); void goto(order[(order.indexOf(S.page) + 1) % order.length]) }
    }
    requestAnimationFrame(tick)
  }
  requestAnimationFrame(tick)
}

/* ============================================================================
 * Start
 * ============================================================================ */
function liveTick(): void {
  if (!S.process?.active) return
  const line = el('run-line')
  if (line) line.textContent = `${S.startedAt ? formatDuration(Date.now() - S.startedAt) : ''}${S.fps != null ? ` · ${S.fps.toFixed(0)} fps` : ''}`
  const t = el('live-time')
  if (t && S.startedAt) t.textContent = formatDuration(Date.now() - S.startedAt)
  const f = el('live-fps')
  if (f) f.textContent = S.fps != null ? S.fps.toFixed(0) : '—'
  const m = el('live-ms')
  if (m) m.textContent = S.frameMs != null ? `${S.frameMs.toFixed(1)} ms` : '—'
}

async function main(): Promise<void> {
  mountShell()
  setRenderer(render)
  const boot = await invoke<Bootstrap>('bootstrap')
  S.boot = boot
  S.config = boot.config
  S.definitions = boot.definitions
  if (S.config.easyMode === undefined) {
    // New installs start in Easy mode; an existing setup keeps the full launcher.
    S.config.easyMode = !S.config.creditsSeen
    void saveConfig().catch(() => undefined)
  }
  applyTheme(S.config.theme)
  applyLights()
  wireEvents()
  if (boot.notice) notice(boot.notice, true)
  await Promise.all([
    listen<ProcessStatus>('process-status', ({ payload }) => {
      const was = !!S.process?.active
      S.process = payload
      if (payload.active && !was) { S.startedAt = Date.now(); S.fps = null; S.frameMs = null }
      if (!payload.active) {
        S.startedAt = null
        if (payload.crash) showCrash(payload.crash)
        else if (payload.message) notice(payload.message, payload.failed)
        if (was && payload.kind === 'play') void loadCrashes()
        if (was) { resetSettingsState(); forgetControls(); if (S.page === 'settings') void loadSettings(true).then(render) }
      }
      render()
    }),
    // What was chosen in the game's F10 menu for after it closed (next.rs): the launcher has saved
    // the options already; Restart plays again.
    listen<{ restart: boolean, vsync: boolean | null, tearing: boolean | null }>('hotwire-next', ({ payload }) => {
      if (payload.vsync !== null) S.config.launch.vsync = payload.vsync
      if (payload.tearing !== null) S.config.launch.allowTearing = payload.tearing
      render()
      if (payload.restart) void startProcess('play')
    }),
    listen<LogLine[]>('process-log', ({ payload }) => {
      ingestLog(payload)
      const log = el('log')
      if (log && S.page === 'tools') {
        for (const l of payload) {
          const d = document.createElement('div')
          d.textContent = l.text
          log.appendChild(d)
        }
        log.scrollTop = log.scrollHeight
      }
    }),
    listen<RuntimeProgress>('runtime-progress', ({ payload }) => {
      S.runtimeProgress = payload
      if (S.page === 'mods') redraw()
    }),
  ])
  void getCurrentWebview().onDragDropEvent(event => {
    const p = event.payload
    if (p.type === 'over' || p.type === 'enter') setDragOver(true)
    else if (p.type === 'leave') setDragOver(false)
    else if (p.type === 'drop') {
      setDragOver(false)
      const files = p.paths.filter(f => /\.(asi|zip)$/i.test(f))
      if (!files.length || !S.ready) return
      if (S.page !== 'mods') void goto('mods')
      void importFiles(files)
    }
  }).catch(() => undefined)
  await refreshReady()
  render()
  if (!S.config.creditsSeen) showWelcomeCredits()
  else void whatsNew().finally(() => { void askAtlasSharing() })
  window.addEventListener('hotwire:paths-changed', () => { void refreshReady().then(() => render()) })
  invoke<Hardware>('hardware_info')
    .then(h => { S.hardware = h; if (S.page === 'play') render() })
    .catch(() => undefined)
    .finally(() => { void autoCheck() })
  void invoke<PictureLevel[]>('picture_levels').then(l => { S.pictureLevels = l; if (S.page === 'play') render() }).catch(() => undefined)
  if (S.config.paths.dataDir) void loadSettings().then(() => { if (S.page === 'play') render(); if (S.ready && S.config.creditsSeen) void offerTuning() })
  void loadNvHeap()
  void loadSteam()
  void loadCrashes()
  window.setInterval(liveTick, 1000)
  pollPad()
}

void main().catch(error => {
  document.body.innerHTML = `<div style="padding:30px;font-family:system-ui;color:#fff;background:#111;height:100%"><h2>Hotwire couldn't start</h2><pre style="white-space:pre-wrap">${esc(errorText(error))}</pre></div>`
})
