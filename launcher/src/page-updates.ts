/* Hotwire: the Updates page. Hotwire's own engine comes with Hotwire; VODKA (the backup) is
 * downloaded, updated and rolled back from its official releases. */
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { open } from '@tauri-apps/plugin-dialog'
import { S, ENGINE_INFO, buildChip, changeLog, confirmDialog, easy, engine, esc, icons, notesDialog, notesHtml, notice, on, redraw, row, saveConfig, toggle } from './core'
import type { EngineId, Paths, ReleaseNotes } from './types'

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
const state: Record<EngineId, EngineState> = {
  hotwire: { checking: false, busy: '', showNotes: false },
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

const hw: { info?: HotwireUpdate, error?: string, checking: boolean, installing: boolean, progress?: { message: string, bytes: number, total: number | null } } =
  { checking: false, installing: false }

/** Whether what GitHub offers is a test build (its page is the `test-` tag's). */
const isTest = (info: HotwireUpdate): boolean => info.page.includes('/tag/test-')

async function checkHotwire(): Promise<void> {
  hw.checking = true
  redraw()
  try {
    hw.info = await invoke<HotwireUpdate>('hotwire_update_check', { test: testBuilds() })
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
  if (info?.notes) buttons.push(`<button class="btn sm ghost" data-action="hw-notes">What's new</button>`)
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
        <div><span>Installed</span><b>${esc(installedHotwire())}</b><div class="small">${__HOTWIRE_STABLE__ ? 'Stable release' : 'Test build'}</div></div>
        ${newestCell()}
      </div>
      ${info?.blocked && info.available ? `<div class="small warn-text">${esc(info.blocked)}</div>` : ''}
      ${progress}
      ${buttons.length ? `<div class="hstack upd-actions">${buttons.join('')}</div>` : ''}
    </div>`
}

on.action['hw-notes'] = () => {
  const info = hw.info
  if (info?.notes) void notesDialog(`What's new in Hotwire ${info.latest}`, notesHtml(changeLog(info.notes)), buildChip(isTest(info)))
}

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
    await invoke('hotwire_update_install', { test: testBuilds() })
  } catch (error) {
    notice(error, true)
  }
  hw.installing = false
  redraw()
}

/* ------------------------------------------------------------------ data */

const gpu = (): string => S.hardware?.gpu ?? ''
/** Hotwire: test builds (a pre-release for every push to main), only in Advanced mode with the switch on. */
const testBuilds = (): boolean => !!S.config.includeTestBuilds

/** The program path Hotwire has for its engine. */
function exeFor(_id: EngineId): string {
  return S.config.paths.larpExe
}

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

type Status = 'missing' | 'update' | 'current' | 'unknown' | 'bundled'

function statusOf(id: EngineId): Status {
  return state[id].installed?.found ? 'bundled' : 'missing'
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

/** Reads what's installed (Hotwire's engine). */
export async function refreshUpdates(checkOnline = true): Promise<void> {
  await Promise.all(ENGINES.map(readInstalled))
  if (checkOnline) checkedOnce = true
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
}

function afterChange(): void {
  redraw()
}

/** Shown on the Updates nav button: the active engine needs attention. */
export function updatesBadge(): number {
  return hw.info?.available ? 1 : 0
}

/** A chip for the Play page. */
export function updateChip(): string {
  if (hw.info?.available) return `<button class="chip warn chip-btn" data-action="page" data-page="updates" data-tip="Open Updates">Hotwire ${esc(hw.info.latest)} available</button>`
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

function progressLine(id: EngineId): string {
  const st = state[id]
  if (!st.busy) return ''
  const p = S.runtimeProgress?.id === `engine-${id}` ? S.runtimeProgress : undefined
  const pct = p?.total ? Math.round((p.bytes / p.total) * 100) : null
  const text = p ? `${p.message}${pct != null ? ` · ${pct}%` : p.bytes ? ` · ${size(p.bytes)}` : ''}` : st.busy
  return `<div class="upd-progress"><div class="bar"><span style="width:${pct ?? 100}%" class="${pct == null ? 'indeterminate' : ''}"></span></div><div class="small">${esc(text)}</div></div>`
}

/** The installed version of this build. */
function installedHotwire(): string {
  return __HOTWIRE_EDIT__ || S.boot?.appVersion || hw.info?.current || ''
}

/** Newest, with its date: the launcher and the engine come in the same release. */
function newestCell(): string {
  const info = hw.info
  return `<div><span>Newest</span><b>${esc(info?.latest ?? '—')}</b>${info ? `<div class="small">${isTest(info) ? 'Test build' : 'Stable release'}${info.published ? ` · ${esc(formatDate(info.published))}` : ''}</div>` : ''}</div>`
}

/** Hotwire's launcher (this app): its version. It updates with the Hotwire card above. */
function launcherCard(): string {
  return `
    <div class="card upd-card">
      <div class="upd-head">
        <div>
          <div class="upd-title">Hotwire launcher</div>
          <div class="small">Hotwire.exe, this app. It updates with Hotwire.</div>
        </div>
        ${hw.info?.available ? `<span class="chip warn">${esc(hw.info.latest)} available</span>` : hw.info ? '<span class="chip ok">Up to date</span>' : ''}
      </div>
      <div class="upd-grid">
        <div><span>Installed</span><b>${esc(installedHotwire() || '—')}</b><div class="small">${__HOTWIRE_STABLE__ ? 'Stable release' : 'Test build'}</div></div>
        ${newestCell()}
      </div>
    </div>`
}

/** Hotwire's engine: what's installed. It updates together with Hotwire. */
function hotwireCard(): string {
  const id: EngineId = 'hotwire'
  const inst = state[id].installed
  const active = id === engine()
  const configured = !!exeFor(id)
  const have = inst?.found ? (inst.version ? inst.version : 'Installed (version unknown)') : 'Not found'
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
          <div class="small">hotwire-core.exe, the engine that runs the game. It updates with Hotwire.</div>
        </div>
        ${inst?.found ? '<span class="chip ok">Comes with Hotwire</span>' : '<span class="chip warn">Missing</span>'}
      </div>
      <div class="upd-grid">
        <div><span>Installed</span><b>${esc(have)}</b>${inst?.dir ? `<div class="small mono">${esc(inst.dir)}</div>` : ''}</div>
        ${newestCell()}
      </div>
      ${inst?.found ? '' : '<div class="small warn-text">The engine folder next to Hotwire.exe is missing. Unzip the whole Hotwire package again (Hotwire.exe and its engine folder together).</div>'}
      ${buttons.length ? `<div class="hstack upd-actions">${buttons.join('')}</div>` : ''}
    </div>`
}

function engineCard(_id: EngineId): string {
  return hotwireCard()
}

export function renderUpdates(): string {
  if (!checkedOnce) void refreshUpdates(true)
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
    ${row('Check for updates when Hotwire starts', 'Tells you when a new Hotwire is out. Nothing installs without you.', toggle('upd:autoCheckUpdates', S.config.autoCheckUpdates !== false))}
    ${row('Get test builds', 'Also offer test builds: newer than the last release, but they can have bugs. Off: only stable releases.', toggle('upd:includeTestBuilds', !!S.config.includeTestBuilds))}`
  }
  return `
    <p class="lead">Hotwire updates itself and its engine from its GitHub releases. Every download is checked against the checksums the release publishes before anything is installed.</p>
    ${running}
    ${hotwireReleaseCard()}
    ${launcherCard()}
    ${ENGINES.map(engineCard).join('')}
    <div class="hstack" style="margin:4px 0 4px">
      <button class="btn sm" data-action="eng-check" data-tip="Ask GitHub for the newest Hotwire again"${hw.checking ? ' disabled' : ''}>${icons.refresh} Check again</button>
    </div>
    <div class="section-h">Update settings</div>
    ${row('Check for updates when Hotwire starts', 'Looks for a new Hotwire in the background and tells you when one is out. Nothing installs without you.', toggle('upd:autoCheckUpdates', S.config.autoCheckUpdates !== false))}
    ${row('Get test builds', 'Also offer the newest test build: every change is published as one before it becomes a release. Newer, but it can have bugs. Off: only stable releases.', toggle('upd:includeTestBuilds', !!S.config.includeTestBuilds))}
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

on.action['eng-page'] = t => {
  const url = t.dataset.url ?? ''
  if (url.startsWith('https://github.com/') || url.startsWith('https://git.gtahub.st/')) void invoke('open_release_page', { url }).catch(error => notice(error, true))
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
    await checkHotwire()
    redraw()
    return
  }
  await saveConfig()
  redraw()
}

/* Hotwire: "What's new" once after Hotwire updates (or a first start on a new version for an
 * existing setup): the release's "What's new" section, or the test build's list of changes. */
export async function whatsNew(): Promise<void> {
  const version = __HOTWIRE_EDIT__ || S.boot?.appVersion || ''
  if (!version) return
  const seen = S.config.lastSeenVersion
  if (seen === version) return
  const markSeen = async (): Promise<void> => {
    S.config.lastSeenVersion = version
    await saveConfig().catch(() => undefined)
  }
  // A brand-new setup sees the credits first; the notes are for those who updated.
  if (!seen && !S.config.creditsSeen) { await markSeen(); return }
  let notes: ReleaseNotes | null = null
  try {
    notes = await invoke<ReleaseNotes | null>('hotwire_release_notes', { version })
  } catch {
    return // No connection: ask again at the next start.
  }
  await markSeen()
  const log = changeLog(notes?.body ?? '')
  if (!notes || !log) return
  await notesDialog(`What's new in Hotwire ${version}`, notesHtml(log), buildChip(notes.test))
}
