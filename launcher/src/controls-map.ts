/* ============================================================================
 * Hotwire — the keyboard and mouse picture on the Controls page.
 * One SVG: a compact keyboard (full size or tenkeyless) and a mouse. Keys stay clean; each bound
 * key is tinted by its kind of action, and a thin line in the same colour runs from it to the
 * action's name above or below the keyboard (like the Vertex launcher). Click a key, a mouse part
 * or a name to change it. Rendering only: page-controls.ts owns the binds and passes them in.
 * ============================================================================ */
import { esc } from './core'

export type Layout = 'full' | 'tkl'

/** The kinds of action, each with its colour. */
export type Category = 'move' | 'combat' | 'vehicle' | 'menus' | 'special'
export const CATEGORIES: [id: Category, name: string, colour: string][] = [
  ['move', 'Movement', '#38bdf8'],
  ['combat', 'Combat & weapons', '#fb7185'],
  ['vehicle', 'Vehicle & interact', '#fbbf24'],
  ['menus', 'Menus & phone', '#c084fc'],
  ['special', 'Special', '#4ade80'],
]
const colourOf = (c: Category) => CATEGORIES.find(x => x[0] === c)?.[2] ?? '#a3a3ab'
const CLASH = '#f97316'

/** One action on a key in the shown situation. */
export interface OnKey {
  key: string
  short: string
  title: string
  cat: Category
}

interface Cap {
  code: string
  legend: string
  x: number
  y: number
  w: number
  h: number
}

/* ---------- the keyboard (US ANSI), in key units ---------- */
type Row = [code: string, legend: string, w?: number][]
const MAIN: Row[] = [
  [['Escape', 'Esc'], ['', '', 1], ['F1', 'F1'], ['F2', 'F2'], ['F3', 'F3'], ['F4', 'F4'], ['', '', 0.5], ['F5', 'F5'], ['F6', 'F6'], ['F7', 'F7'], ['F8', 'F8'], ['', '', 0.5], ['F9', 'F9'], ['F10', 'F10'], ['F11', 'F11'], ['F12', 'F12']],
  [['Backquote', '`'], ['Digit1', '1'], ['Digit2', '2'], ['Digit3', '3'], ['Digit4', '4'], ['Digit5', '5'], ['Digit6', '6'], ['Digit7', '7'], ['Digit8', '8'], ['Digit9', '9'], ['Digit0', '0'], ['Minus', '-'], ['Equal', '='], ['Backspace', 'Backspace', 2]],
  [['Tab', 'Tab', 1.5], ['KeyQ', 'Q'], ['KeyW', 'W'], ['KeyE', 'E'], ['KeyR', 'R'], ['KeyT', 'T'], ['KeyY', 'Y'], ['KeyU', 'U'], ['KeyI', 'I'], ['KeyO', 'O'], ['KeyP', 'P'], ['BracketLeft', '['], ['BracketRight', ']'], ['Backslash', '\\', 1.5]],
  [['CapsLock', 'Caps', 1.75], ['KeyA', 'A'], ['KeyS', 'S'], ['KeyD', 'D'], ['KeyF', 'F'], ['KeyG', 'G'], ['KeyH', 'H'], ['KeyJ', 'J'], ['KeyK', 'K'], ['KeyL', 'L'], ['Semicolon', ';'], ['Quote', "'"], ['Enter', 'Enter', 2.25]],
  [['ShiftLeft', 'Shift', 2.25], ['KeyZ', 'Z'], ['KeyX', 'X'], ['KeyC', 'C'], ['KeyV', 'V'], ['KeyB', 'B'], ['KeyN', 'N'], ['KeyM', 'M'], ['Comma', ','], ['Period', '.'], ['Slash', '/'], ['ShiftRight', 'Shift', 2.75]],
  [['ControlLeft', 'Ctrl', 1.25], ['MetaLeft', 'Win', 1.25], ['AltLeft', 'Alt', 1.25], ['Space', 'Space', 6.25], ['AltRight', 'Alt', 1.25], ['MetaRight', 'Win', 1.25], ['ContextMenu', 'Menu', 1.25], ['ControlRight', 'Ctrl', 1.25]],
]
const NAV: Row[] = [
  [['PrintScreen', 'PrtSc'], ['ScrollLock', 'ScrLk'], ['Pause', 'Pause']],
  [['Insert', 'Ins'], ['Home', 'Home'], ['PageUp', 'PgUp']],
  [['Delete', 'Del'], ['End', 'End'], ['PageDown', 'PgDn']],
  [],
  [['', '', 1], ['ArrowUp', '▲'], ['', '', 1]],
  [['ArrowLeft', '◄'], ['ArrowDown', '▼'], ['ArrowRight', '►']],
]
const ROW_Y = (r: number) => (r === 0 ? 0 : r + 0.3)

function keyboard(layout: Layout): { caps: Cap[]; width: number } {
  const caps: Cap[] = []
  const place = (rows: Row[], x0: number) =>
    rows.forEach((row, r) => {
      let x = x0
      for (const [code, legend, w = 1] of row) {
        if (code) caps.push({ code, legend, x, y: ROW_Y(r), w, h: 1 })
        x += w
      }
    })
  place(MAIN, 0)
  place(NAV, 15.3)
  if (layout === 'tkl') return { caps, width: 18.3 }
  const nx = 18.6
  const k = (code: string, legend: string, col: number, row: number, w = 1, h = 1) => caps.push({ code, legend, x: nx + col, y: ROW_Y(row), w, h })
  k('NumLock', 'Num', 0, 1); k('NumpadDivide', '/', 1, 1); k('NumpadMultiply', '*', 2, 1); k('NumpadSubtract', '-', 3, 1)
  k('Numpad7', '7', 0, 2); k('Numpad8', '8', 1, 2); k('Numpad9', '9', 2, 2); k('NumpadAdd', '+', 3, 2, 1, 2)
  k('Numpad4', '4', 0, 3); k('Numpad5', '5', 1, 3); k('Numpad6', '6', 2, 3)
  k('Numpad1', '1', 0, 4); k('Numpad2', '2', 1, 4); k('Numpad3', '3', 2, 4); k('NumpadEnter', 'Ent', 3, 4, 1, 2)
  k('Numpad0', '0', 0, 5, 2); k('NumpadDecimal', '.', 2, 5)
  return { caps, width: nx + 4 }
}

/* ---------- the mouse ---------- */
/** The mouse's parts, with the name each key file uses for them (VODKA's / LarpCity's). */
export const MOUSE_PARTS: [id: string, vodka: string, larp: string, label: string][] = [
  ['m1', 'Mouse1', 'MOUSE1', 'Left click'],
  ['m2', 'Mouse2', 'MOUSE2', 'Right click'],
  ['m3', 'Mouse3', 'MOUSE3', 'Wheel click'],
  ['wu', 'WheelUp', 'WHEELUP', 'Wheel up'],
  ['wd', 'WheelDown', 'WHEELDOWN', 'Wheel down'],
  ['m5', 'Mouse5', 'MOUSE5', 'Side front'],
  ['m4', 'Mouse4', 'MOUSE4', 'Side back'],
]
const MOUSE_W = 2.5
const MOUSE_H = 4.3

/** What the picture needs from the Controls page. */
export interface MapInput {
  layout: Layout
  keyName: (code: string) => string
  mouseName: (part: (typeof MOUSE_PARTS)[number]) => string
  on: (name: string) => OnKey[]
  blocked: (code: string) => string
  selected: string
}

/* ---------- names around the keyboard ---------- */
const FONT = 0.36 // label size, key units
const TIER = 0.6 // room per row of labels
const LABEL_GAP = 0.3

interface Callout {
  name: string
  text: string
  colour: string
  ax: number // the key's middle
  ay: number // its top (label above) or bottom (below), from the keyboard's top
  up: boolean
  tip: string
  tier: number
  lx: number // the label's middle
}

/** Rough width of `text` drawn at FONT in bold capitals. */
const textWidth = (text: string) => text.length * FONT * 0.68 + 0.1

/** Puts each side's labels in rows so none overlap, nearest the keyboard first. */
function arrange(callouts: Callout[], width: number): void {
  for (const up of [true, false]) {
    const side = callouts.filter(c => c.up === up).sort((a, b) => a.ax - b.ax)
    const ends: number[] = []
    for (const c of side) {
      const w = textWidth(c.text)
      const lx = Math.min(Math.max(c.ax, w / 2), width - w / 2)
      let tier = ends.findIndex(end => lx - w / 2 > end + LABEL_GAP)
      if (tier < 0) {
        tier = ends.length
        ends.push(-Infinity)
      }
      ends[tier] = lx + w / 2
      c.tier = tier
      c.lx = lx
    }
  }
}

export function renderMap(m: MapInput): string {
  const { caps, width: kbW } = keyboard(m.layout)
  const mx = kbW + 1.1 // the mouse's left edge
  const totalW = mx + MOUSE_W + 0.4
  const kbH = ROW_Y(5) + 1
  const my = (kbH - MOUSE_H) / 2 + 0.2
  const sel = m.selected.toUpperCase()
  const callouts: Callout[] = []
  const describe = (label: string, acts: OnKey[]) => {
    if (!acts.length) return { text: '', colour: '', tip: `${label}: nothing here. Click to give it an action.` }
    return {
      text: acts.map(a => a.short).join(' / ').toUpperCase(),
      colour: acts.length > 1 ? CLASH : colourOf(acts[0].cat),
      tip: `${label}: ${acts.map(a => a.title).join(', ')}${acts.length > 1 ? ' (two actions on one key)' : ''}`,
    }
  }
  const call = (name: string, d: { text: string; colour: string; tip: string }, ax: number, ay: number, up: boolean) =>
    callouts.push({ name, text: d.text, colour: d.colour, ax, ay, up, tip: d.tip, tier: 0, lx: ax })

  // Keys
  const keyEls = caps.map(c => {
    const name = m.keyName(c.code)
    const why = m.blocked(c.code) || (name ? '' : `${c.legend} can't be bound`)
    const acts = name && !why ? m.on(name) : []
    const d = describe(c.legend, acts)
    const up = c.y < 2.5
    if (d.text) call(name, d, c.x + (c.w - 0.1) / 2, up ? c.y : c.y + c.h - 0.1, up)
    const cls = ['kk', why ? 'off' : '', d.text ? 'bound' : '', name && name.toUpperCase() === sel ? 'sel' : ''].filter(Boolean).join(' ')
    const fs = c.legend.length > 3 ? 0.24 : c.legend.length > 1 ? 0.28 : 0.34
    return `<g class="${cls}"${d.text ? ` style="--c:${d.colour}"` : ''}${why ? '' : ` data-action="ctl-mapkey" data-name="${esc(name)}"`} data-tip="${esc(why || d.tip)}">`
      + `<rect x="${c.x}" y="${c.y}" width="${c.w - 0.1}" height="${c.h - 0.1}" rx="0.12"/>`
      + `<text x="${c.x + (c.w - 0.1) / 2}" y="${c.y + (c.h - 0.1) / 2}" font-size="${fs}">${esc(c.legend)}</text></g>`
  })

  // Mouse
  const half = MOUSE_W / 2
  const btnH = MOUSE_H * 0.42
  const wx = mx + half
  const zone = (id: string, shape: string, ax: number, ay: number, up: boolean) => {
    const p = MOUSE_PARTS.find(q => q[0] === id)!
    const name = m.mouseName(p)
    const d = describe(p[3], m.on(name))
    if (d.text) call(name, d, ax, ay, up)
    const cls = ['mz', d.text ? 'bound' : '', name.toUpperCase() === sel ? 'sel' : ''].filter(Boolean).join(' ')
    return `<g class="${cls}"${d.text ? ` style="--c:${d.colour}"` : ''} data-action="ctl-mapkey" data-name="${esc(name)}" data-tip="${esc(d.tip)}">${shape}</g>`
  }
  const mouse = `<rect class="mbody" x="${mx}" y="${my}" width="${MOUSE_W}" height="${MOUSE_H}" rx="${half}"/>`
    + zone('m1', `<path d="M${mx} ${my + half} A${half} ${half} 0 0 1 ${wx - 0.03} ${my} L${wx - 0.03} ${my + btnH} L${mx} ${my + btnH} Z"/>`, mx + half * 0.45, my + 0.17, true)
    + zone('m2', `<path d="M${wx + 0.03} ${my} A${half} ${half} 0 0 1 ${mx + MOUSE_W} ${my + half} L${mx + MOUSE_W} ${my + btnH} L${wx + 0.03} ${my + btnH} Z"/>`, mx + MOUSE_W - half * 0.45, my + 0.17, true)
    + zone('wu', `<rect x="${wx - 0.16}" y="${my + 0.3}" width="0.32" height="0.32" rx="0.08"/>`, wx, my + 0.3, true)
    + zone('m3', `<rect x="${wx - 0.16}" y="${my + 0.68}" width="0.32" height="0.38" rx="0.08"/>`, wx, my + 0.68, true)
    + zone('wd', `<rect x="${wx - 0.16}" y="${my + 1.12}" width="0.32" height="0.32" rx="0.08"/>`, wx, my + MOUSE_H, false)
    + zone('m5', `<rect x="${mx - 0.15}" y="${my + 1.75}" width="0.22" height="0.55" rx="0.07"/>`, mx - 0.04, my + MOUSE_H, false)
    + zone('m4', `<rect x="${mx - 0.15}" y="${my + 2.4}" width="0.22" height="0.55" rx="0.07"/>`, mx - 0.04, my + MOUSE_H, false)

  // Names and their lines
  arrange(callouts, totalW)
  const topRows = Math.max(1, ...callouts.filter(c => c.up).map(c => c.tier + 1))
  const bottomRows = Math.max(1, ...callouts.filter(c => !c.up).map(c => c.tier + 1))
  const top = topRows * TIER + 0.3 // where the keyboard starts
  const labelY = (c: Callout) => (c.up ? top - 0.32 - c.tier * TIER : top + kbH + 0.25 + c.tier * TIER + FONT * 0.75)
  // All lines first, then all names over them (outlined in the card's colour, so a line from
  // a key further in passes behind the names it crosses).
  const group = (c: Callout, inner: string) =>
    `<g class="co" style="--c:${c.colour}" data-action="ctl-mapkey" data-name="${esc(c.name)}" data-tip="${esc(c.tip)}">${inner}</g>`
  const lines = callouts
    .map(c => {
      const y1 = top + c.ay
      const y2 = c.up ? labelY(c) + 0.08 : labelY(c) - FONT * 0.85
      return group(c, `<line x1="${c.ax}" y1="${y1}" x2="${c.ax}" y2="${y2}"/><circle cx="${c.ax}" cy="${y1}" r="0.06"/>`)
    })
    .join('')
    + callouts.map(c => group(c, `<text x="${c.lx}" y="${labelY(c)}" font-size="${FONT}">${esc(c.text)}</text>`)).join('')
  const totalH = top + kbH + 0.3 + bottomRows * TIER + 0.15
  return `<svg class="kbm-svg" viewBox="-0.2 0 ${totalW + 0.2} ${totalH}" role="img" aria-label="Keyboard and mouse">`
    + `<g transform="translate(0 ${top})">${keyEls.join('')}${mouse}</g>${lines}</svg>`
}

/** The colour legend: the kinds of action on the shown keys. */
export function renderLegend(used: Set<Category>): string {
  return `<div class="kbm-legend">${CATEGORIES.filter(c => used.has(c[0])).map(([, name, colour]) => `<span><i style="background:${colour}"></i>${esc(name)}</span>`).join('')}</div>`
}

/** The panel under the picture for the selected key or button. */
export function renderPick(label: string, situation: string, acts: OnKey[], choices: [key: string, title: string][]): string {
  return `<div class="kbm-pick">
    <div class="kbm-pick-h"><span class="cap">${esc(label)}</span> <span class="small">in ${esc(situation)}</span></div>
    <div class="kbm-pick-acts">${acts.length
      ? acts.map(a => `<span class="chip"><i class="kbm-dot" style="background:${colourOf(a.cat)}"></i>${esc(a.title)}<button class="chip-x" data-action="ctl-mapunbind" data-key="${esc(a.key)}" data-tip="Take ${esc(label)} off this">×</button></span>`).join('')
      : '<span class="small">Nothing on this yet.</span>'}</div>
    <label class="kbm-pick-add"><span class="small">Give it an action:</span>
      <select data-select="ctl-mapassign"><option value="">Choose...</option>${choices.map(([k, t]) => `<option value="${esc(k)}">${esc(t)}</option>`).join('')}</select>
    </label>
  </div>`
}
