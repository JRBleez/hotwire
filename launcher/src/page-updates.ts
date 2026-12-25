/* Hotwire: the Updates page. Hotwire's own engine comes with Hotwire; VODKA (the backup) is
 * downloaded, updated and rolled back from its official releases. */
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { open } from '@tauri-apps/plugin-dialog'
import { S, ENGINE_INFO, confirmDialog, easy, engine, esc, icons, notice, on, redraw, row, saveConfig, toggle } from './core'
import type { EngineId, Paths } from './types'

interface Installed {
  found: boolean
  dir: string | null
  exe: string | null
  version: string | null
  buildLine: string | null
  previous: string | null
  canRollBack: boolean
}

interface ReleaseAsset { name: string; url: string; bytes: number }

interface Release {
  engine: EngineId
  version: string
  tag: string
  title: string
  published: string
  notes: string
  page: string
  testBuild: boolean
  source: string
  full: ReleaseAsset
}

interface EngineState {
  installed?: Installed
  latest?: Release
  error?: string
  checking: boolean
  busy: string
  showNotes: boolean
}

// Hotwire: one engine (its own, updated with Hotwire). VODKA is credited, no longer offered.
const ENGINES: EngineId[] = ['hotwire']
/** Engines with releases online. Hotwire's engine ships inside Hotwire's own package. */
const ONLINE: EngineId[] = []
const state: Record<EngineId, EngineState> = {
  hotwire: { checking: false, busy: '', showNotes: false },
  vodka: { checking: false, busy: '', showNotes: false },
}
let checkedOnce = false

/* ---------------------------------------------- Hotwire itself (hotwire_update.rs) */

interface HotwireUpdate {
  current: string
  latest: string
  available: boolean
  name: string
  page: string
  notes: string
  published: string
  bytes: number | null
  blocked: string | null
}

const hw: { info?: HotwireUpdate, error?: string, checking: boolean, installing: boolean, progress?: { message: string, bytes: number, total: number | null }, showNotes: boolean } =
  { checking: false, installing: false, showNotes: false }

async function checkHotwire(): Promise<void> {
  hw.checking = true
  redraw()
  try {
    hw.info = await invoke<HotwireUpdate>('hotwire_update_check')
    hw.error = undefined
  } catch (error) {
    hw.error = String(error)
  }
  hw.checking = false
  redraw()
}

void listen<{ stage: string, message: string, bytes: number, total: number | null }>('hotwire-update-progress', e => {
  hw.progress = e.payload
  redraw()
})

function hotwireReleaseCard(): string {
  const info = hw.info
  const current = S.boot?.appVersion ?? info?.current ?? ''
  let status = '<span class="chip">Not checked</span>'
  if (hw.checking) status = '<span class="chip">Checking…</span>'
  else if (hw.error) status = '<span class="chip warn" data-tip="' + esc(hw.error) + '">Couldn\'t check</span>'
  else if (info?.available) status = `<span class="chip warn">${esc(info.latest)} available</span>`
  else if (info) status = '<span class="chip ok">Up to date</span>'
  const busy = hw.installing || !!S.process?.active
  const buttons: string[] = []
  if (info?.available && !info.blocked) {
    buttons.push(`<button class="btn sm primary" data-action="hw-update"${busy ? ' disabled' : ''}>${icons.refresh} Update to ${esc(info.latest)}</button>`)
  }
  if (info?.notes) buttons.push(`<button class="btn sm ghost" data-action="hw-notes">${hw.showNotes ? 'Hide' : 'What\'s new'}</button>`)
  if (info?.page) buttons.push(`<button class="btn sm ghost" data-action="eng-page" data-url="${esc(info.page)}" data-tip="Open the release on GitHub">Release page</button>`)
  const p = hw.progress
  const pct = p?.total ? Math.round((p.bytes / p.total) * 100) : null
  const progress = hw.installing
    ? `<div class="upd-progress"><div class="bar"><span style="width:${pct ?? 100}%" class="${pct == null ? 'indeterminate' : ''}"></span></div><div class="small">${esc(p ? `${p.message}${pct != null ? ` · ${pct}%` : ''}` : 'Starting…')}</div></div>`
    : ''
  return `
    <div class="card upd-card active">
      <div class="upd-head">
        <div>
          <div class="upd-title">Hotwire</div>
          <div class="small">The launcher and its engine, updated together from Hotwire's GitHub releases. Settings, saves, your key file and mods stay as they are.</div>
        </div>
        ${status}
      </div>
      <div class="upd-grid">
        <div><span>Installed</span><b>${esc(__HOTWIRE_EDIT__ && __HOTWIRE_EDIT__ !== current ? `${__HOTWIRE_EDIT__} (test build)` : current)}</b></div>
        <div><span>Newest</span><b>${esc(info?.latest ?? '—')}</b>${info?.published ? `<div class="small">${esc(formatDate(info.published))}</div>` : ''}</div>
      </div>
      ${info?.blocked && info.available ? `<div class="small warn-text">${esc(info.blocked)}</div>` : ''}
      ${progress}
      ${buttons.length ? `<div class="hstack upd-actions">${buttons.join('')}</div>` : ''}
      ${hw.showNotes && info?.notes ? `<pre class="upd-notes">${esc(plainNotes(info.notes))}</pre>` : ''}
    </div>`
}

on.action['hw-notes'] = () => { hw.showNotes = !hw.showNotes; redraw() }

on.action['hw-update'] = async () => {
  if (!hw.info?.available || hw.installing) return
  if (S.process?.active) { notice('Close the game first, then update.', true); return }
  const ok = await confirmDialog(
    `Update to Hotwire ${hw.info.latest}`,
    'Hotwire downloads the new version, checks it against its published checksum, replaces itself and its engine in this folder, and starts again. Settings, saves, your key file, mods and the Steam entry stay as they are. The first game start afterwards may rebuild some shaders.',
    'Update and restart',
  )
  if (!ok) return
  hw.installing = true
  hw.progress = undefined
  redraw()
  try {
    await invoke('hotwire_update_install')
  } catch (error) {
    notice(error, true)
  }
  hw.installing = false
  redraw()
}

/* ------------------------------------------------------------------ data */

const gpu = (): string => S.hardware?.gpu ?? ''
const includeTest = (): boolean => !!S.config.includeTestBuilds

/** The program path Hotwire has for an engine (the active one's, or the one kept for the other). */
function exeFor(id: EngineId): string {
  return id === engine() ? S.config.paths.larpExe : (S.config.enginePaths?.[id]?.larpExe ?? '')
}

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

function versionKey(v: string | null | undefined): number[] | null {
  const m = /(\d+)\.(\d+)\.(\d+)(?:-(alpha|beta|rc|pre|test)\.?(\d+)?)?/i.exec(v ?? '')
  if (!m) return null
  const word = (m[4] ?? '').toLowerCase()
  const rank = !m[4] ? 9 : word === 'alpha' ? 1 : word === 'beta' ? 2 : word === 'rc' ? 3 : 0
  return [+m[1], +m[2], +m[3], rank, m[5] ? +m[5] : 0]
}

function newer(a: string | null | undefined, b: string | null | undefined): boolean {
  const ka = versionKey(a)
  const kb = versionKey(b)
  if (!ka || !kb) return false
  for (let i = 0; i < ka.length; i++) if (ka[i] !== kb[i]) return ka[i] > kb[i]
  return false
}

type Status = 'missing' | 'update' | 'current' | 'unknown' | 'bundled'

function statusOf(id: EngineId): Status {
  const st = state[id]
  const inst = st.installed
  if (!inst?.found) return 'missing'
  if (!ONLINE.includes(id)) return 'bundled'
  if (st.latest && (!inst.version || newer(st.latest.version, inst.version))) return inst.version ? 'update' : 'unknown'
  return st.latest ? 'current' : 'unknown'
}

async function readInstalled(id: EngineId): Promise<void> {
  try {
    let exe = exeFor(id)
    // Hotwire's engine not set up yet: look at the one bundled beside Hotwire.exe.
    if (!exe && id === 'hotwire') exe = (await invoke<Paths>('engine_defaults', { engine: id, exe: '' })).larpExe
    state[id].installed = await invoke<Installed>('engine_installed', { engine: id, exe, gpu: gpu() })
  } catch (error) {
    state[id].installed = undefined
    state[id].error = errorText(error)
  }
}

async function findLatest(id: EngineId): Promise<void> {
  const st = state[id]
  st.checking = true
  st.error = undefined
  if (S.page === 'updates') redraw()
  try {
    st.latest = await invoke<Release>('engine_latest', { engine: id, gpu: gpu(), includeTest: includeTest() })
  } catch (error) {
    st.latest = undefined
    st.error = errorText(error)
  }
  st.checking = false
}

/** Reads what's installed for both engines and asks GitHub for the newest releases. */
export async function refreshUpdates(checkOnline = true): Promise<void> {
  await Promise.all(ENGINES.map(readInstalled))
  if (S.page === 'updates') redraw()
  if (checkOnline) {
    checkedOnce = true
    await Promise.all(ONLINE.map(findLatest))
  }
  afterChange()
}

/** At start: check quietly if the user wants that, and point at the Updates page when there's news. */
export async function autoCheck(): Promise<void> {
  if (S.config.autoCheckUpdates === false) {
    await refreshUpdates(false)
    return
  }
  await checkHotwire()
  if (hw.info?.available) notice(`Hotwire ${hw.info.latest} is out. Open Updates to install it.`)
  await refreshUpdates(true)
  const id = engine()
  const s = statusOf(id)
  if (s === 'update') notice(`${ENGINE_INFO[id].name} ${state[id].latest?.version} is out. Open Updates to install it.`)
}

function afterChange(): void {
  redraw()
}

/** Shown on the Updates nav button: the active engine needs attention. */
export function updatesBadge(): number {
  const s = statusOf(engine())
  return (s === 'update' ? 1 : 0) + (hw.info?.available ? 1 : 0)
}

/** A chip for the Play page. */
export function updateChip(): string {
  if (hw.info?.available) return `<button class="chip warn chip-btn" data-action="page" data-page="updates" data-tip="Open Updates">Hotwire ${esc(hw.info.latest)} available</button>`
  const id = engine()
  const s = statusOf(id)
  if (s === 'update') return `<button class="chip warn chip-btn" data-action="page" data-page="updates" data-tip="Open Updates">${esc(ENGINE_INFO[id].name)} ${esc(state[id].latest!.version)} available</button>`
  return ''
}

/* ---------------------------------------------------------------- render */

function formatDate(iso: string): string {
  const d = new Date(iso)
  return Number.isNaN(d.getTime()) ? '' : d.toLocaleDateString(undefined, { month: 'short', day: 'numeric', year: 'numeric' })
}

function size(bytes: number): string {
  return bytes >= 1073741824 ? `${(bytes / 1073741824).toFixed(1)} GB` : `${Math.max(1, Math.round(bytes / 1048576))} MB`
}

/** Release notes as plain text: headings, bold, code marks and links simplified. */
function plainNotes(md: string): string {
  return md
    .replace(/^#{1,6}\s*/gm, '')
    .replace(/\*\*|__|`/g, '')
    .replace(/^\s*[-*]\s+/gm, '• ')
    .replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
    .replace(/\n{3,}/g, '\n\n')
    .trim()
}

function progressLine(id: EngineId): string {
  const st = state[id]
  if (!st.busy) return ''
  const p = S.runtimeProgress?.id === `engine-${id}` ? S.runtimeProgress : undefined
  const pct = p?.total ? Math.round((p.bytes / p.total) * 100) : null
  const text = p ? `${p.message}${pct != null ? ` · ${pct}%` : p.bytes ? ` · ${size(p.bytes)}` : ''}` : st.busy
  return `<div class="upd-progress"><div class="bar"><span style="width:${pct ?? 100}%" class="${pct == null ? 'indeterminate' : ''}"></span></div><div class="small">${esc(text)}</div></div>`
}

/** Hotwire's engine: what's installed. It updates together with Hotwire. */
function hotwireCard(): string {
  const id: EngineId = 'hotwire'
  const inst = state[id].installed
  const active = id === engine()
  const configured = !!exeFor(id)
  const have = inst?.found ? (inst.version ? `v${inst.version}` : 'Installed (version unknown)') : 'Not found'
  const base = /\(VODKA ([^)]+)\)/.exec(inst?.buildLine ?? '')?.[1]
  const buttons: string[] = []
  if (inst?.found && !configured) {
    buttons.push(`<button class="btn sm primary" data-action="eng-bundled" data-tip="Point Hotwire at the engine that came with it"${S.process?.active ? ' disabled' : ''}>${icons.play} Use it</button>`)
  }
  if (!inst?.found) {
    buttons.push(`<button class="btn sm ghost" data-action="eng-locate" data-engine="${id}" data-tip="Point Hotwire at hotwire-core.exe"${S.process?.active ? ' disabled' : ''}>${icons.folder} Find hotwire-core.exe</button>`)
  }
  return `
    <div class="card upd-card${active ? ' active' : ''}">
      <div class="upd-head">
        <div>
          <div class="upd-title">Hotwire engine ${active ? '<span class="chip ok">In use</span>' : ''}</div>
          <div class="small">hotwire-core · based on VODKA by skuza, with quality-of-life features from LarpCity and Hotwire's own</div>
        </div>
        ${inst?.found ? '<span class="chip ok">Comes with Hotwire</span>' : '<span class="chip warn">Missing</span>'}
      </div>
      <div class="upd-grid">
        <div><span>Installed</span><b>${esc(have)}</b>${inst?.dir ? `<div class="small mono">${esc(inst.dir)}</div>` : ''}</div>
        <div><span>Based on</span><b>${base ? `VODKA ${esc(base)}` : '—'}</b><div class="small">${esc(inst?.buildLine ?? '')}</div></div>
      </div>
      ${inst?.found ? '' : '<div class="small warn-text">The engine folder next to Hotwire.exe is missing. Unzip the whole Hotwire package again (Hotwire.exe and its engine folder together).</div>'}
      ${buttons.length ? `<div class="hstack upd-actions">${buttons.join('')}</div>` : ''}
    </div>`
}

function engineCard(id: EngineId): string {
  if (id === 'hotwire') return hotwireCard()
  const info = ENGINE_INFO[id]
  const st = state[id]
  const inst = st.installed
  const rel = st.latest
  const status = statusOf(id)
  const active = id === engine()
  const gameRunning = !!S.process?.active
  const anyBusy = ENGINES.some(e => state[e].busy)
  const dis = gameRunning || anyBusy ? ' disabled' : ''

  const have = inst?.found ? (inst.version ? `v${inst.version}` : 'Installed (version unknown)') : 'Not downloaded'
  const where = inst?.dir ? `<div class="small mono">${esc(inst.dir)}</div>` : ''

  let latestText = '—'
  if (st.checking) latestText = 'Checking...'
  else if (rel) latestText = `v${rel.version}${rel.testBuild ? ' · test build' : ''}`
  const latestSub = rel ? `${esc(rel.title)}${rel.published ? ` · ${esc(formatDate(rel.published))}` : ''}` : st.error && !st.checking ? `<span class="warn-text">${esc(st.error)}</span>` : ''

  const chip = {
    missing: '<span class="chip">Not downloaded</span>',
    bundled: '<span class="chip ok">Comes with Hotwire</span>',
    update: '<span class="chip warn">Update available</span>',
    current: '<span class="chip ok">Up to date</span>',
    unknown: st.checking ? '<span class="chip">Checking...</span>' : '<span class="chip">Not checked</span>',
  }[status]

  const buttons: string[] = []
  if (status === 'missing') {
    buttons.push(`<button class="btn sm primary" data-action="eng-download" data-engine="${id}" data-tip="Pick a folder; Hotwire makes a Vodka folder inside it"${dis || (!rel ? ' disabled' : '')}>${icons.download} Download${rel ? ` v${esc(rel.version)}` : ''}</button>`)
    buttons.push(`<button class="btn sm ghost" data-action="eng-locate" data-engine="${id}" data-tip="Already have it? Point Hotwire at ${esc(info.exe)}"${dis}>${icons.folder} I already have it</button>`)
  } else {
    if (status === 'update' || status === 'unknown' && rel) {
      const asset = rel?.full
      buttons.push(`<button class="btn sm primary" data-action="eng-update" data-engine="${id}" data-tip="Downloads ${asset ? esc(asset.name) + ' (' + size(asset.bytes) + ')' : 'the new version'}, checks it, keeps the current version for roll back"${dis}>${icons.download} Update to v${esc(rel!.version)}</button>`)
    }
    if (inst?.canRollBack) {
      buttons.push(`<button class="btn sm ghost" data-action="eng-rollback" data-engine="${id}" data-tip="Go back to ${esc(inst.previous ?? 'the earlier version')}. You can switch forward again the same way."${dis}>${icons.refresh} Roll back</button>`)
    }
  }
  if (rel?.page) buttons.push(`<button class="btn sm ghost" data-action="eng-page" data-url="${esc(rel.page)}" data-tip="Open the release on GitHub">Release page</button>`)
  if (rel?.notes) buttons.push(`<button class="btn sm ghost" data-action="eng-notes" data-engine="${id}" aria-expanded="${st.showNotes}">${st.showNotes ? 'Hide' : "What's new"}</button>`)

  const rollNote = inst?.canRollBack && inst.previous ? `<div class="small">Kept for roll back: ${esc(inst.previous)}</div>` : ''
  const notes = st.showNotes && rel?.notes ? `<pre class="upd-notes">${esc(plainNotes(rel.notes))}</pre>` : ''

  return `
    <div class="card upd-card${active ? ' active' : ''}">
      <div class="upd-head">
        <div>
          <div class="upd-title">${esc(info.name)} <span class="chip">Backup</span> ${active ? '<span class="chip ok">In use</span>' : ''}</div>
          <div class="small">By skuza · github.com/skuza-oss/vodka</div>
        </div>
        ${chip}
      </div>
      <div class="upd-grid">
        <div><span>Installed</span><b>${esc(have)}</b>${where}</div>
        <div><span>Newest</span><b>${esc(latestText)}</b><div class="small">${latestSub}</div></div>
      </div>
      ${rollNote}
      ${progressLine(id)}
      <div class="hstack upd-actions">${buttons.join('')}</div>
      ${notes}
    </div>`
}

export function renderUpdates(): string {
  if (!checkedOnce && !ONLINE.some(e => state[e].checking)) void refreshUpdates(true)
  if (!hw.info && !hw.error && !hw.checking) void checkHotwire()
  const running = S.process?.active ? '<div class="small warn-text" style="margin-bottom:10px">Close the game to install updates.</div>' : ''
  if (easy()) {
    return `
    <p class="lead">Hotwire and its engine update together. Your settings, saves, controls and mods stay as they are.</p>
    ${running}
    ${hotwireReleaseCard()}
    <div class="hstack" style="margin:4px 0 4px">
      <button class="btn sm" data-action="eng-check" data-tip="Ask GitHub for the newest Hotwire again"${hw.checking ? ' disabled' : ''}>${icons.refresh} Check again</button>
    </div>
    ${row('Check for updates when Hotwire starts', 'Tells you when a new Hotwire is out. Nothing installs without you.', toggle('upd:autoCheckUpdates', S.config.autoCheckUpdates !== false))}`
  }
  return `
    <p class="lead">Hotwire updates itself and its engine from its GitHub releases. Every download is checked against the checksums the release publishes before anything is installed.</p>
    ${running}
    ${hotwireReleaseCard()}
    ${ENGINES.map(engineCard).join('')}
    <div class="hstack" style="margin:4px 0 4px">
      <button class="btn sm" data-action="eng-check" data-tip="Ask GitHub for the newest Hotwire again"${hw.checking ? ' disabled' : ''}>${icons.refresh} Check again</button>
    </div>
    <div class="section-h">Update settings</div>
    ${row('Check for updates when Hotwire starts', 'Looks for a new Hotwire in the background and tells you when one is out. Nothing installs without you.', toggle('upd:autoCheckUpdates', S.config.autoCheckUpdates !== false))}
    ${olderVersionsCard()}`
}

/* Hotwire: going back to an older Hotwire release (Advanced only). */
const older = { list: null as HotwireUpdate[] | null, loading: false, error: '', busy: '' }

function olderVersionsCard(): string {
  const gameRunning = !!S.process?.active
  let body: string
  if (older.loading) body = '<div class="small">Asking GitHub for Hotwire\'s releases…</div>'
  else if (older.error) body = `<div class="small warn-text">${esc(older.error)}</div>`
  else if (!older.list) body = `<button class="btn sm" data-action="older-load">${icons.refresh} Show older versions</button>`
  else if (!older.list.length) body = '<div class="small">No older release to go back to.</div>'
  else body = older.list.map(v => `<div class="row"><div><b>Hotwire ${esc(v.latest)}</b><div class="small">${esc(v.published ? v.published.slice(0, 10) : '')}${v.page ? ` · <a href="#" data-action="eng-page" data-url="${esc(v.page)}" style="color:var(--fg)">notes</a>` : ''}</div></div>
      <button class="btn sm" data-action="older-install" data-version="${esc(v.latest)}"${gameRunning || older.busy ? ' disabled' : ''}>${older.busy === v.latest ? 'Installing…' : 'Install this version'}</button></div>`).join('')
  return `<div class="section-h">Go back to an older version</div>
    <div class="card">
      <div class="small" style="margin-bottom:10px">If a new Hotwire gives you trouble, install an earlier release over this one (Hotwire and its engine together). Your settings, saves, controls and mods stay. The Update button brings you back to the newest.</div>
      ${body}
    </div>`
}

on.action['older-load'] = async () => {
  older.loading = true
  older.error = ''
  redraw()
  try {
    older.list = await invoke<HotwireUpdate[]>('hotwire_versions')
  } catch (error) {
    older.error = errorText(error)
  }
  older.loading = false
  redraw()
}

on.action['older-install'] = async t => {
  const version = t.dataset.version ?? ''
  if (!version || older.busy) return
  if (!(await confirmDialog('Go back to an older Hotwire', `Install Hotwire ${version} over this copy? Hotwire restarts afterwards. Settings, saves, controls and mods stay.`, 'Install'))) return
  older.busy = version
  redraw()
  try {
    await invoke<void>('hotwire_install_version', { version })
  } catch (error) {
    notice(error, true)
  }
  older.busy = ''
  redraw()
}

/* ---------------------------------------------------------------- actions */

async function run(id: EngineId, label: string, job: () => Promise<void>): Promise<void> {
  if (ENGINES.some(e => state[e].busy)) return
  state[id].busy = label
  S.runtimeProgress = undefined
  redraw()
  try {
    await job()
  } catch (error) {
    notice(error, true)
  }
  state[id].busy = ''
  S.runtimeProgress = undefined
  await readInstalled(id)
  afterChange()
}

/** Saves a program path for an engine (active or not) and fills in the rest of its paths. */
async function useExe(id: EngineId, exe: string): Promise<void> {
  try {
    await invoke('check_path', { key: 'larpExe', path: exe })
  } catch (error) {
    notice(error, true)
    return
  }
  const base: Paths = id === engine()
    ? S.config.paths
    : (S.config.enginePaths?.[id] ?? { gameDir: S.config.paths.gameDir, larpExe: '', dataDir: '', cacheDir: '', bindings: '', shaderReplace: '' })
  const paths: Paths = { ...base, larpExe: exe }
  try {
    const suggested = await invoke<Paths>('engine_defaults', { engine: id, exe })
    for (const k of ['gameDir', 'dataDir', 'cacheDir', 'bindings'] as (keyof Paths)[]) {
      if (!paths[k] && suggested[k]) {
        try { await invoke('check_path', { key: k, path: suggested[k] }); paths[k] = suggested[k] } catch { /* leave for the user */ }
      }
    }
  } catch { /* optional */ }
  if (id === engine()) {
    S.config.paths = paths
    S.packages = []
  } else {
    S.config.enginePaths = { ...(S.config.enginePaths ?? {}), [id]: paths }
  }
  await saveConfig()
  window.dispatchEvent(new CustomEvent('hotwire:paths-changed'))
}

on.action['eng-check'] = () => { void checkHotwire(); void refreshUpdates(true) }

on.action['eng-bundled'] = async () => {
  const exe = state.hotwire.installed?.exe
  if (!exe) return
  await useExe('hotwire', exe)
  await readInstalled('hotwire')
  afterChange()
}

on.action['eng-notes'] = t => {
  const id = t.dataset.engine as EngineId
  state[id].showNotes = !state[id].showNotes
  redraw()
}

on.action['eng-page'] = t => {
  const url = t.dataset.url ?? ''
  if (url.startsWith('https://github.com/') || url.startsWith('https://git.gtahub.st/')) void invoke('open_release_page', { url }).catch(error => notice(error, true))
}

on.action['eng-update'] = t => {
  const id = t.dataset.engine as EngineId
  const rel = state[id].latest
  void run(id, `Updating ${ENGINE_INFO[id].name}...`, async () => {
    const after = await invoke<Installed>('engine_update', { engine: id, exe: exeFor(id), gpu: gpu(), includeTest: includeTest() })
    state[id].installed = after
    notice(`${ENGINE_INFO[id].name} is now ${after.version ? 'v' + after.version : (rel ? 'v' + rel.version : 'updated')}. The first start may rebuild shaders; check Mods & DLLs if the game asks for files.`)
  })
}

on.action['eng-rollback'] = async t => {
  const id = t.dataset.engine as EngineId
  const inst = state[id].installed
  if (!(await confirmDialog(`Roll back ${ENGINE_INFO[id].name}?`, `Go back to ${inst?.previous ?? 'the earlier version'}? The current version is kept, so you can switch forward again the same way. Saves and settings aren't touched.`, 'Roll back'))) return
  void run(id, 'Rolling back...', async () => {
    const after = await invoke<Installed>('engine_rollback', { engine: id, exe: exeFor(id), gpu: gpu() })
    state[id].installed = after
    notice(`${ENGINE_INFO[id].name} is back to ${after.version ? 'v' + after.version : 'the earlier version'}.`)
  })
}

on.action['eng-download'] = async t => {
  const id = t.dataset.engine as EngineId
  const picked = await open({ directory: true, multiple: false, title: `Where should ${ENGINE_INFO[id].name} go? Hotwire makes a Vodka folder inside the one you pick.` })
  if (typeof picked !== 'string') return
  const rel = state[id].latest
  if (rel && !(await confirmDialog(`Download ${ENGINE_INFO[id].name}?`, `v${rel.version}, about ${size(rel.full.bytes)}, goes into a new folder in:\n${picked}`, 'Download'))) return
  void run(id, `Downloading ${ENGINE_INFO[id].name}...`, async () => {
    const exe = await invoke<string>('engine_download', { engine: id, parent: picked, gpu: gpu(), includeTest: includeTest() })
    await useExe(id, exe)
    const tail = id === engine() ? 'Get the upscaler files on Mods & DLLs, then press Play.' : `Switch to it on the Play page when you want to use it.`
    notice(`${ENGINE_INFO[id].name} is installed in ${exe.replace(/\\[^\\]+$/, '')}. ${tail}`)
  })
}

on.action['eng-locate'] = async t => {
  const id = t.dataset.engine as EngineId
  const picked = await open({ multiple: false, title: `Find ${ENGINE_INFO[id].exe}`, filters: [{ name: ENGINE_INFO[id].exe, extensions: ['exe'] }] })
  if (typeof picked !== 'string') return
  await useExe(id, picked)
  await readInstalled(id)
  afterChange()
}

on.toggle['upd'] = async (_t, value, key) => {
  if (key === 'autoCheckUpdates') S.config.autoCheckUpdates = value === '1'
  if (key === 'includeTestBuilds') {
    S.config.includeTestBuilds = value === '1'
    await saveConfig()
    await refreshUpdates(true)
    return
  }
  await saveConfig()
  redraw()
}
