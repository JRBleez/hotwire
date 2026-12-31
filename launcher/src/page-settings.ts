/* ============================================================================
 * Hotwire — Game settings: the engine's settings.ini, made friendly.
 * Search, plain-English categories, quick presets, Default / Off / On buttons,
 * a reset per row, and nothing written until Save.
 * ============================================================================ */
import { invoke } from '@tauri-apps/api/core'
import { S, esc, icons, notice, on, redraw, el, errorText, engine, toggle, saveConfig, resolutionName } from './core'
import type { Definition, DisplayInfo, Values } from './types'

const CATS: [string, string][] = [
  ['essentials', 'Essentials'],
  ['display', 'Display & HUD'],
  ['counter', 'FPS Counter'],
  ['upscale', 'Upscaling & frame gen'],
  ['textures', 'Textures & detail'],
  ['lighting', 'Shadows & lighting'],
  ['effects', 'Effects'],
  ['water', 'Water'],
  ['advanced', 'Advanced'],
  ['other', 'Other'],
]
const ESSENTIAL = new Set([
  'resolution', 'frame_rate', 'upscaler', 'upscaler_mode', 'upscaler_sharpening', 'frame_generation',
  'frame_generator', 'reflex', 'texture_detail', 'motion_blur', 'first_person', 'hdr', 'vignette',
])

let pending: Values = {}
let cat = 'essentials'
let query = ''
let onlyChanged = false
let loadedFor = ''

function category(def: Definition): string {
  const k = def.key
  if (/^counter_|^panel_scale$|^perf_alerts$/.test(k)) return 'counter'
  if (/^(nvapi|async_compute|transfer_queues|vrs_|pipeline|keep_graphics|graphics_quality_preset|desired_fps)/.test(k)) return 'advanced'
  if (/^(language|resolution|frame_rate|sync_interval|hud_|exposure|gamma|first_person|fov|scaling_mode|map_msaa|hdr)/.test(k)) return 'display'
  if (/^(upscaler|frame_gen|reflex|taa$|sharpen|dlss|fsr|xess)/.test(k)) return 'upscale'
  if (/^water_/.test(k)) return 'water'
  if (/shadow|lighting|illumination|^rt_|bvh|timecycle|subsurface|alpha_transmission|volumetric/.test(k)) return 'lighting'
  if (/texture|lod|detail|imposter|tree|grass|cull|decoration|people_|vehicle_|weapon_|pom_|tessellation|hair|fur_|deepsurface|decal|damage/.test(k)) return 'textures'
  if (/motion_blur|particle|lens|mirror|reflection|ssro|weather|film|vignette|depth_of_field|aim_vignette|dark_edges/.test(k)) return 'effects'
  return def.advanced ? 'advanced' : 'other'
}

function label(v: string): string {
  const named: Record<string, string> = { default: 'Default', dlss: 'DLSS', fsr: 'FSR', dittosr: 'DittoSR', xess: 'XeSS', mvfg: 'MVFG', ditto: 'Ditto', on: 'On', off: 'Off' }
  if (named[v]) return named[v]
  return /^[a-z]/.test(v) ? v[0].toUpperCase() + v.slice(1) : v
}

/**
 * Launch-only options (Resolution) aren't in settings.ini: the engine reads them once at start from
 * a variable (LARP_RESOLUTION) that the launcher sets from its own launch settings. So this page
 * reads and saves them there.
 */
const LAUNCH_KEYS: Record<string, 'resolution'> = { resolution: 'resolution' }

function current(def: Definition): string {
  return pending[def.key] ?? saved(def)
}
function saved(def: Definition): string {
  const field = def.launchOnly ? LAUNCH_KEYS[def.key] : undefined
  if (field) return S.config.launch[field] || 'default'
  return S.values[def.key] ?? 'default'
}

function cleanDesc(d: string): string {
  return d
    .replace(/Takes effect at the next start(\s*\([^)]*\))?\.?/g, '')
    .replace(/Takes effect (at once|immediately)[^.]*\./g, '')
    .replace(/Works immediately without restarting\./g, '')
    .replace(/LARP_[A-Z_]+ wins( over it)?\./g, '')
    .replace(/\s{2,}/g, ' ')
    .trim()
}

function visible(def: Definition): boolean {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean)
  let show: boolean
  if (words.length) {
    const hay = `${def.label} ${def.description} ${def.key}`.toLowerCase()
    show = words.every(w => hay.includes(w))
  } else {
    show = cat === 'essentials' ? ESSENTIAL.has(def.key) : category(def) === cat
  }
  if (show && onlyChanged) show = current(def) !== 'default' || current(def) !== saved(def)
  return show
}

/** The Resolution choice for the screen the game plays on (displays.rs best_choice): its exact
 * size, else the largest that fits with the closest shape. */
function recommendedResolution(def: Definition): string | undefined {
  const d = S.displays.find(x => x.primary) ?? S.displays[0]
  if (!d) return undefined
  const sizes = def.choices
    .map(c => { const [w, h] = c.split('x').map(Number); return { c, w, h } })
    .filter(s => s.w > 0 && s.h > 0)
  const exact = sizes.find(s => s.w === d.width && s.h === d.height)
  if (exact) return exact.c
  const want = d.width / d.height
  return sizes
    .filter(s => s.w <= d.width && s.h <= d.height)
    .sort((a, b) => Math.abs(a.w / a.h - want) - Math.abs(b.w / b.h - want) || b.w * b.h - a.w * a.h)[0]?.c
}

function settingRow(def: Definition): string {
  const value = current(def)
  const dirty = value !== saved(def)
  let choices = def.choices.length ? [...def.choices] : ['default']
  if (!choices.includes('default')) choices.unshift('default')
  if (!choices.includes(value)) choices.push(value)
  const short = choices.length <= 5 && choices.every(c => label(c).length <= 13)
  const tip = def.defaultDetail ? `Default: ${def.defaultDetail}` : 'Default: the game\'s own value'
  const control = short
    ? `<div class="seg" role="group" data-tip="${esc(tip)}">${choices
        .map(c => `<button type="button" data-seg="set:${esc(def.key)}" data-value="${esc(c)}" aria-pressed="${c === value}">${esc(label(c))}</button>`)
        .join('')}</div>`
    : `<div class="select" data-tip="${esc(tip)}"><select data-select="set:${esc(def.key)}">${choices
        .map(c => `<option value="${esc(c)}"${c === value ? ' selected' : ''}>${esc(c === 'default' ? `Default${def.defaultDetail ? ` (${def.key === 'resolution' ? resolutionName(def.defaultDetail) : def.defaultDetail})` : ''}` : def.key === 'resolution' ? resolutionName(c) : c)}</option>`)
        .join('')}</select></div>`
  const restart = def.launchOnly || /next start/i.test(def.description)
  // Hotwire: the resolution that matches the screen the game plays on.
  const rec = def.key === 'resolution' ? recommendedResolution(def) : undefined
  const screen = S.displays.find(x => x.primary) ?? S.displays[0]
  const recTag = !rec || !screen
    ? ''
    : value === rec
      ? `<span class="tag rec ok" data-tip="${esc(`Matches ${screen.name}`)}">Matches your screen</span>`
      : `<button type="button" class="tag rec" data-seg="set:resolution" data-value="${esc(rec)}" data-tip="${esc(`${screen.name}: ${screen.width}×${screen.height}. Larger sizes cost video memory for no sharper picture.`)}">Recommended: ${esc(resolutionName(rec))}</button>`
  const tags = `${recTag}${dirty ? '<span class="tag unsaved">Not saved</span>' : ''}${restart ? '<span class="tag restart" data-tip="Takes effect the next time the game starts">Needs a restart</span>' : ''}${
    def.advanced ? '<span class="tag untested" data-tip="An advanced or untested setting: what it does on PC is not fully known">Advanced</span>' : ''
  }`
  return `<div class="row${dirty ? ' dirty' : ''}" data-key="${esc(def.key)}" data-search="${esc(`${def.label} ${def.description} ${def.key}`.toLowerCase())}">
    <div class="row-info"><div class="row-title">${esc(def.label)}${tags}</div><div class="row-desc">${esc(cleanDesc(def.description))}</div></div>
    <div class="row-ctl">${control}
      <button class="icon-btn" data-action="set-reset" data-key="${esc(def.key)}" data-tip="Back to default"${value === 'default' ? ' style="visibility:hidden"' : ''}>${icons.undo}</button>
    </div></div>`
}

export async function loadSettings(force = false): Promise<void> {
  const dir = S.config.paths.dataDir
  if (!dir || (!force && loadedFor === dir)) return
  if (!S.displays.length) S.displays = await invoke<DisplayInfo[]>('displays').catch(() => [])
  try {
    S.values = await invoke<Values>('load_settings', { dataDir: dir })
    loadedFor = dir
  } catch (error) {
    S.values = {}
    loadedFor = ''
    notice(`Could not read settings.ini: ${errorText(error)}`, true)
  }
}
export function settingsDirty(): number {
  return Object.keys(pending).filter(k => pending[k] !== (S.values[k] ?? 'default')).length
}
export function resetSettingsState(): void {
  pending = {}
  loadedFor = ''
}

export function renderSettings(): string {
  if (!S.config.paths.dataDir) {
    return `<div class="card empty"><strong>Set up the engine first</strong>Point Hotwire at the game and the engine on the Play page, then the game's settings show up here.</div>`
  }
  const defs = S.definitions.filter(d => !d.launchOnly || true)
  const counts = new Map<string, number>()
  for (const d of defs) {
    const c = category(d)
    if (current(d) !== 'default') counts.set(c, (counts.get(c) ?? 0) + 1)
    if (ESSENTIAL.has(d.key) && current(d) !== 'default') counts.set('essentials', (counts.get('essentials') ?? 0) + 1)
  }
  const shown = defs.filter(visible)
  const dirty = settingsDirty()
  const customCount = defs.filter(d => saved(d) !== 'default').length
  return `
    <div class="hstack">
      <div class="search">${icons.search}<input class="text" id="set-search" data-input="set-search" placeholder="Search settings: shadows, DLSS, water..." value="${esc(query)}"></div>
      <label class="hstack small" data-tip="Show only settings that are not at default, or not saved yet">${'<label class="switch"><input type="checkbox" data-toggle="set-only"' + (onlyChanged ? ' checked' : '') + '><span></span></label>'} Only what I changed</label>
    </div>
    <div class="card" style="margin-top:12px;display:flex;align-items:center;gap:14px;flex-wrap:wrap">
      <div style="flex:1;min-width:240px"><b>Quick setup</b><div class="small">Fills in upscaling, frame generation and texture detail for your graphics card. Nothing is kept until you press Save.</div></div>
      <div class="hstack">
        <button class="btn sm" data-action="set-preset" data-preset="fast" data-tip="Upscaler on Performance, frame generation 2x, textures one level down">Fastest</button>
        <button class="btn sm" data-action="set-preset" data-preset="balanced" data-tip="Upscaler on Balanced, frame generation 2x, full textures">Balanced</button>
        <button class="btn sm" data-action="set-preset" data-preset="quality" data-tip="Upscaler on Quality, frame generation 2x, full textures">Best looking</button>
        <button class="btn sm" data-action="set-preset" data-preset="default" data-tip="Every setting back to default: the game's own values">All default</button>
      </div>
    </div>
    <div class="pills" style="${query ? 'opacity:.45' : ''}">${CATS.filter(([id]) => id === 'essentials' || defs.some(d => category(d) === id))
      .map(([id, name]) => `<button class="pill" data-action="set-cat" data-cat="${id}" aria-pressed="${id === cat}">${esc(name)}${counts.get(id) ? `<span class="n">${counts.get(id)}</span>` : ''}</button>`)
      .join('')}</div>
    ${query ? `<div class="small" style="margin:0 0 8px 2px">${shown.length} setting(s) match "${esc(query)}", from every category.</div>` : ''}
    ${!query && cat === 'counter' ? counterAtStart() + counterPreview() : ''}
    <div id="set-list">${shown.length ? shown.map(settingRow).join('') : `<div class="card empty">${onlyChanged ? '<strong>Everything here is at default</strong>Turn off "Only what I changed" to see all of them.' : `<strong>Nothing matches</strong>Try a shorter word, like shadow or water.`}</div>`}</div>
    <div class="footer"><div class="footer-inner">
      <div class="footer-state${dirty ? ' dirty' : ''}"><span class="dot ${dirty ? 'bad' : 'ok'}"></span>${dirty ? `${dirty} change${dirty === 1 ? '' : 's'} not saved yet` : `Everything is saved <span class="small">&nbsp;· ${customCount} setting(s) not at default</span>`}</div>
      <span class="spacer"></span>
      <span class="small">${esc(engine() === 'hotwire' ? 'Hotwire' : 'VODKA')} · settings.ini</span>
      <button class="btn" data-action="set-undo"${dirty ? '' : ' disabled'}>Undo changes</button>
      <button class="btn primary" data-action="set-save" style="min-width:110px"${dirty ? '' : ' disabled'}>Save</button>
    </div></div>`
}

function setValue(key: string, value: string): void {
  const def = S.definitions.find(d => d.key === key)
  if (value === (def ? saved(def) : (S.values[key] ?? 'default'))) delete pending[key]
  else pending[key] = value
}

/* ---------- handlers ---------- */
on.seg.set = (_t, value, key) => { setValue(key, value); redraw() }
on.select.set = (_t, value, key) => { setValue(key, value); redraw() }
on.action['set-reset'] = t => { setValue(t.dataset.key ?? '', 'default'); redraw() }
on.action['set-cat'] = t => { cat = t.dataset.cat ?? 'essentials'; query = ''; redraw(); el('page')?.scrollTo({ top: 0 }) }
on.toggle['set-only'] = t => { onlyChanged = (t as HTMLInputElement).checked; redraw() }
on.input['set-search'] = t => {
  query = (t as HTMLInputElement).value
  redraw()
  const box = el<HTMLInputElement>('set-search')
  if (box) { box.focus(); box.setSelectionRange(box.value.length, box.value.length) }
}
on.action['set-undo'] = () => { pending = {}; redraw(); notice('Changes undone.') }
on.action['set-save'] = async () => {
  const changes = { ...pending }
  // Launch-only options go to the launcher's launch settings; the rest to settings.ini.
  const atLaunch = Object.keys(changes).filter(k => S.definitions.some(d => d.key === k && d.launchOnly))
  const ini: Values = Object.fromEntries(Object.entries(changes).filter(([k]) => !atLaunch.includes(k)))
  if (Object.keys(ini).length && S.process?.active) { notice('Close the game first: its menu writes settings.ini while it runs.', true); return }
  try {
    for (const key of atLaunch) {
      const field = LAUNCH_KEYS[key]
      if (field) S.config.launch[field] = changes[key]
    }
    if (atLaunch.length) await saveConfig()
    if (Object.keys(ini).length) S.values = await invoke<Values>('save_settings', { dataDir: S.config.paths.dataDir, changes: ini })
    pending = {}
    const restart = S.definitions.some(d => changes[d.key] !== undefined && (d.launchOnly || /next start/i.test(d.description)))
    notice(`Game settings saved: ${Object.keys(changes).length} changed. ${restart ? 'Some take effect the next time the game starts; the rest apply right away, even mid-game.' : 'They apply right away, even mid-game.'}`)
  } catch (error) {
    notice(error, true)
  }
  redraw()
}
on.action['set-preset'] = t => {
  const which = t.dataset.preset
  if (which === 'default') {
    for (const d of S.definitions) setValue(d.key, 'default')
    notice('Every setting set to default. Press Save to keep it.')
    redraw()
    return
  }
  const gpu = (S.hardware?.gpu ?? '').toLowerCase()
  const nvidia = /nvidia|geforce|rtx|quadro/.test(gpu) || !gpu
  const p: Values = {
    upscaler: nvidia ? 'dlss' : 'fsr',
    frame_generator: nvidia ? 'dlss' : 'fsr',
    frame_generation: '2x',
    motion_blur: 'off',
    upscaler_mode: which === 'fast' ? 'performance' : which === 'balanced' ? 'balanced' : 'quality',
    texture_detail: which === 'fast' ? '1 level down' : 'full',
  }
  if (nvidia) p.reflex = 'on'
  let n = 0
  for (const [k, v] of Object.entries(p)) {
    const def = S.definitions.find(d => d.key === k)
    if (def && def.choices.includes(v)) { setValue(k, v); n++ }
  }
  cat = 'essentials'
  query = ''
  notice(`${t.textContent?.trim()}: ${n} settings filled in. Look them over, then press Save.`)
  redraw()
}

/* ---------- FPS counter preview: drag it where it goes ---------- */
// The engine's colours (engine/crates/larp-gpu/src/overlay/hotwire_counter.rs BACKGROUNDS / COLOURS).
const COUNTER_BG: Record<string, [string, string]> = {
  black: ['#000000', '#16161a'], graphite: ['#26282c', '#3e4146'], red: ['#460a0c', '#78181c'], navy: ['#0e183a', '#203468'],
  plum: ['#5a2e63', '#924d8a'], forest: ['#10341e', '#225a34'], wine: ['#4c0e1e', '#7c1e34'], violet: ['#341a60', '#5a3496'],
  midnight: ['#0a0c1e', '#1a1e40'], white: ['#ececee', '#ffffff'],
}
const COUNTER_TEXT: Record<string, string> = {
  white: '#ffffff', grey: '#bebec6', 'dark grey': '#6e6e78', black: '#0c0c0e', red: '#e5383b', pink: '#fd74af',
  orange: '#ff8c28', yellow: '#ffd60a', green: '#50e678', cyan: '#5adcff', blue: '#3b82f6', purple: '#a855f7',
}
const COUNTER_SPOTS: [string, string, number, number][] = [
  ['Top left', 'top-left', 1, 1], ['Top middle', 'top', 50, 1], ['Top right', 'top-right', 99, 1],
  ['Bottom left', 'bottom-left', 1, 99], ['Bottom right', 'bottom-right', 99, 99],
]

/** A counter setting as the game reads it: the chosen value, or the engine's default. */
function counterValue(key: string): string {
  const v = pending[key] ?? S.values[key] ?? 'default'
  if (v !== 'default') return v
  return S.definitions.find(d => d.key === key)?.defaultDetail ?? ''
}
function percentOf(key: string, fallback: number): number {
  const n = parseFloat(counterValue(key))
  return Number.isFinite(n) ? n : fallback
}

/** The launch option that shows the small counter from the start (the Play page has it too). */
function counterAtStart(): string {
  const on = S.config.launch.perfOverlay
  return `<div class="row"><div class="row-info"><div class="row-title">Show when the game starts</div>
    <div class="row-desc">The small FPS counter is up as soon as the game starts. F9 still switches it in game (small, full panel, off).</div></div>
    <div class="row-ctl">${toggle('launch:perfOverlay', on)}</div></div>`
}

function counterPreview(): string {
  if (!S.definitions.some(d => d.key === 'counter_x')) {
    return `<div class="card empty"><strong>Needs Hotwire's engine</strong>The movable FPS counter is part of Hotwire's engine (hotwire-core 0.2 or newer).</div>`
  }
  const x = percentOf('counter_x', 1)
  const y = percentOf('counter_y', 1)
  const opacity = percentOf('counter_opacity', 50) / 100
  const size = percentOf('counter_size', 100) / 100
  const [bg1, bg2] = COUNTER_BG[counterValue('counter_background')] ?? COUNTER_BG.black
  const fig = COUNTER_TEXT[counterValue('counter_text')] ?? COUNTER_TEXT.white
  const lab = COUNTER_TEXT[counterValue('counter_labels')] ?? COUNTER_TEXT.grey
  const div = COUNTER_TEXT[counterValue('counter_dividers')] ?? COUNTER_TEXT['dark grey']
  const detail = counterValue('counter_detail') !== 'off'
  const alpha = Math.round(opacity * 255).toString(16).padStart(2, '0')
  // Laid out like the game's: FPS 30 | FG 120 | ms 33.3 | 1% 29 (FG only with frame generation).
  const parts: [string, string][] = [['FPS', '30'], ['FG', '120'], ...(detail ? [['ms', '33.3'], ['1%', '29']] as [string, string][] : [])]
  const line = parts
    .map(([l, v]) => `<i style="color:${lab}">${l}</i><b style="color:${fig}">${v}</b>`)
    .join(`<u style="color:${div}">|</u>`)
  return `<div class="card counter-card">
    <div class="hstack" style="justify-content:space-between;flex-wrap:wrap;gap:8px">
      <div><b>FPS counter</b><div class="small">Drag it anywhere on the screen and pick its colours below. Press F9 in game to show it (F9 again for the full panel, again to hide it). Press Save to keep your changes. FG shows only while frame generation is on.</div></div>
      <div class="hstack">${COUNTER_SPOTS.map(([name, id, sx, sy]) => `<button class="btn sm ghost" data-action="counter-spot" data-x="${sx}" data-y="${sy}" data-tip="${esc(name)}">${esc(name)}</button>`).join('')}</div>
    </div>
    <div class="counter-screen" id="counter-screen">
      <div class="counter-hud"><span></span><span></span></div>
      <div class="counter-mock" id="counter-mock" data-tip="Drag me" style="left:${x}%;top:${y}%;transform:translate(-${x}%,-${y}%);--k:${size};background:linear-gradient(135deg,${bg1}${alpha},${bg2}${alpha})">${line}</div>
    </div>
    <div class="small" id="counter-where" style="margin-top:6px">${Math.round(x)}% across, ${Math.round(y)}% down</div>
  </div>`
}

function setCounterSpot(x: number, y: number): void {
  const pick = (key: string, n: number) => {
    const want = `${Math.max(0, Math.min(100, Math.round(n)))}%`
    const def = S.definitions.find(d => d.key === key)
    setValue(key, def?.choices.includes(want) ? want : 'default')
  }
  pick('counter_x', x)
  pick('counter_y', y)
}

on.action['counter-spot'] = t => {
  setCounterSpot(Number(t.dataset.x), Number(t.dataset.y))
  redraw()
}

// Dragging: the mock follows the pointer live; the spot is kept when it is let go.
let drag: { dx: number; dy: number; x: number; y: number } | null = null
function dragTo(ev: PointerEvent): void {
  const screen = el('counter-screen')
  const mock = el('counter-mock')
  if (!drag || !screen || !mock) return
  const r = screen.getBoundingClientRect()
  const roomX = Math.max(1, r.width - mock.offsetWidth)
  const roomY = Math.max(1, r.height - mock.offsetHeight)
  drag.x = Math.max(0, Math.min(100, ((ev.clientX - r.left - drag.dx) / roomX) * 100))
  drag.y = Math.max(0, Math.min(100, ((ev.clientY - r.top - drag.dy) / roomY) * 100))
  mock.style.left = `${drag.x}%`
  mock.style.top = `${drag.y}%`
  mock.style.transform = `translate(-${drag.x}%,-${drag.y}%)`
  const where = el('counter-where')
  if (where) where.textContent = `${Math.round(drag.x)}% across, ${Math.round(drag.y)}% down`
}
document.addEventListener('pointerdown', ev => {
  const mock = (ev.target as HTMLElement | null)?.closest?.('#counter-mock') as HTMLElement | null
  if (!mock) return
  const m = mock.getBoundingClientRect()
  drag = { dx: ev.clientX - m.left, dy: ev.clientY - m.top, x: 0, y: 0 }
  mock.setPointerCapture(ev.pointerId)
  mock.classList.add('dragging')
  ev.preventDefault()
})
document.addEventListener('pointermove', ev => { if (drag) dragTo(ev) })
document.addEventListener('pointerup', ev => {
  if (!drag) return
  dragTo(ev)
  const { x, y } = drag
  drag = null
  setCounterSpot(x, y)
  redraw()
})

/* ---------------------------------------------------------------- the Couch layout (couch.ts) */

/** One setting as the Couch layout shows it: a row with a value, and its choices. */
export interface CouchSetting {
  key: string
  label: string
  about: string
  value: string
  choices: [string, string][]
  /** Written to settings.ini, which the running game owns. */
  ini: boolean
  restart: boolean
}

const COUCH_TABS: Record<string, string[]> = {
  essentials: ['essentials'], display: ['display'], upscale: ['upscale'], textures: ['textures'], lighting: ['lighting'],
}

/** A tab's settings; `all` is every one, grouped by category. */
export function couchSettings(tab: string): { group: string, items: CouchSetting[] }[] {
  const make = (def: Definition): CouchSetting => {
    const value = saved(def)
    const choices = ['default', ...def.choices.filter(c => c !== 'default')]
    if (!choices.includes(value)) choices.push(value)
    const detail = def.defaultDetail ? (def.key === 'resolution' ? resolutionName(def.defaultDetail) : label(def.defaultDetail)) : ''
    const name = (c: string) => c === 'default' ? `Default${detail ? ` (${detail})` : ''}` : def.key === 'resolution' ? resolutionName(c) : label(c)
    return {
      key: def.key, label: def.label, about: cleanDesc(def.description), value,
      choices: choices.map(c => [c, name(c)]),
      ini: !def.launchOnly, restart: def.launchOnly || /next start/i.test(def.description),
    }
  }
  if (tab === 'pad') {
    const pad = S.definitions.filter(d => d.key.startsWith('controller_'))
    return [
      { group: 'PlayStation controller', items: pad.filter(d => !d.key.includes('_remap_')).map(make) },
      { group: 'What each button does', items: pad.filter(d => d.key.includes('_remap_')).map(make) },
    ].filter(g => g.items.length)
  }
  const cats = tab === 'all' ? CATS.filter(([id]) => id !== 'essentials') : CATS.filter(([id]) => COUCH_TABS[tab]?.includes(id))
  return cats
    .map(([id, name]) => ({ group: name, items: S.definitions.filter(d => id === 'essentials' ? ESSENTIAL.has(d.key) : category(d) === id).map(make) }))
    .filter(g => g.items.length)
}

/** Saves one setting right away (the Couch layout has no Save button). */
export async function saveCouchSetting(key: string, value: string): Promise<void> {
  const def = S.definitions.find(d => d.key === key)
  if (!def) return
  delete pending[key]
  const field = def.launchOnly ? LAUNCH_KEYS[key] : undefined
  if (field) {
    S.config.launch[field] = value
    await saveConfig()
  } else {
    S.values = await invoke<Values>('save_settings', { dataDir: S.config.paths.dataDir, changes: { [key]: value } })
  }
}

/** "4K, DLSS Quality, 60 FPS cap": what was chosen, without what's at default. */
export function pictureSummary(): string {
  const get = (key: string): string => {
    const def = S.definitions.find(d => d.key === key)
    const v = def ? saved(def) : 'default'
    return v === 'default' ? '' : v
  }
  const size = /\(([^)]+)\)/.exec(resolutionName(get('resolution')))?.[1].split(', ')
  const up = get('upscaler')
  const mode = get('upscaler_mode')
  const cap = get('frame_rate')
  return [
    size ? (size[1]?.length < 4 ? size[1] : size[0]) : get('resolution').replace('x', '×'),
    up && up !== 'off' ? `${label(up)}${mode ? ` ${label(mode)}` : ''}` : '',
    cap ? `${cap} FPS cap` : '',
  ].filter(Boolean).join(', ')
}
