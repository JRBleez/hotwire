/* ============================================================================
 * Hotwire — Game settings: the engine's settings.ini, made friendly.
 * Search, plain-English categories, quick presets, Default / Off / On buttons,
 * a reset per row, and nothing written until Save.
 * ============================================================================ */
import { invoke } from '@tauri-apps/api/core'
import { S, esc, icons, notice, on, redraw, el, errorText, engine } from './core'
import type { Definition, Values } from './types'

const CATS: [string, string][] = [
  ['essentials', 'Essentials'],
  ['display', 'Display & HUD'],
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
  'frame_generator', 'reflex', 'texture_detail', 'exposure', 'motion_blur', 'first_person', 'weather_fix',
  'hdr', 'film_grain', 'vignette',
])

let pending: Values = {}
let cat = 'essentials'
let query = ''
let onlyChanged = false
let loadedFor = ''

function category(def: Definition): string {
  const k = def.key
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

function current(def: Definition): string {
  return pending[def.key] ?? S.values[def.key] ?? 'default'
}
function saved(def: Definition): string {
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
        .map(c => `<option value="${esc(c)}"${c === value ? ' selected' : ''}>${esc(c === 'default' ? `Default${def.defaultDetail ? ` (${def.defaultDetail})` : ''}` : c)}</option>`)
        .join('')}</select></div>`
  const restart = def.launchOnly || /next start/i.test(def.description)
  const tags = `${dirty ? '<span class="tag unsaved">Not saved</span>' : ''}${restart ? '<span class="tag restart" data-tip="Takes effect the next time the game starts">Needs a restart</span>' : ''}${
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
    <div id="set-list">${shown.length ? shown.map(settingRow).join('') : `<div class="card empty">${onlyChanged ? '<strong>Everything here is at default</strong>Turn off "Only what I changed" to see all of them.' : `<strong>Nothing matches</strong>Try a shorter word, like shadow or water.`}</div>`}</div>
    <div class="footer"><div class="footer-inner">
      <div class="footer-state${dirty ? ' dirty' : ''}"><span class="dot ${dirty ? 'bad' : 'ok'}"></span>${dirty ? `${dirty} change${dirty === 1 ? '' : 's'} not saved yet` : `Everything is saved <span class="small">&nbsp;· ${customCount} setting(s) not at default</span>`}</div>
      <span class="spacer"></span>
      <span class="small">${esc(engine() === 'larpcity' ? 'LarpCity' : 'VODKA')} · settings.ini</span>
      <button class="btn" data-action="set-undo"${dirty ? '' : ' disabled'}>Undo changes</button>
      <button class="btn primary" data-action="set-save" style="min-width:110px"${dirty ? '' : ' disabled'}>Save</button>
    </div></div>`
}

function setValue(key: string, value: string): void {
  if (value === (S.values[key] ?? 'default')) delete pending[key]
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
  if (S.process?.active) { notice('Close the game first: its menu writes settings.ini while it runs.', true); return }
  const changes = { ...pending }
  try {
    S.values = await invoke<Values>('save_settings', { dataDir: S.config.paths.dataDir, changes })
    pending = {}
    const restart = S.definitions.some(d => changes[d.key] !== undefined && (d.launchOnly || /next start/i.test(d.description)))
    notice(`Game settings saved: ${Object.keys(changes).length} changed.${restart ? ' Some take effect the next time the game starts.' : ''}`)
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
