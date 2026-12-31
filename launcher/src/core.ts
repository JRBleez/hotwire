/* ============================================================================
 * Hotwire — shared state and helpers for every page.
 * ============================================================================ */
import { invoke } from '@tauri-apps/api/core'
import { resolveEffectiveTokens } from './palette'
import type {
  Bootstrap,
  NvHeap,
  Config,
  Definition,
  EngineId,
  Hardware,
  LogLine,
  Paths,
  ProcessStatus,
  RuntimeProgress,
  DisplayInfo, PictureLevel, SetupCheck, Tuning,
  Theme,
  Values,
} from './types'

export type PageId = 'play' | 'settings' | 'controls' | 'saves' | 'enhancements' | 'mods' | 'updates' | 'tools' | 'credits'

export interface PathState {
  ok: boolean
  detail: string
}

/** Everything the pages read. One object so modules share it without cycles. */
export const S = {
  boot: undefined as Bootstrap | undefined,
  config: undefined as unknown as Config,
  definitions: [] as Definition[],
  /** settings.ini as the engine has it (key -> value). */
  values: {} as Values,
  hardware: undefined as Hardware | undefined,
  page: 'play' as PageId,
  process: undefined as ProcessStatus | undefined,
  logs: [] as { text: string; err: boolean }[],
  fps: null as number | null,
  frameMs: null as number | null,
  startedAt: null as number | null,
  paths: {} as Partial<Record<keyof Paths, PathState>>,
  ready: false,
  runtimeProgress: undefined as RuntimeProgress | undefined,
  checks: [] as SetupCheck[],
  /** Hotwire: Recommended for this PC (Tools). */
  tuning: null as Tuning | null,
  nvHeap: null as NvHeap | null,
  /** Hotwire: the picture levels (picture.rs). */
  pictureLevels: [] as PictureLevel[],
  checksLoading: false,
  displays: [] as DisplayInfo[],
  notice: undefined as { text: string; error: boolean } | undefined,
}

export const ENGINE_INFO: Record<EngineId, { name: string; exe: string; short: string; tip: string }> = {
  hotwire: {
    name: 'Hotwire',
    exe: 'hotwire-core.exe',
    short: 'Hotwire\'s own engine, with features you won\'t find anywhere else. Included with Hotwire.',
    tip: 'hotwire-core: Hotwire\'s own engine, with features such as separate keys for each situation and a native PC mouse. It ships beside Hotwire.exe and updates with Hotwire. Credits list the projects it builds on.',
  },
}

/** Hotwire runs on its own engine only. */
export function engine(): EngineId {
  return 'hotwire'
}

/** The active engine reads Hotwire's hotwire-controls.ini (separate keys per situation)
 *  instead of VODKA's bindings.ini. */
export function usesHotwireControls(): boolean {
  return engine() === 'hotwire'
}

export function esc(text: unknown): string {
  return String(text ?? '').replace(/[&<>"']/g, ch => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[ch]!)
}

export function el<T extends HTMLElement = HTMLElement>(id: string): T | null {
  return document.getElementById(id) as T | null
}

export function errorText(error: unknown): string {
  if (error instanceof Error) return error.message
  return String(error ?? 'Something went wrong')
}

/* ---------- re-rendering ---------- */
let renderer: () => void = () => {}
export function setRenderer(fn: () => void): void {
  renderer = fn
}
export function rerender(): void {
  renderer()
}

/* ---------- notice ---------- */
let noticeTimer = 0
/** Hotwire: a resolution with its everyday name, "2560×1440 (1440p, QHD/2K)", so nobody
 * has to remember which numbers are which. Sizes without a common name keep just the numbers. */
export function resolutionName(value: string): string {
  const m = /^(\d+)\s*[x×]\s*(\d+)$/.exec(value.trim())
  if (!m) return value
  const [w, h] = [Number(m[1]), Number(m[2])]
  const names: Record<string, string> = {
    '1280x720': '720p, HD',
    '1366x768': '768p, laptop',
    '1600x900': '900p',
    '1920x1080': '1080p, Full HD',
    '1920x1200': '1200p, 16:10',
    '2560x1080': '1080p ultrawide',
    '2560x1440': '1440p, QHD/2K',
    '2560x1600': '1600p, 16:10',
    '3440x1440': '1440p ultrawide',
    '3840x1600': '1600p ultrawide',
    '3840x2160': '2160p, 4K',
    '5120x1440': '1440p super ultrawide',
    '5120x2160': '2160p ultrawide, 5K2K',
    '5120x2880': '2880p, 5K',
    '7680x4320': '4320p, 8K',
  }
  const name = names[`${w}x${h}`]
  return `${w}×${h}${name ? ` (${name})` : ''}`
}

/** Hotwire: Easy mode shows fewer pages and plainer choices (switch in the sidebar). */
export function easy(): boolean {
  return !!S.config.easyMode
}

export function notice(text?: unknown, error = false): void {
  window.clearTimeout(noticeTimer)
  S.notice = text == null || text === '' ? undefined : { text: errorText(text), error }
  drawNotice()
  if (S.notice && !error) noticeTimer = window.setTimeout(() => notice(), 7000)
}
export function drawNotice(): void {
  const box = el('notice-slot')
  if (!box) return
  box.innerHTML = S.notice
    ? `<div class="notice${S.notice.error ? ' error' : ''}" role="status"><span>${esc(S.notice.text)}</span><button class="x" data-action="notice-close" aria-label="Close">&times;</button></div>`
    : ''
}

/* ---------- dialog ---------- */
export function confirmDialog(title: string, text: string, ok = 'OK', cancel = 'Cancel'): Promise<boolean> {
  return new Promise(resolve => {
    const back = document.createElement('div')
    back.className = 'dialog-back'
    back.innerHTML = `<div class="dialog" role="dialog" aria-modal="true">
      <h3>${esc(title)}</h3><p>${esc(text)}</p>
      <div class="hstack">${cancel ? `<button class="btn" data-r="0">${esc(cancel)}</button>` : ''}<button class="btn primary" data-r="1">${esc(ok)}</button></div>
    </div>`
    const done = (value: boolean) => {
      back.remove()
      document.removeEventListener('keydown', onKey, true)
      resolve(value)
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') { e.preventDefault(); done(false) }
      if (e.key === 'Enter') { e.preventDefault(); done(true) }
    }
    back.addEventListener('click', e => {
      const b = (e.target as HTMLElement).closest<HTMLButtonElement>('button[data-r]')
      if (b) done(b.dataset.r === '1')
      else if (e.target === back) done(false)
    })
    document.addEventListener('keydown', onKey, true)
    document.body.appendChild(back)
    back.querySelector<HTMLButtonElement>('button[data-r="1"]')?.focus()
  })
}

/** Hotwire: only the change log from a release's page: its "What's new" section when it has
 *  one, without the page's pictures, badges and other HTML. */
export function changeLog(body: string): string {
  let part = body.replace(/\r/g, '')
  const start = part.search(/^## What's new/m)
  if (start >= 0) {
    const rest = part.slice(start).replace(/^## What's new[^\n]*\n/, '')
    const next = rest.search(/^## /m)
    part = next >= 0 ? rest.slice(0, next) : rest
  }
  return part
    .replace(/<!--[\s\S]*?-->/g, '')
    .replace(/!\[[^\]]*\]\([^)]*\)/g, '')
    .replace(/<\/?[a-zA-Z][^>]*>/g, '')
    .replace(/\n{3,}/g, '\n\n')
    .trim()
}

/** "Stable release" or "Test build", as a chip. */
export const buildChip = (test: boolean): string =>
  test ? '<span class="chip warn">Test build</span>' : '<span class="chip ok">Stable release</span>'

/** Hotwire: a small, safe Markdown to HTML for release notes (headings, bold, code, lists,
 *  links as plain text, paragraphs). Everything is escaped first. */
export function notesHtml(md: string): string {
  const inline = (t: string) => esc(t)
    .replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
    .replace(/\*\*([^*]+)\*\*/g, '<b>$1</b>')
    .replace(/`([^`]+)`/g, '<code>$1</code>')
  const out: string[] = []
  let list = false
  for (const raw of md.replace(/\r/g, '').split('\n')) {
    const line = raw.trimEnd()
    const item = /^\s*[-*]\s+(.*)$/.exec(line)
    if (!item && list) { out.push('</ul>'); list = false }
    if (item) {
      if (!list) { out.push('<ul>'); list = true }
      out.push(`<li>${inline(item[1])}</li>`)
    } else if (/^#{1,6}\s/.test(line)) {
      out.push(`<h4>${inline(line.replace(/^#{1,6}\s*/, ''))}</h4>`)
    } else if (line.trim() && !/^\s*</.test(line) && !/^>/.test(line)) {
      out.push(`<p>${inline(line)}</p>`)
    }
  }
  if (list) out.push('</ul>')
  return out.join('')
}

/** Hotwire: a dialog showing notes (already HTML from `notesHtml`), scrollable, one button. */
export function notesDialog(title: string, html: string, chip = '', ok = 'Got it'): Promise<void> {
  return new Promise(resolve => {
    const back = document.createElement('div')
    back.className = 'dialog-back'
    back.innerHTML = `<div class="dialog dialog-notes" role="dialog" aria-modal="true">
      <h3>${esc(title)} ${chip}</h3><div class="notes-body">${html}</div>
      <div class="hstack"><button class="btn primary" data-r="1">${esc(ok)}</button></div>
    </div>`
    const done = () => {
      back.remove()
      document.removeEventListener('keydown', onKey, true)
      resolve()
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' || e.key === 'Enter') { e.preventDefault(); done() }
    }
    back.addEventListener('click', e => {
      if ((e.target as HTMLElement).closest('button[data-r]') || e.target === back) done()
    })
    document.addEventListener('keydown', onKey, true)
    document.body.appendChild(back)
    back.querySelector<HTMLButtonElement>('button[data-r="1"]')?.focus()
  })
}

/** A dialog with one line of text to fill in; `null` when cancelled. */
export function askText(title: string, text: string, value = '', ok = 'OK'): Promise<string | null> {
  return new Promise(resolve => {
    const back = document.createElement('div')
    back.className = 'dialog-back'
    back.innerHTML = `<div class="dialog" role="dialog" aria-modal="true">
      <h3>${esc(title)}</h3><p>${esc(text)}</p>
      <input class="text dialog-input" type="text" maxlength="40" value="${esc(value)}">
      <div class="hstack"><button class="btn" data-r="0">Cancel</button><button class="btn primary" data-r="1">${esc(ok)}</button></div>
    </div>`
    const input = back.querySelector<HTMLInputElement>('input')!
    const done = (keep: boolean) => {
      back.remove()
      document.removeEventListener('keydown', onKey, true)
      resolve(keep ? input.value.trim() : null)
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') { e.preventDefault(); done(false) }
      if (e.key === 'Enter') { e.preventDefault(); done(true) }
    }
    back.addEventListener('click', e => {
      const b = (e.target as HTMLElement).closest<HTMLButtonElement>('button[data-r]')
      if (b) done(b.dataset.r === '1')
      else if (e.target === back) done(false)
    })
    document.addEventListener('keydown', onKey, true)
    document.body.appendChild(back)
    input.focus()
    input.select()
  })
}

/* ---------- config ---------- */
let configQueue: Promise<unknown> = Promise.resolve()
export function saveConfig(): Promise<void> {
  const snapshot = structuredClone(S.config)
  const write = configQueue.then(() => invoke<void>('save_config', { config: snapshot }))
  configQueue = write.catch(() => undefined)
  return write.catch(error => {
    notice(error, true)
    throw error
  })
}

export function applyTheme(theme: Theme): void {
  const tokens = resolveEffectiveTokens(theme)
  const root = document.documentElement
  for (const [key, value] of Object.entries(tokens)) root.style.setProperty('--' + key, value)
}

/* ---------- paths / readiness ---------- */
export const REQUIRED: (keyof Paths)[] = ['gameDir', 'larpExe', 'dataDir', 'cacheDir']
export async function refreshReady(): Promise<void> {
  const keys: (keyof Paths)[] = ['gameDir', 'larpExe', 'dataDir', 'cacheDir', 'bindings', 'shaderReplace']
  await Promise.all(
    keys.map(async key => {
      const value = S.config.paths[key]
      if (!value && (key === 'bindings' || key === 'shaderReplace')) {
        S.paths[key] = { ok: true, detail: 'Automatic' }
        return
      }
      if (!value) {
        S.paths[key] = { ok: false, detail: 'Not set' }
        return
      }
      try {
        await invoke<void>('check_path', { key, path: value })
        S.paths[key] = { ok: true, detail: value }
      } catch (error) {
        S.paths[key] = { ok: false, detail: errorText(error) }
      }
    }),
  )
  S.ready = REQUIRED.every(k => S.paths[k]?.ok)
}

/* ---------- logs and live numbers ---------- */
export function ingestLog(lines: LogLine[]): void {
  for (const line of lines) {
    const text = line.text
    S.logs.push({ text, err: line.source === 'stderr' && /\b(error|panic|fail)/i.test(text) })
    const m = text.match(/\b(\d+(?:\.\d+)?)\s*fps(?:,\s*(\d+(?:\.\d+)?)\s*ms\/frame)?/i)
    if (m) {
      S.fps = Number(m[1])
      if (m[2]) S.frameMs = Number(m[2])
    }
  }
  if (S.logs.length > 4000) S.logs.splice(0, S.logs.length - 4000)
}

export function formatDuration(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000))
  const h = Math.floor(total / 3600)
  const m = Math.floor((total % 3600) / 60)
  const s = total % 60
  const two = (n: number) => String(n).padStart(2, '0')
  return h ? `${h}:${two(m)}:${two(s)}` : `${two(m)}:${two(s)}`
}

export function formatBytes(bytes: number | null | undefined): string {
  if (!bytes) return ''
  const gb = bytes / 1024 ** 3
  return gb >= 1 ? `${gb.toFixed(1)} GB` : `${(bytes / 1024 ** 2).toFixed(0)} MB`
}

/* ---------- small UI pieces ---------- */
export function seg(name: string, value: string, options: [string, string][], attrs = ''): string {
  return `<div class="seg" role="group" ${attrs}>${options
    .map(([v, label]) => `<button type="button" data-seg="${esc(name)}" data-value="${esc(v)}" aria-pressed="${v === value}">${esc(label)}</button>`)
    .join('')}</div>`
}

export function toggle(name: string, on: boolean, extra = ''): string {
  return `<label class="switch"><input type="checkbox" data-toggle="${esc(name)}"${on ? ' checked' : ''} ${extra}><span></span></label>`
}

export function select(name: string, value: string, options: [string, string][]): string {
  return `<div class="select"><select data-select="${esc(name)}">${options
    .map(([v, label]) => `<option value="${esc(v)}"${v === value ? ' selected' : ''}>${esc(label)}</option>`)
    .join('')}</select></div>`
}

export function row(title: string, desc: string, control: string, tags = '', extraClass = ''): string {
  return `<div class="row ${extraClass}"><div class="row-info"><div class="row-title">${esc(title)}${tags}</div>${
    desc ? `<div class="row-desc">${esc(desc)}</div>` : ''
  }</div><div class="row-ctl">${control}</div></div>`
}

export const STAR = (lit: boolean) =>
  `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 2.2l2.9 6.3 6.9.7-5.2 4.6 1.5 6.8L12 17.1l-6.1 3.5 1.5-6.8L2.2 9.2l6.9-.7z" fill="${lit ? '#fff' : '#3a3a40'}" stroke="#000" stroke-width="1.6" stroke-linejoin="round"/></svg>`

export function stars(lit = 5, total = 6): string {
  return `<span class="stars" aria-label="${lit} of ${total} wanted stars">${Array.from({ length: total }, (_, i) => STAR(i < lit)).join('')}</span>`
}

/* ---------- icons (Lucide-style strokes, drawn here) ---------- */
const svg = (d: string) =>
  `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${d}</svg>`
export const icons = {
  play: svg('<polygon points="6 3 20 12 6 21 6 3" fill="currentColor"/>'),
  sliders: svg('<line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><line x1="1" y1="14" x2="7" y2="14"/><line x1="9" y1="8" x2="15" y2="8"/><line x1="17" y1="16" x2="23" y2="16"/>'),
  keyboard: svg('<rect x="2" y="6" width="20" height="12" rx="2"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10"/>'),
  save: svg('<path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z"/><polyline points="17 21 17 13 7 13 7 21"/><polyline points="7 3 7 8 15 8"/>'),
  puzzle: svg('<path d="M19.4 13.6a2.3 2.3 0 1 0 0-3.2V7a1 1 0 0 0-1-1h-3.4a2.3 2.3 0 1 0-3.2 0H8.4a1 1 0 0 0-1 1v3.4a2.3 2.3 0 1 1 0 3.2V17a1 1 0 0 0 1 1h3.4a2.3 2.3 0 1 1 3.2 0h3.4a1 1 0 0 0 1-1z"/>'),
  sparkles: svg('<path d="M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9z"/><path d="M19 15v5M16.5 17.5h5M5 3v3M3.5 4.5h3"/>'),
  refresh: svg('<path d="M21 12a9 9 0 1 1-2.6-6.4L21 8"/><path d="M21 3v5h-5"/>'),
  wrench: svg('<path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.8-3.8a6 6 0 0 1-7.9 7.9l-6.9 6.9a2.1 2.1 0 0 1-3-3l6.9-6.9a6 6 0 0 1 7.9-7.9z"/>'),
  bug: svg('<rect x="8" y="6" width="8" height="14" rx="4"/><path d="M9 6a3 3 0 0 1 6 0M3 13h5M16 13h5M4 8l4 2M20 8l-4 2M4 19l4-2M20 19l-4-2M12 10v10"/>'),
  heart: svg('<path d="M20.8 4.6a5.5 5.5 0 0 0-7.8 0L12 5.7l-1-1.1a5.5 5.5 0 0 0-7.8 7.8L12 21.2l8.8-8.8a5.5 5.5 0 0 0 0-7.8z"/>'),
  folder: svg('<path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>'),
  search: svg('<circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.6" y2="16.6"/>'),
  undo: svg('<path d="M3 7v6h6"/><path d="M21 17a9 9 0 0 0-15-6.7L3 13"/>'),
  plus: svg('<line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/>'),
  x: svg('<line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/>'),
  min: svg('<line x1="5" y1="12" x2="19" y2="12"/>'),
  max: svg('<rect x="5" y="5" width="14" height="14" rx="1"/>'),
  stop: svg('<rect x="6" y="6" width="12" height="12" rx="1" fill="currentColor"/>'),
  download: svg('<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/>'),
  shield: svg('<path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/>'),
  cube: svg('<path d="M21 16V8a2 2 0 0 0-1-1.7l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.7l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z"/><polyline points="3.3 7 12 12 20.7 7"/><line x1="12" y1="22" x2="12" y2="12"/>'),
}

/* ---------- event handlers pages register (dispatched by app.ts) ----------
 * data-action="name"                -> on.action[name](el)
 * data-seg / data-toggle / data-select / data-input = "group:detail"
 *                                   -> on.<kind>[group](el, value, detail)
 */
export type Handler = (target: HTMLElement, value: string, detail: string) => unknown
export const on = {
  action: {} as Record<string, Handler>,
  seg: {} as Record<string, Handler>,
  toggle: {} as Record<string, Handler>,
  select: {} as Record<string, Handler>,
  input: {} as Record<string, Handler>,
}
export function dispatch(kind: keyof typeof on, name: string, target: HTMLElement, value: string): unknown {
  const i = name.indexOf(':')
  const group = i < 0 ? name : name.slice(0, i)
  const detail = i < 0 ? '' : name.slice(i + 1)
  const fn = on[kind][group]
  return fn ? fn(target, value, detail) : undefined
}

/** Re-render the page, keeping the scroll position. */
export function redraw(): void {
  const page = el('page')
  const y = page?.scrollTop ?? 0
  rerender()
  const after = el('page')
  if (after) after.scrollTop = y
}
