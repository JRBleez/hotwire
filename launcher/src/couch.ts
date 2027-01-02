/* ============================================================================
 * Hotwire: the Couch layout, full screen with big text for a controller and a TV.
 * It shows the same settings, saves and mods as the desktop pages: the page modules keep the
 * data and do the work, and this draws it and turns button presses into their actions.
 *
 * Every screen is a View: its rows or cards (`keys`), what each one says in the panel, and what
 * A, X, Y and B do there. The button hints are made from those, so they always match.
 * ============================================================================ */
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import heroUrl from '../src-tauri/steam/hero.jpg'
import logoUrl from '../src-tauri/steam/logo.png'
import { renderCredits } from './credits'
import { S, confirmDialog, dispatch, drawNotice, easy, el, esc, formatDuration, icons, notice, rerender, saveConfig, type PageId } from './core'
import { couchLayouts, pickLayout } from './page-controls'
import { couchEnhancements, enhancementsLocked } from './page-enhancements'
import { couchOwnMods, modsLocked } from './page-mods'
import { askModList, couchBrowse, couchMine, couchPacks, modImage, modListState, waitingUpdates } from './page-modstore'
import { couchSettings, pictureSummary, saveCouchSetting, type CouchSetting } from './page-settings'
import { couchUpdate } from './page-updates'
import type { LaunchOptions, SaveSlot, SaveSource, Snapshot } from './types'

/** What the app gives the Couch layout. */
export interface CouchHost {
  goto(id: PageId): Promise<void>
  play(): Promise<void>
  toDesktop(): Promise<void>
  saves(): { slots: SaveSlot[], snapshots: Snapshot[], sources: SaveSource[], looking: boolean }
  takeSnapshot(label: string): Promise<void>
  picture(): string
  /** Moves the focus in an open dialog; false when there was nowhere to go. */
  moveFocus(dx: number, dy: number): boolean
}

type Glyph = 'a' | 'b' | 'x' | 'y' | 'lb' | 'rb' | 'menu' | 'move' | 'scroll' | 'change'
interface Act { label: string, run: () => unknown }
type Acts = Partial<Record<'a' | 'b' | 'x' | 'y', Act>>
interface View {
  cls: string
  title: string
  /** A line in place of the tabs. */
  lead?: string
  tabs?: [string, string][]
  tab?: string
  setTab?: (id: string) => void
  /** Small text at the end of the tabs. */
  note?: string
  keys: string[]
  main: string
  side?: (k: string) => string
  acts: (k: string) => Acts
  /** Left and right change the row instead of moving. */
  change?: (k: string, dir: number) => void
  /** Hints besides the acts'. */
  hints?: (k: string) => [Glyph, string][]
  scroll?: boolean
}

let host: CouchHost
let active = false
let menuOpen = false
let searching = false
let ps = false
const sel: Record<string, string> = {}
const tabs = { settings: 'essentials', mods: 'mine', saves: 'mine' }

export const couchOn = (): boolean => active

/* ---------------------------------------------------------------- buttons and small pieces */

const PS: Record<string, [string, string]> = {
  a: ['#8fb4ff', '<path d="M6 6l12 12M18 6L6 18"/>'],
  b: ['#ff7a7a', '<circle cx="12" cy="12" r="7"/>'],
  x: ['#f29ad0', '<rect x="6" y="6" width="12" height="12"/>'],
  y: ['#5fd6b8', '<path d="M12 5l7.5 13h-15z"/>'],
}
const triangle = (dir: number): string => `<svg class="c-tri" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true"><path d="${dir > 0 ? 'M4 1L18 10L4 19Z' : 'M16 1L2 10L16 19Z'}"/></svg>`

function glyph(g: Glyph): string {
  if (g === 'a' || g === 'b' || g === 'x' || g === 'y') {
    if (!ps) return `<span class="c-face c-${g}">${g.toUpperCase()}</span>`
    const [color, path] = PS[g]
    return `<span class="c-face c-ps" style="color:${color}"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${path}</svg></span>`
  }
  if (g === 'lb') return `<span class="c-pill">${ps ? 'L1' : 'LB'}</span>`
  if (g === 'rb') return `<span class="c-pill">${ps ? 'R1' : 'RB'}</span>`
  if (g === 'menu') return '<span class="c-stick c-plain"><svg viewBox="0 0 24 24" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" aria-hidden="true"><path d="M5 7h14M5 12h14M5 17h14"/></svg></span>'
  if (g === 'change') return `<span class="c-pill">${triangle(-1)}${triangle(1)}</span>`
  return `<span class="c-stick">${g === 'move' ? 'L' : 'R'}</span>`
}

const padIcon = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7 7h10a5 5 0 0 1 4.900 4l.9 4.500a2.600 2.600 0 0 1-4.600 2L16.500 15h-9l-1.700 2.500a2.600 2.600 0 0 1-4.600-2l.9-4.500A5 5 0 0 1 7 7z"/><path d="M8 9.500v3M6.500 11h3M15.500 11h.01M17.500 11h.01"/></svg>'
const monitorIcon = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="2" y="4" width="20" height="13" rx="2"/><path d="M8 21h8M12 17v4"/></svg>'
const moonIcon = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 14.500A8.500 8.500 0 1 1 9.500 4a7 7 0 0 0 10.500 10.500z"/></svg>'

const clockText = (): string => new Date().toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' })
const p = (text: string, cls = ''): string => text ? `<p class="${cls}">${esc(text)}</p>` : ''

/** One line of a list. Rows with `lr` show arrows while they're selected. */
function row(k: string, label: string, value: string, o: { sub?: string, tone?: string, lr?: boolean } = {}): string {
  return `<div class="c-row${o.sub ? ' two' : ''}${o.lr ? ' lr' : ''}" data-k="${esc(k)}"><span class="c-label"><span>${esc(label)}</span>${o.sub ? `<small>${esc(o.sub)}</small>` : ''}</span>
    <span class="c-value ${o.tone ?? ''}">${o.lr ? `<i data-lr="-1">${triangle(-1)}</i>` : ''}<span>${esc(value)}</span>${o.lr ? `<i data-lr="1">${triangle(1)}</i>` : ''}</span></div>`
}
const panel = (title: string, body: string, foot = '', tone = ''): string =>
  `<div class="c-panel"><h2>${esc(title)}</h2>${body}${foot ? `<div class="c-foot ${tone}">${esc(foot)}</div>` : ''}</div>`
const big = (g: 'a' | 'x' | 'y', label: string, main = false): string => `<button class="c-act${main ? ' go' : ''}" data-press="${g}">${glyph(g)}${esc(label)}</button>`
const empty = (title: string, text: string): string => `<div class="c-empty"><b>${esc(title)}</b>${esc(text)}</div>`

/** Runs one of the desktop pages' own actions. */
function act(name: string, data: Record<string, string> = {}): unknown {
  const target = document.createElement('button')
  Object.assign(target.dataset, data)
  return dispatch('action', name, target, '')
}
const flip = (name: string, on: boolean): unknown => dispatch('toggle', name, document.createElement('input'), on ? '1' : '0')
const running = (): boolean => !!S.process?.active

async function go(id: PageId): Promise<void> {
  menuOpen = false
  searching = false
  if (id === 'play' && S.page !== 'play') { sel.home = S.page; words = '' }
  notice()
  await flush()
  await host.goto(id)
}
const back: Act = { label: 'Back', run: () => go('play') }

/* ---------------------------------------------------------------- rows with a value to change */

interface Choice { k: string, label: string, sub?: string, about: string, value: string, choices: [string, string][], set: (v: string) => unknown, ini?: boolean, restart?: boolean, base?: string }

/** What was changed and not written yet: a held direction runs through many values. */
const queued = new Map<string, { value: string, set: (v: string) => unknown }>()
let queueTimer = 0
async function flush(): Promise<void> {
  window.clearTimeout(queueTimer)
  const jobs = [...queued]
  for (const [k, job] of jobs) {
    try { await job.set(job.value) } catch (error) { notice(error, true) }
    if (queued.get(k) === job) queued.delete(k)
  }
  if (jobs.length) rerender()
}
const valueOf = (c: Choice): string => queued.get(c.k)?.value ?? c.value
const nameOf = (c: Choice): string => { const v = valueOf(c); return c.choices.find(([id]) => id === v)?.[1] ?? v }

function put(c: Choice, value: string): void {
  if (c.ini && running()) { notice('Close the game first: its own menu (F10) changes these while it runs.', true); return }
  if (value === valueOf(c)) return
  queued.set(c.k, { value, set: c.set })
  window.clearTimeout(queueTimer)
  queueTimer = window.setTimeout(() => void flush(), 450)
  rerender()
}
function step(c: Choice | undefined, dir: number, round = false): void {
  if (!c) return
  const i = c.choices.findIndex(([id]) => id === valueOf(c))
  const n = round ? (i + dir + c.choices.length) % c.choices.length : i + dir
  if (c.choices[n]) put(c, c.choices[n][0])
}

/** The choices around the one that's on, as many as fit under the text. */
function choiceList(c: Choice, fit: number): string {
  const now = Math.max(0, c.choices.findIndex(([id]) => id === valueOf(c)))
  const from = Math.max(0, Math.min(now - (fit >> 1), c.choices.length - fit))
  return `<ul class="c-choices">${c.choices.slice(from, from + fit).map(([, name], i) => `<li${from + i === now ? ' class="on"' : ''}>${esc(name)}</li>`).join('')}</ul>`
}
function choicePanel(c: Choice): string {
  const blocked = c.ini && running()
  // About 34 letters a line, or 41 in the smaller size long texts get.
  const long = c.about.length > 190
  const lines = Math.ceil(c.about.length / (long ? 39 : 34))
  const room = 462 - (c.restart ? 39 : 0) - (c.label.length > 21 ? 51 : 0) - lines * (long ? 37 : 44)
  const fit = Math.max(3, Math.min(7, Math.floor(room / 52)))
  return panel(c.label, p(c.about, `c-about${long ? ' long' : ''}`) + choiceList(c, fit), blocked ? 'Close the game to change this' : `Saves as you change it${c.restart ? '. Starts working the next time the game starts.' : ''}`, blocked ? 'warn' : 'ok')
}
const choiceRow = (c: Choice): string => row(c.k, c.label, nameOf(c), { sub: c.sub, lr: true })
const choiceActs = (list: Choice[]) => (k: string): Acts => {
  const c = list.find(x => x.k === k)
  return { y: c?.base !== undefined && valueOf(c) !== c.base ? { label: 'Back to default', run: () => put(c, c.base!) } : undefined, a: c && { label: 'Next', run: () => step(c, 1, true) }, b: back }
}

const ONOFF: [string, string][] = [['1', 'On'], ['0', 'Off']]
/** A launch option, saved in the launcher's own config. */
function launch(key: keyof LaunchOptions, label: string, about: string, choices?: [string, string][], sub?: string): Choice {
  const l = S.config.launch as unknown as Record<string, unknown>
  return {
    k: `launch:${key}`, label, sub, about, choices: choices ?? ONOFF, value: choices ? String(l[key] ?? '') : l[key] ? '1' : '0', restart: true,
    set: v => { l[key] = choices ? v : v === '1'; return saveConfig() },
  }
}
const setting = (s: CouchSetting): Choice =>
  ({ k: s.key, label: s.label, about: s.about, value: s.value, choices: s.choices, ini: s.ini, restart: s.restart, base: 'default', set: v => saveCouchSetting(s.key, v) })

const padOptions = (): Choice[] => {
  const sub = 'PlayStation 5 controller'
  // A strength set in the game's own menu (0 to 20) wins over the launcher's, so that one shows then.
  const set = couchSettings('pad').flatMap(g => g.items).find(s => s.key === 'controller_trigger_strength' && s.value !== 'default')
  return [
    launch('dsTriggers', 'Adaptive triggers', 'The triggers push back when you shoot, brake or accelerate.', undefined, sub),
    set ? { ...setting(set), sub } : launch('dsTriggerStrength', 'Trigger strength', 'How hard the triggers push back.', [['weak', 'Weak'], ['medium', 'Medium'], ['strong', 'Strong']], sub),
    launch('dsHaptics', 'Haptics', "Rumble through the controller's haptic motors, so you feel the road and the engine.", undefined, sub),
    launch('dsLightbar', 'Light bar', 'Dynamic follows the game, like the police lights when you are wanted.', [['dynamic', 'Dynamic'], ['static', 'Static'], ['off', 'Off']], sub),
  ]
}

/* ---------------------------------------------------------------- screens */

const TILES: [PageId, string, string][] = [
  ['settings', 'Settings', icons.sliders], ['mods', 'Mods', icons.puzzle], ['enhancements', 'Enhancements', icons.sparkles],
  ['controls', 'Controls', icons.keyboard], ['saves', 'Saves', icons.save], ['updates', 'Updates', icons.refresh],
]

function tileLine(id: PageId): string {
  if (!S.ready) return ''
  if (id === 'settings') { const now = host.picture(); return now ? `${now} picture` : 'Set by hand' }
  if (id === 'mods') {
    const own = couchOwnMods()
    const mods = couchMine()
    const on = own.allOn ? mods.filter(m => m.enabled).length + own.addons.filter(a => a.on).length + (own.kerosene?.on ? 1 : 0) : 0
    const updates = mods.filter(m => m.update).length + (own.kerosene?.update ? 1 : 0)
    return mods.length || own.addons.length || own.kerosene ? `${on} on${updates ? `, ${updates} update${updates === 1 ? '' : 's'}` : ''}` : 'Find some'
  }
  if (id === 'enhancements') { const e = couchEnhancements(); return !e || e.failed ? '' : e.todo ? `${e.todo} to install` : 'All set' }
  if (id === 'controls') { const l = couchLayouts(); return l.list.find(([w]) => w === l.current)?.[1] ?? (l.list.length ? 'Your own keys' : '') }
  if (id === 'saves') { const n = host.saves().slots.length; return n ? `${n} story save${n === 1 ? '' : 's'}` : 'None yet' }
  const u = couchUpdate()
  return u.available ? `${u.latest} is out` : u.checking ? 'Checking...' : u.latest ? 'Up to date' : 'Not checked'
}

function home(): View {
  const l = S.config.launch
  const line = S.ready
    ? `GTA VI, ${l.console === 'series-s' ? 'Series S' : 'Series X'}<br><span>${esc(pictureSummary() || `${host.picture() || 'Your own'} picture`)}</span>`
    : 'Hotwire needs your game folder first.<br><span>Choosing it needs a mouse, so it opens in the desktop layout.</span>'
  return {
    cls: 'home', title: '', keys: ['play', ...TILES.map(t => t[0])],
    main: `<div class="c-hero"><h1><img src="${logoUrl}" alt="Hotwire"></h1>
        <div class="c-start"><button class="c-play" data-k="play">${S.ready ? `${icons.play}PLAY` : 'SET UP'}</button><div class="c-line">${line}</div></div></div>
      <div class="c-tiles">${TILES.map(([id, name, icon]) => `<button class="c-tile" data-k="${id}">${icon}<span><b>${name}</b><small>${esc(tileLine(id))}</small></span></button>`).join('')}</div>`,
    acts: k => ({
      a: k !== 'play' ? { label: 'Open', run: () => go(k as PageId) }
        : S.ready ? { label: 'Play', run: async () => { await flush(); await host.play() } } : { label: 'Set up', run: () => host.toDesktop() },
    }),
    hints: () => [['move', 'Move'], ['menu', 'Menu']],
  }
}

function playing(): View {
  const game = S.process?.kind === 'play'
  const cell = (name: string, id: string, value: string) => `<div><span>${name}</span><b id="${id}">${value}</b></div>`
  const time = S.startedAt ? formatDuration(Date.now() - S.startedAt) : '00:00'
  const shaders = S.process?.total ? `${S.process.done ?? 0} of ${S.process.total}` : S.process?.message ?? ''
  return {
    cls: 'playing', title: '', keys: game ? ['back', 'stop'] : ['stop'],
    main: `<h1>${game ? 'GTA VI is running' : 'Preparing shaders'}</h1>
      ${game ? `<div class="c-live">${cell('Frame rate', 'live-fps', S.fps != null ? S.fps.toFixed(0) : '—')}${cell('Frame time', 'live-ms', S.frameMs != null ? `${S.frameMs.toFixed(1)} ms` : '—')}${cell('This session', 'live-time', time)}</div>` : `<div class="c-line">${esc(shaders)}</div>`}
      <div class="c-start">${game ? `<button class="c-play wide" data-k="back">${icons.play}Back to the game</button>` : ''}<button class="c-stop" data-k="stop">${icons.stop}Stop</button></div>`,
    acts: k => ({
      a: k === 'back'
        // Minimizing puts Hotwire back in the tray (or on the taskbar), with the game in front.
        ? { label: 'Back to the game', run: () => getCurrentWindow().minimize() }
        : { label: 'Stop', run: async () => { if (!game || await confirmDialog('Stop the game?', 'Anything since your last save is lost.', 'Stop the game', 'Keep playing')) await act('stop') } },
    }),
    hints: () => [['move', 'Move'], ['menu', 'Menu']],
  }
}

function settings(): View {
  const all: [string, string][] = [['essentials', 'Essentials'], ['display', 'Display'], ['upscale', 'Upscaling'], ['textures', 'Textures'], ['lighting', 'Lighting'], ['pad', 'Controller'], ['all', 'Everything']]
  // Easy mode keeps to the basics here too.
  const list = easy() ? all.filter(([id]) => id === 'essentials' || id === 'pad') : all
  if (!list.some(([id]) => id === tabs.settings)) tabs.settings = 'essentials'
  const tab = tabs.settings
  const groups = couchSettings(tab).map(g => ({ group: g.group, items: g.items.map(setting) }))
  const extra = tab === 'pad' ? padOptions().filter(c => !/trigger_?strength/i.test(c.k)) : tab === 'display' || (easy() && tab === 'essentials') ? [
    launch('console', 'Console', 'Which Xbox the game thinks it runs on. Series X looks better, Series S uses less video memory.', [['series-x', 'Series X'], ['series-s', 'Series S']]),
    launch('vsync', 'V-Sync', 'Stops screen tearing, and adds a little input delay.'),
    launch('perfOverlay', 'FPS counter at start', 'Shows the small frame-rate counter when the game starts.'),
    launch('skipIntro', 'Skip the intro videos', "Goes straight to the game's menu."),
  ] : []
  // The controller switches come first on their tab, the everyday options last on theirs.
  const items = tab === 'pad' ? [...extra, ...groups.flatMap(g => g.items)] : [...groups.flatMap(g => g.items), ...extra]
  const rows = groups.map(g => (tab === 'all' || tab === 'pad' ? `<h3>${esc(g.group)}</h3>` : '') + g.items.map(choiceRow).join('')).join('')
  const more = extra.map(choiceRow).join('')
  const find = (k: string) => items.find(c => c.k === k)
  return {
    cls: 'list', title: 'Settings', tabs: list, tab, setTab: id => { tabs.settings = id; sel.settings = '' },
    keys: items.map(c => c.k),
    main: S.ready ? (tab === 'pad' ? more + rows : rows + more) : empty('Set up the game first', 'Then its settings show up here.'),
    side: k => { const c = find(k); return c ? choicePanel(c) : '' },
    acts: choiceActs(items), change: (k, dir) => step(find(k), dir), hints: () => items.length ? [['change', 'Change']] : [],
  }
}

function controls(): View {
  const list = padOptions()
  const l = couchLayouts()
  const pick = l.list.find(([w]) => w === l.pick)
  const keys = list.map(c => c.k)
  if (l.list.length) keys.push('keys')
  const own = l.current ? '' : ' You play on your own keys now. Hotwire saves them as a layout first, so you can switch back.'
  return {
    cls: 'list', title: 'Controls', lead: 'Controller options, and which key layout you play with.', keys,
    main: list.map(choiceRow).join('') + (pick ? row('keys', 'Key layout', pick[1], { sub: l.pick === l.current ? 'Keyboard and mouse, in use' : 'Keyboard and mouse', lr: true }) : ''),
    side: k => {
      const c = list.find(x => x.k === k)
      if (c) return choicePanel(c)
      if (!pick) return ''
      const use = l.pick === l.current ? p('In use now.', 'ok') : big('a', 'Use this layout', true)
      return panel(pick[1], p(pick[2] + own) + use, 'To change single keys, open the Menu and switch to the desktop layout. That needs a keyboard anyway.')
    },
    acts: k => k !== 'keys' ? choiceActs(list)(k) : { a: l.pick !== l.current ? { label: 'Use this layout', run: () => act('ctl-layout-use') } : undefined, b: back },
    change: (k, dir) => {
      if (k !== 'keys') { step(list.find(c => c.k === k), dir); return }
      const next = l.list[l.list.findIndex(([w]) => w === l.pick) + dir]
      if (next) { pickLayout(next[0]); rerender() }
    },
    hints: () => [['change', 'Change']],
  }
}

/** "Today, 6:12 PM" */
function when(unix: number): string {
  if (!unix) return ''
  const d = new Date(unix * 1000)
  const days = Math.round((new Date().setHours(0, 0, 0, 0) - new Date(d).setHours(0, 0, 0, 0)) / 86400000)
  const time = d.toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' })
  return `${days === 0 ? 'Today' : days === 1 ? 'Yesterday' : d.toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: days > 300 ? 'numeric' : undefined })}, ${time}`
}
const percent = (s: SaveSlot): string => s.completion === null ? '' : `${s.completion.toFixed(1)}%`

function saves(): View {
  const { slots, snapshots, sources, looking } = host.saves()
  const tab = tabs.saves
  const take: Act | undefined = slots.length ? { label: 'Take a snapshot', run: () => host.takeSnapshot(slots[0].mission ? `Before ${slots[0].mission}` : 'Snapshot') } : undefined
  const base = {
    cls: 'list', title: 'Saves', tab, setTab: (id: string) => { tabs.saves = id; sel.saves = '' },
    tabs: [['mine', 'Your saves'], ['snapshots', 'Snapshots'], ['import', 'Import']] as [string, string][],
  }
  if (tab === 'snapshots') {
    const get = (k: string) => snapshots.find(s => s.id === k)
    return {
      ...base, keys: snapshots.map(s => s.id),
      main: snapshots.map(s => row(s.id, s.label, `${s.slots.length} save${s.slots.length === 1 ? '' : 's'}`, { sub: when(s.taken) })).join('') || empty('No snapshots yet', 'A snapshot copies all your saves, so you can come back to that point.'),
      side: k => { const s = get(k); return s ? panel(s.label, p(`Taken ${when(s.taken).replace(/^[TY]o?/, m => m.toLowerCase())}.`) + p(s.slots[0] ? `Newest save in it: ${s.slots[0].mission || 'unnamed'}${percent(s.slots[0]) ? `, ${percent(s.slots[0])}` : ''}.` : '') + big('a', 'Restore', true) + big('x', 'Delete'), 'Restoring keeps the saves you have now as a snapshot too.') : '' },
      acts: k => ({ a: get(k) && { label: 'Restore', run: () => act('snap-restore', { id: k }) }, x: get(k) && { label: 'Delete', run: () => act('snap-delete', { id: k }) }, y: take, b: back }),
    }
  }
  if (tab === 'import') {
    const get = (k: string) => sources.find(s => s.dataDir === k)
    return {
      ...base, keys: sources.map(s => s.dataDir),
      main: looking && !sources.length ? empty('Looking for saves on this PC...', '') : sources.map(s => row(s.dataDir, s.label, `${s.slots} save${s.slots === 1 ? '' : 's'}`, { sub: when(s.newest) })).join('') || empty('No saves found in the usual places', 'To pick a folder yourself, open the Menu and switch to the desktop layout.'),
      side: k => { const s = get(k); return s ? panel(s.label, p(s.dataDir, 'path') + p('Copies these story saves into Hotwire.') + big('a', 'Import', true), 'Your saves here are backed up first.') : '' },
      acts: k => ({ a: get(k) && { label: 'Import', run: () => act('import-saves', { dir: k }) }, y: { label: 'Look again', run: () => act('saves-refresh') }, b: back }),
    }
  }
  const get = (k: string) => slots.find(s => s.name === k)
  return {
    ...base, keys: slots.map(s => s.name),
    main: slots.map(s => row(s.name, s.autosave ? 'Autosave' : `Slot ${s.number}`, percent(s), { sub: when(s.saved) })).join('') || empty('No story saves yet', 'Play, or bring saves over under Import.'),
    side: k => { const s = get(k); return s ? panel(s.mission || 'Unnamed save', p(`${s.autosave ? 'Autosave' : `Slot ${s.number}`}. ${when(s.saved)}.`) + (s.completion === null ? '' : p(`${percent(s)} of the game done.`) + `<div class="c-bar"><span style="width:${Math.max(2, Math.min(100, s.completion))}%"></span></div>`) + big('y', 'Take a snapshot', true), 'A snapshot copies all your saves, so you can come back to this point.') : '' },
    acts: () => ({ y: take, b: back }),
  }
}

function enhancements(): View {
  const e = couchEnhancements()
  const items = e?.items ?? []
  const locked = enhancementsLocked()
  const get = (k: string) => items.find(i => i.id === k)
  return {
    cls: 'list', title: 'Enhancements', keys: items.map(i => i.id),
    lead: !e ? 'Checking your PC and files...' : e.failed ? e.failed : running() ? 'Close the game to install or remove files.' : e.todo ? `${e.todo} more for your ${e.gpu || 'PC'}.` : `Your ${e.gpu || 'PC'} has everything it should.`,
    main: items.map(i => row(i.id, i.name, i.state, { sub: i.level, tone: i.good ? 'ok' : i.state === 'Missing' ? 'warn' : 'dim' })).join(''),
    side: k => {
      const i = get(k)
      if (!i) return ''
      const buttons = locked ? '' : (i.canInstall ? big('a', 'Install', true) : i.repair ? big('a', 'Get the known version', true) : '') + (i.canRemove ? big('x', 'Remove') : '')
      return panel(i.name, p(i.about) + p(i.note, i.note.startsWith('In use') ? 'ok' : 'dim') + buttons, i.canRemove ? 'Hotwire warns you before it removes a file that is in use.' : '')
    },
    acts: k => {
      const i = get(k)
      return {
        a: !locked && (i?.canInstall || i?.repair) ? { label: i.repair ? 'Get the known version' : 'Install', run: () => act('enh-install', { id: k }) } : undefined,
        x: !locked && i?.canRemove ? { label: 'Remove', run: () => act('enh-remove', { id: k }) } : undefined,
        y: !locked && e && e.todo > 1 ? { label: `Install all ${e.todo}`, run: () => act('enh-install-wanted') } : undefined, b: back,
      }
    },
    hints: () => [['move', 'Move']],
  }
}

function updates(): View {
  const u = couchUpdate()
  if (!u.latest && !u.error && !u.checking) void Promise.resolve().then(() => act('eng-check'))
  const flag = (key: 'autoCheckUpdates' | 'includeTestBuilds', label: string, about: string): Choice => ({
    k: key, label, about, choices: ONOFF, value: (key === 'autoCheckUpdates' ? S.config.autoCheckUpdates !== false : !!S.config.includeTestBuilds) ? '1' : '0',
    set: async v => { await flip(`upd:${key}`, v === '1'); await saveConfig() },
  })
  const list = [
    flag('autoCheckUpdates', 'Check when Hotwire starts', 'Tells you when a new Hotwire is out. Nothing installs without you.'),
    flag('includeTestBuilds', 'Get test builds', 'Also offers test builds: newer than the last release, but they can have bugs. Off means only stable releases.'),
  ]
  const can = u.available && !u.blocked && !u.installing && !running()
  const state = u.installing ? 'Installing' : u.checking ? 'Checking...' : u.error ? "Couldn't check" : u.available ? 'Ready' : 'Up to date'
  const why = u.installing || u.blocked && u.available && u.blocked || (u.available && running() ? 'Close the game to install the update.' : '') || u.error
  return {
    cls: 'list', title: 'Updates', lead: 'Hotwire and its engine update together. Your settings, saves, keys and mods stay.', keys: ['update', ...list.map(c => c.k)],
    main: row('update', u.available ? `Update to Hotwire ${u.latest}` : `Hotwire ${u.current}`, state, { sub: u.available ? `You have ${u.current}` : 'Installed', tone: u.error ? 'warn' : 'ok' }) + list.map(choiceRow).join(''),
    side: k => {
      const c = list.find(x => x.k === k)
      if (c) return choicePanel(c)
      return panel(`Hotwire ${u.latest || u.current}`, p(why, u.installing ? '' : 'warn') + (u.notes ? `<div class="c-notes">${u.notes}</div>` : why ? '' : p('You have the newest version.')) + (can ? big('a', 'Install', true) : ''), can ? 'Hotwire closes, updates and opens again.' : '')
    },
    acts: k => k !== 'update' ? { ...choiceActs(list)(k), y: undefined } : { a: can ? { label: 'Install', run: () => act('hw-update') } : undefined, y: u.checking || u.installing ? undefined : { label: 'Check again', run: () => act('eng-check') }, b: back },
    change: (k, dir) => step(list.find(c => c.k === k), dir),
    hints: k => k === 'update' ? (u.notes ? [['scroll', 'Scroll notes']] : []) : [['change', 'Change']],
  }
}

/* ---------------------------------------------------------------- mods */

type Order = 'works' | 'popular' | 'new' | 'name'
const ORDERS: [Order, string][] = [['works', 'Best reports first'], ['popular', 'Most downloaded first'], ['new', 'Newest first'], ['name', 'By name']]
let words = ''
let order: Order = 'works'
let shown = 24

const picture = (url: string): string => `<span class="c-pic">${icons.puzzle}${url ? `<img src="${esc(url)}" alt="" decoding="async" referrerpolicy="no-referrer">` : ''}</span>`
const card = (k: string, name: string, image: string, state: string, good: boolean): string =>
  `<div class="c-card" data-k="${esc(k)}">${picture(image)}<span class="c-card-line"><b>${esc(name)}</b><small${good ? ' class="ok"' : ''}>${esc(state)}</small></span></div>`
const detail = (image: string, name: string, by: string, about: string, note: string, button: string): string =>
  `<div class="c-detail">${picture(image)}<div><h2>${esc(name)}</h2><p class="dim">${esc(by)}</p><p class="clamp">${esc(about)}</p>${note ? `<p class="dim small clamp one">${esc(note)}</p>` : ''}${button}</div></div>`

function mods(): View {
  askModList()
  const state = modListState()
  const own = couchOwnMods()
  const locked = modsLocked()
  const tab = tabs.mods
  const base = {
    cls: 'mods', title: 'Mods', tab, tabs: [['mine', 'My mods'], ['browse', 'Browse'], ['packs', 'Packs']] as [string, string][],
    setTab: (id: string) => { tabs.mods = id; sel.mods = ''; shown = 24 },
  }
  const busy = own.busy || (running() ? 'Close the game to change mods.' : '')
  const button = (g: 'a', label: string): string => locked ? (busy ? `<div class="c-busy">${esc(busy)}</div>` : '') : big(g, label, true)

  if (tab === 'browse') {
    const list = state.ready ? couchBrowse(words, order) : []
    const cut = list.slice(0, shown)
    const get = (k: string) => list.find(m => m.id === k)
    const how = (m: { byHand: boolean, update: boolean, installed: boolean }): Act | undefined => m.installed && !m.update ? undefined
      : m.byHand ? { label: 'Open its page', run: () => undefined } : { label: m.update ? 'Update' : 'Install', run: () => undefined }
    return {
      ...base, keys: cut.map(m => m.id),
      note: !state.ready ? '' : `${words ? `${list.length} for "${words}"` : `${state.total} mods`}, ${ORDERS.find(([o]) => o === order)![1].toLowerCase()}`,
      main: cut.map(m => card(m.id, m.name, m.image, m.state, m.good)).join('') || (state.error ? empty("Couldn't get the mod list", state.error) : state.ready ? empty('No mods found', 'Press the search button and try another word.') : empty('Getting the mod list...', '')),
      side: k => { const m = get(k); if (!m) return ''; const a = how(m); return detail(m.image, m.name, m.by, m.about, m.report, a ? button('a', a.label) : '<div class="c-busy ok">Installed</div>') },
      acts: k => {
        const m = get(k)
        const a = m && how(m)
        return {
          a: a && !(locked && !m.byHand) ? { label: a.label, run: () => act(m.byHand ? 'store-page' : 'store-install', { id: k }) } : state.error ? { label: 'Try again', run: () => act('store-refresh') } : undefined,
          x: m && { label: 'Details', run: () => act('store-details', { id: k }) },
          y: state.ready ? { label: 'Search and sort', run: () => { searching = true; sel.search = 'key:g'; rerender() } } : undefined, b: back,
        }
      },
      hints: () => [['move', 'Move']],
    }
  }

  if (tab === 'packs') {
    const packs = couchPacks()
    const get = (k: string) => packs.find(x => x.which === k)
    const label = { install: 'Install', more: 'Install the rest', off: 'Switch on', done: '' }
    return {
      ...base, keys: packs.map(x => x.which), note: 'Mods that go well together',
      main: packs.map(x => card(x.which, x.name, x.image, x.state === 'done' ? 'Installed' : `${x.mods.length} mods`, x.state === 'done')).join('') || empty('Getting the packs...', ''),
      side: k => { const x = get(k); return x ? detail(x.image, x.name, `${x.mods.length} mods`, x.about, x.mods.join(', '), x.state === 'done' ? '<div class="c-busy ok">Installed</div>' : button('a', label[x.state])) : '' },
      acts: k => { const x = get(k); return { a: x && x.state !== 'done' && !locked ? { label: label[x.state], run: () => act('store-pack', { which: k }) } : undefined, b: back } },
      hints: () => [['move', 'Move']],
    }
  }

  // My mods: Kerosene, what the browser installed and the player's own files.
  interface Mine { k: string, name: string, by: string, about: string, image: string, note: string, on: boolean, update: Act | undefined, toggle: ((on: boolean) => unknown) | undefined, remove: Act }
  const mine: Mine[] = [
    ...(own.kerosene ? [{
      k: 'kerosene', name: 'Kerosene', by: own.kerosene.version === 'unknown' ? 'by ACDevkit' : `by ACDevkit, ${own.kerosene.version}`, image: modImage('kerosene'),
      about: 'Story-mode mod menu: spawner, outfits, teleports, freecam and more. In game: RB and D-pad left, or R1 and left on PlayStation.',
      note: own.kerosene.update ? `Version ${own.kerosene.update} is out.` : '', on: own.kerosene.on,
      update: own.kerosene.update ? { label: 'Update', run: () => act('ks-install') } : undefined, toggle: (on: boolean) => flip('mod-on:Kerosene.asi', on), remove: { label: 'Uninstall', run: () => act('ks-uninstall') },
    }] : []),
    ...couchMine().filter(m => m.id !== 'kerosene').map((m): Mine => ({
      k: m.id, name: m.name, by: m.by, about: m.about, image: m.image, note: m.report, on: m.enabled,
      update: m.update ? { label: 'Update', run: () => act('store-install', { id: m.id }) } : undefined, toggle: m.byHand ? undefined : on => flip(`store-on:${m.id}`, on), remove: { label: 'Remove', run: () => act('store-remove', { id: m.id }) },
    })),
    ...own.addons.map((a): Mine => ({ k: `file:${a.name}`, name: a.name.replace(/\.(asi|dll)$/i, ''), by: `${a.name}, ${a.size}`, about: 'From your own file.', image: '', note: '', on: a.on, update: undefined, toggle: on => flip(`mod-on:${a.name}`, on), remove: { label: 'Remove', run: () => act('mod-remove', { name: a.name }) } })),
  ]
  const get = (k: string) => mine.find(m => m.k === k)
  const main = (m: Mine): Act | undefined => m.update ?? (m.toggle && { label: m.on ? 'Switch off' : 'Switch on', run: () => m.toggle!(!m.on) })
  const waiting = waitingUpdates().length
  return {
    ...base, keys: mine.map(m => m.k), note: own.allOn ? '' : 'Every mod is switched off',
    main: mine.map(m => card(m.k, m.name, m.image, m.update ? 'Update' : !own.allOn ? 'Off' : m.on ? 'On' : 'Off', own.allOn && m.on && !m.update)).join('') || empty('No mods yet', 'Find some under Browse or Packs.'),
    side: k => { const m = get(k); if (!m) return ''; const a = main(m); return detail(m.image, m.name, m.by, m.about, m.note, a ? button('a', a.label) : '') },
    acts: k => {
      const m = get(k)
      if (locked || !m) return { b: back }
      return {
        a: main(m), x: m.remove, b: back,
        y: waiting > 1 ? { label: `Update all ${waiting}`, run: () => act('store-update-all') } : { label: own.allOn ? 'Switch every mod off' : 'Switch mods back on', run: () => flip('mods-all', !own.allOn) },
      }
    },
    hints: () => [['move', 'Move']],
  }
}

const KEYS = ['1234567890', 'qwertyuiop', 'asdfghjkl-', 'zxcvbnm_.,']
function type(ch: string): void {
  words = (words + ch).slice(0, 40).replace(/^ +/, '')
  shown = 24
  rerender()
}
const erase = (): void => { words = words.slice(0, -1); rerender() }
function search(): View {
  const found = couchBrowse(words, order)
  const list = found.slice(0, 5)
  const letters = [...KEYS.join('')]
  return {
    cls: 'search', title: 'Search mods', keys: [...letters.map(c => `key:${c}`), ...list.map(m => m.id)],
    main: `<div class="c-box">${icons.search}<span>${esc(words)}<i>|</i></span></div>
      <div class="c-keys">${letters.map(c => `<button data-k="key:${esc(c)}">${esc(c)}</button>`).join('')}</div>
      <div class="c-space"><button data-press="y">${glyph('y')}Space</button><button data-press="x">${glyph('x')}Delete</button></div>`,
    side: () => `<div class="c-results"><div class="dim">${words ? `${found.length} result${found.length === 1 ? '' : 's'}` : 'Results as you type'}</div>${list.map(m => `<div class="c-result" data-k="${esc(m.id)}">${picture(m.image)}<div><b>${esc(m.name)}</b><small>${esc(m.about)}</small></div></div>`).join('')}
      <button class="c-sort" data-press="lb">${glyph('lb')}${ORDERS.find(([o]) => o === order)![1]}</button></div>`,
    acts: k => ({
      a: k.startsWith('key:') ? { label: 'Type', run: () => type(k.slice(4)) } : { label: 'Open', run: () => { searching = false; sel.mods = k; rerender() } },
      b: { label: 'Back', run: () => { if (!k.startsWith('key:')) sel.search = 'key:g'; else { searching = false; sel.mods = '' } rerender() } },
      x: { label: 'Delete', run: erase }, y: { label: 'Space', run: () => type(' ') },
    }),
    hints: () => [['rb', 'To results'], ['lb', 'Sort']],
  }
}

function credits(): View {
  return { cls: 'credits', title: 'Credits', keys: [], main: `<div class="c-credits-text">${renderCredits(false)}</div>`, acts: () => ({ b: back }), hints: () => [['move', 'Scroll']], scroll: true }
}

function screen(): string {
  if (S.page === 'play' || S.page === 'tools') return running() ? 'playing' : 'home'
  return searching && S.page === 'mods' ? 'search' : S.page
}
const VIEWS: Record<string, () => View> = { home, playing, settings, controls, saves, enhancements, updates, mods, search, credits }

/* ---------------------------------------------------------------- the Menu button */

const MENU: [string, string, string, () => unknown][] = [
  ['desktop', monitorIcon, 'Switch to desktop layout', () => host.toDesktop()],
  ['bug', icons.bug, 'Report a bug', () => act('report-bug')],
  ['credits', icons.heart, 'Credits', () => go('credits')],
  ['sleep', moonIcon, 'Put the PC to sleep', () => invoke('pc_sleep')],
  ['close', icons.x, 'Close Hotwire', async () => {
    if (running() && !(await confirmDialog('Close Hotwire?', 'The game closes with it. Anything since your last save is lost.', 'Close both', 'Keep playing'))) return
    await act('win-close')
  }],
]
let menuAt = 'desktop'
function toggleMenu(open = !menuOpen): void {
  menuOpen = open
  menuAt = 'desktop'
  rerender()
}

/* ---------------------------------------------------------------- drawing */

let view: View
let drawn = ''

/** Writes a part only when it changed, and adds to it when it only grew, so pictures don't flicker. */
const last = new Map<string, string>()
function patch(id: string, html: string): void {
  const box = el(id)
  const old = last.get(id)
  if (!box || old === html) return
  if (old && html.startsWith(old)) box.insertAdjacentHTML('beforeend', html.slice(old.length))
  else box.innerHTML = html
  last.set(id, html)
}

function hintBar(acts: Acts): string {
  const one = (g: Glyph, text: string) => `<button class="c-hint" data-press="${g}">${glyph(g)}<span>${esc(text)}</span></button>`
  const extra = view.hints?.(current()) ?? []
  return [
    ...(['a', 'x', 'y'] as const).filter(g => acts[g] && !(g === 'a' && view.change && acts.a!.label === 'Next')).map(g => one(g, acts[g]!.label)),
    ...extra.map(([g, text]) => one(g, text)),
    ...(acts.b ? [one('b', acts.b.label)] : []),
  ].join('')
}

const current = (): string => sel[screen()] ?? ''

export function renderCouch(): void {
  if (!active || !el('couch')) return
  const name = screen()
  view = VIEWS[name]()
  if (!view.keys.includes(sel[name] ?? '')) sel[name] = view.keys[0] ?? ''
  const root = el('couch')!
  root.className = `c-${view.cls}`
  patch('c-head', `${view.title ? `<h1>${esc(view.title)}</h1>` : name === 'playing' ? '<div class="c-mark">HOTWIRE</div>' : '<span></span>'}
    <div class="c-clock"><span><i class="${running() ? 'live' : S.ready ? 'ok' : 'warn'}"></i>${running() ? 'Playing' : S.ready ? 'Ready' : 'Set up needed'}</span>${padIcon}<span id="c-time">${clockText()}</span></div>`)
  const bar = view.tabs
    ? `<div class="c-tabs"><button class="c-bump" data-press="lb">${glyph('lb')}</button>${view.tabs.map(([id, text]) => `<button data-tab="${id}"${id === view.tab ? ' class="on"' : ''}>${esc(text)}</button>`).join('')}<button class="c-bump" data-press="rb">${glyph('rb')}</button></div>${view.note ? `<span class="dim">${esc(view.note)}</span>` : ''}`
    : view.lead ? `<span class="c-lead">${esc(view.lead)}</span>` : ''
  patch('c-top', bar)
  patch('c-main', view.main)
  const where = `${name}/${view.tab ?? ''}`
  if (where !== drawn) {
    drawn = where
    el('c-main')!.scrollTop = 0
    const body = el('c-body')!
    body.classList.remove('in')
    void body.offsetWidth
    body.classList.add('in')
  }
  mark()
  drawNotice()
}

/** The parts that follow the selected row: its highlight, the panel, the hints and the menu. */
function mark(): void {
  const k = current()
  const side = view.side?.(k) ?? ''
  if (last.get('c-side') !== side) { patch('c-side', side); const notes = document.querySelector('.c-notes, .c-about'); if (notes) notes.scrollTop = 0 }
  patch('c-hints', hintBar(view.acts(k)))
  patch('c-menu', menuOpen ? `<div class="c-shade" data-press="b"></div><div class="c-drawer"><h1>Menu</h1>${MENU.map(([id, icon, name]) => `<button data-k="${id}">${icon}${name}</button>`).join('')}<div class="c-hints"><span class="c-hint">${glyph('a')}Select</span><span class="c-hint">${glyph('b')}Close</span></div></div>` : '')
  for (const e of document.querySelectorAll<HTMLElement>('#couch [data-k]')) {
    const on = e.dataset.k === (e.closest('#c-menu') ? menuAt : k)
    if (on === e.classList.contains('on')) continue
    e.classList.toggle('on', on)
  }
  const now = document.querySelector<HTMLElement>('#c-body [data-k].on')
  now?.scrollIntoView({ block: 'nearest' })
  // The first row brings its heading with it.
  if (now && k === view.keys[0] && view.cls === 'list') el('c-main')!.scrollTop = 0
}

function select(k: string): void {
  sel[screen()] = k
  const i = view.keys.indexOf(k)
  if (view.cls === 'mods' && tabs.mods === 'browse' && i >= shown - 8 && view.keys.length >= shown) { shown += 24; renderCouch(); return }
  mark()
}

/* ---------------------------------------------------------------- input */

/** The nearest row or card that way. */
function nearest(from: HTMLElement, all: HTMLElement[], dx: number, dy: number): HTMLElement | null {
  const r = from.getBoundingClientRect()
  const [cx, cy] = [r.left + r.width / 2, r.top + r.height / 2]
  let best: HTMLElement | null = null
  let score = Infinity
  for (const e of all) {
    if (e === from) continue
    const b = e.getBoundingClientRect()
    const [x, y] = [b.left + b.width / 2 - cx, b.top + b.height / 2 - cy]
    // Past this one's edge, not only its middle: rows in a grid don't lead sideways to the next row.
    const along = dx ? (dx > 0 ? b.left - r.right : r.left - b.right) : dy > 0 ? b.top - r.bottom : r.top - b.bottom
    if (along < -4) continue
    const n = Math.abs(dx ? x : y) + Math.abs(dx ? y : x) * (dx ? 4 : 2.500)
    if (n < score) { score = n; best = e }
  }
  return best
}

function move(dx: number, dy: number): void {
  if (menuOpen) {
    const i = MENU.findIndex(([id]) => id === menuAt) + dy
    if (dy && MENU[i]) { menuAt = MENU[i][0]; mark() }
    return
  }
  if (view.scroll) { el('c-main')!.scrollTop += dy * 160; return }
  const k = current()
  if (dx && view.change) { view.change(k, dx); return }
  const all = [...document.querySelectorAll<HTMLElement>('#c-body [data-k]')]
  const from = all.find(e => e.dataset.k === k)
  const to = from && nearest(from, all, dx, dy)
  if (to) select(to.dataset.k!)
}

function press(g: string): void {
  if (menuOpen) {
    if (g === 'b' || g === 'menu') toggleMenu(false)
    if (g === 'a') { const item = MENU.find(([id]) => id === menuAt); toggleMenu(false); attempt(item?.[3]) }
    return
  }
  if (g === 'menu') { toggleMenu(true); return }
  if (g === 'b' && S.notice?.error) { notice(); return }
  if (g === 'lb' || g === 'rb') {
    const dir = g === 'rb' ? 1 : -1
    if (screen() === 'search') {
      if (dir < 0) { order = ORDERS[(ORDERS.findIndex(([o]) => o === order) + 1) % ORDERS.length][0]; rerender() }
      else { const first = view.keys.find(k => !k.startsWith('key:')); if (first) select(first) }
      return
    }
    if (view.tabs && view.setTab) {
      const i = view.tabs.findIndex(([id]) => id === view.tab) + dir
      const next = view.tabs[(i + view.tabs.length) % view.tabs.length][0]
      const set = view.setTab
      attempt(async () => { await flush(); set(next); rerender() })
    }
    return
  }
  const acts = view.acts(current())
  if (g in acts) attempt(acts[g as keyof Acts]?.run)
}

function attempt(run?: () => unknown): void {
  if (run) void Promise.resolve().then(run).catch(error => notice(error, true))
}

/** Closes the open dialog the way B does: its Cancel or Close, or its only button. */
export function closeDialog(): boolean {
  const top = [...document.querySelectorAll('.dialog-back')].pop()
  if (!top) return false
  const all = [...top.querySelectorAll<HTMLButtonElement>('button[data-r]')]
  const button = all.find(b => b.dataset.r === '0' || b.dataset.r === 'close') ?? (all.length === 1 ? all[0] : undefined)
  button?.click()
  return true
}

const BUTTONS = ['a', 'b', 'x', 'y', 'lb', 'rb', '', '', '', 'menu']
let heldSince = 0
let lastStep = 0
let heldDir = ''

/** One look at the controller, from app.ts: the buttons that just went down, the direction, the right stick. */
export function couchPad(edges: Set<number>, dx: number, dy: number, scroll: number, id: string, now: number): void {
  const sony = /054c|dualsense|dualshock|playstation/i.test(id)
  if (sony !== ps) { ps = sony; last.delete('c-top'); renderCouch() }
  // The first step is at once, then a pause, then steady steps that get quicker.
  const dir = `${dx},${dy}`
  let go = false
  if (dx || dy) {
    if (dir !== heldDir) { heldSince = now; go = true }
    else if (now - heldSince > 380 && now - lastStep > (now - heldSince > 1600 ? 45 : 95)) go = true
  }
  heldDir = dir
  if (go) lastStep = now
  const dialog = document.querySelector<HTMLElement>('.dialog-back')
  if (Math.abs(scroll) > 0.25) (dialog?.querySelector('.notes-body') ?? document.querySelector('.c-notes, .c-about') ?? (view?.scroll ? el('c-main') : null))?.scrollBy(0, scroll * 14)
  if (dialog) {
    if (go && !host.moveFocus(dx, dy) && dy) dialog.querySelector('.notes-body')?.scrollBy(0, dy * 90)
    if (edges.has(1)) { closeDialog(); return }
    if (edges.has(0)) {
      const at = document.activeElement as HTMLElement | null
      ;(at && dialog.contains(at) ? at : dialog.querySelector<HTMLElement>('.primary'))?.click()
    }
    return
  }
  if (go) move(dx, dy)
  for (const i of edges) if (BUTTONS[i]) press(BUTTONS[i])
}

function onKey(e: KeyboardEvent): void {
  if (!active || e.ctrlKey || e.altKey || document.querySelector('.dialog-back')) return
  const arrow: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }
  if (arrow[e.key]) move(...arrow[e.key])
  else if (e.key === 'Enter') press('a')
  else if (e.key === 'Escape') press('b')
  else if (screen() === 'search' && !menuOpen && (e.key === 'Backspace' || e.key.length === 1)) { if (e.key === 'Backspace') erase(); else type(e.key.toLowerCase()) }
  else {
    const button: Record<string, string> = { Backspace: 'b', PageUp: 'lb', PageDown: 'rb', x: 'x', y: 'y', m: 'menu' }
    if (!button[e.key]) return
    press(button[e.key])
  }
  e.preventDefault()
}

function onClick(e: MouseEvent): void {
  if (!active) return
  const t = e.target as HTMLElement
  if (!t.closest('#couch')) return
  const button = t.closest<HTMLElement>('[data-press]')
  const tab = t.closest<HTMLElement>('[data-tab]')
  const item = t.closest<HTMLElement>('[data-k]')
  if (button) press(button.dataset.press!)
  else if (tab) { const set = view.setTab; attempt(async () => { await flush(); set?.(tab.dataset.tab!); rerender() }) }
  else if (item?.closest('#c-menu')) { menuAt = item.dataset.k!; press('a') }
  else if (item) {
    const was = current() === item.dataset.k
    select(item.dataset.k!)
    const arrow = t.closest<HTMLElement>('[data-lr]')
    if (arrow && was) view.change?.(item.dataset.k!, Number(arrow.dataset.lr))
    // A click on a row or card selects it first; big buttons and keys work at once.
    else if (item.tagName === 'BUTTON') press('a')
  }
}

/* ---------------------------------------------------------------- on and off */

/** The screens are drawn for 1920×1080 and scaled to the window; wider ones get more room at the sides. */
function fit(): void {
  document.documentElement.style.setProperty('--c-zoom', String(Math.min(window.innerWidth / 1920, window.innerHeight / 1080)))
}

export function initCouch(h: CouchHost): void {
  host = h
  window.addEventListener('keydown', onKey)
  document.addEventListener('click', onClick)
  window.addEventListener('resize', fit)
  window.setInterval(() => { const t = active && el('c-time'); if (t) t.textContent = clockText() }, 5000)
  // A picture that can't be loaded leaves the plain card.
  document.addEventListener('error', e => { if (e.target instanceof HTMLImageElement && e.target.closest('.c-pic')) e.target.remove() }, true)
}

/** Puts the Couch layout in the window, full screen. */
export function openCouch(): void {
  active = true
  menuOpen = false
  searching = false
  drawn = ''
  last.clear()
  sel.home = 'play'
  fit()
  document.body.classList.add('couch')
  el('app')!.innerHTML = `<div id="couch"><img class="c-art" src="${heroUrl}" alt=""><div class="c-scrim"></div>
    <div class="c-screen"><header id="c-head"></header><div id="c-top"></div><div id="c-body"><div id="c-main"></div><div id="c-side"></div></div><footer id="c-hints" class="c-hints"></footer></div>
    <div id="c-menu"></div><div id="notice-slot"></div></div>`
  const win = getCurrentWindow()
  void win.setFullscreen(true).then(() => win.setFocus()).catch(() => undefined)
}

/** Leaves it; the caller draws the desktop layout. */
export async function closeCouch(): Promise<void> {
  await flush()
  active = false
  menuOpen = false
  document.body.classList.remove('couch')
  await getCurrentWindow().setFullscreen(false).catch(() => undefined)
}
