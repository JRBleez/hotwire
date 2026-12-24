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
  /** This is the action's main key: the one that gets its name in the picture. */
  primary: boolean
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
/** An ordinary five-button mouse: what each part sends. Extra buttons on a gaming mouse are
 *  given keys in its own software and show on the keyboard. */
export const MOUSE_PARTS: [id: string, label: string, name: string][] = [
  ['m1', 'Left click', 'Mouse1'],
  ['m2', 'Right click', 'Mouse2'],
  ['m3', 'Wheel click', 'Mouse3'],
  ['wu', 'Wheel up', 'WheelUp'],
  ['wd', 'Wheel down', 'WheelDown'],
  ['m5', 'Forward side button', 'Mouse5'],
  ['m4', 'Back side button', 'Mouse4'],
]
const MOUSE_W = 2.6
const MOUSE_H = 4.5
/** A plain mouse from above, front up, in its own units (0..MOUSE_W, 0..MOUSE_H). */
const MOUSE_BODY = 'M0.2 1.2 C0.2 0.25 2.4 0.25 2.4 1.2 C2.5 2 2.5 2.8 2.45 3.3 C2.4 4.6 0.2 4.6 0.15 3.3 C0.1 2.8 0.1 2 0.2 1.2 Z'

/** What the picture needs from the Controls page. */
export interface MapInput {
  layout: Layout
  keyName: (code: string) => string
  /** A mouse input's name in the active key file, from VODKA's (`Mouse4`, `WheelUp`). */
  mouseName: (name: string) => string
  on: (name: string) => OnKey[]
  blocked: (code: string) => string
  selected: string
  /** Name every key, not only each action's main key. */
  all: boolean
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
  /** A home-row key: its name may go above or below, wherever there's room. */
  flex: boolean
  /** Where its line starts if the name goes above / below. */
  ayUp: number
  ayDown: number
  tip: string
  tier: number
  lx: number // the label's middle
}

/** Rough width of `text` drawn at FONT in bold capitals. */
const textWidth = (text: string) => text.length * FONT * 0.68 + 0.1

/** Puts the names in rows above and below so none overlap, nearest the keyboard first. A
 *  home-row name goes to whichever side has room nearer the keyboard. */
function arrange(callouts: Callout[], width: number): void {
  const ends: Record<'up' | 'down', number[]> = { up: [], down: [] }
  const fit = (side: 'up' | 'down', lx: number, w: number) => {
    const t = ends[side].findIndex(end => lx - w / 2 > end + LABEL_GAP)
    return t < 0 ? ends[side].length : t
  }
  // Fixed names first, so the flexible ones fill the gaps.
  const order = [...callouts].sort((a, b) => Number(a.flex) - Number(b.flex) || a.ax - b.ax)
  for (const c of order) {
    const w = textWidth(c.text)
    const lx = Math.min(Math.max(c.ax, w / 2), width - w / 2)
    let side: 'up' | 'down' = c.up ? 'up' : 'down'
    if (c.flex) {
      const up = fit('up', lx, w)
      const down = fit('down', lx, w)
      side = up < down ? 'up' : 'down'
      c.up = side === 'up'
      c.ay = c.up ? c.ayUp : c.ayDown
    }
    const tier = fit(side, lx, w)
    if (tier === ends[side].length) ends[side].push(-Infinity)
    ends[side][tier] = lx + w / 2
    c.tier = tier
    c.lx = lx
  }
}

export function renderMap(m: MapInput): string {
  const { caps, width: kbW } = keyboard(m.layout)
  const mx = kbW + 1.3 // the mouse's left edge (the side buttons stick out a little)
  const totalW = mx + MOUSE_W + 0.4
  const kbH = ROW_Y(5) + 1
  const my = (kbH - MOUSE_H) / 2 + 0.2
  const sel = m.selected.toUpperCase()
  const callouts: Callout[] = []
  // The names drawn: each action's main key only (unless `all`), once per key name (both Shifts
  // are one key to the engine), and two actions on one key always.
  const named = new Set<string>()
  const describe = (label: string, name: string, acts: OnKey[]) => {
    if (!acts.length) return { text: '', colour: '', tip: `${label}: nothing here. Click to give it an action.`, label: false }
    const shown = m.all || acts.length > 1 ? acts : acts.filter(a => a.primary)
    const first = !named.has(name.toUpperCase())
    named.add(name.toUpperCase())
    return {
      text: shown.length && first ? shown.map(a => a.short).join(' / ').toUpperCase() : '',
      colour: acts.length > 1 ? CLASH : colourOf(acts[0].cat),
      tip: `${label}: ${acts.map(a => a.title).join(', ')}${acts.length > 1 ? ' (two actions on one key)' : ''}`,
      label: true,
    }
  }
  const call = (name: string, d: { text: string; colour: string; tip: string }, ax: number, ay: number, up: boolean, flex = false, ayUp = ay, ayDown = ay) => {
    if (d.text) callouts.push({ name, text: d.text, colour: d.colour, ax, ay, up, flex, ayUp, ayDown, tip: d.tip, tier: 0, lx: ax })
  }

  // The mouse
  const ox = mx
  const oy = my
  const zone = (id: string, shape: string, ax: number, ay: number, up: boolean) => {
    const p = MOUSE_PARTS.find(q => q[0] === id)!
    const name = m.mouseName(p[2])
    const d = describe(p[1], name, m.on(name))
    call(name, d, ox + ax, oy + ay, up)
    const cls = ['mz', d.label ? 'bound' : '', name.toUpperCase() === sel ? 'sel' : ''].filter(Boolean).join(' ')
    return `<g class="${cls}"${d.label ? ` style="--c:${d.colour}"` : ''} data-action="ctl-mapkey" data-name="${esc(name)}" data-tip="${esc(d.tip)}">${shape}</g>`
  }
  const r = (x: number, y: number, w: number, h: number, rx = 0.07) => `<rect x="${ox + x}" y="${oy + y}" width="${w}" height="${h}" rx="${rx}"/>`
  const clip = 'hw-mouse-body'
  const half = MOUSE_W / 2
  const split = 1.95 // where the two buttons end
  const mouse = `<defs><clipPath id="${clip}"><path transform="translate(${ox} ${oy})" d="${MOUSE_BODY}"/></clipPath></defs>`
    + `<path class="mbody" transform="translate(${ox} ${oy})" d="${MOUSE_BODY}"/>`
    + zone('m1', `<rect clip-path="url(#${clip})" x="${ox - 0.5}" y="${oy}" width="${half - 0.03 + 0.5}" height="${split}"/>`, 0.75, 0.45, true)
    + zone('m2', `<rect clip-path="url(#${clip})" x="${ox + half + 0.03}" y="${oy}" width="${half + 0.5}" height="${split}"/>`, MOUSE_W - 0.75, 0.45, true)
    + `<line class="mdiv" x1="${ox + half}" y1="${oy + 0.3}" x2="${ox + half}" y2="${oy + split}"/>`
    + zone('wu', r(half - 0.17, 0.6, 0.34, 0.3, 0.09), half, 0.6, true)
    + zone('m3', r(half - 0.17, 0.93, 0.34, 0.32, 0.09), half, MOUSE_H, false)
    + zone('wd', r(half - 0.17, 1.28, 0.34, 0.3, 0.09), half, MOUSE_H, false)
    // The side buttons, under the thumb on the left: forward in front, back behind.
    + zone('m5', r(-0.08, 2.1, 0.24, 0.48, 0.1), -0.08, MOUSE_H, false)
    + zone('m4', r(-0.08, 2.66, 0.24, 0.48, 0.1), -0.08, MOUSE_H, false)

  // Keys
  const keyEls = caps.map(c => {
    const name = m.keyName(c.code)
    const why = m.blocked(c.code) || (name ? '' : `${c.legend} can't be bound`)
    const acts = name && !why ? m.on(name) : []
    const d = describe(c.legend, name, acts)
    const up = c.y < 2.5
    const home = c.y > 2.5 && c.y < 3.5
    call(name, d, c.x + (c.w - 0.1) / 2, up ? c.y : c.y + c.h - 0.1, up, home, c.y, c.y + c.h - 0.1)
    const cls = ['kk', why ? 'off' : '', d.label ? 'bound' : '', name && name.toUpperCase() === sel ? 'sel' : ''].filter(Boolean).join(' ')
    const fs = c.legend.length > 3 ? 0.24 : c.legend.length > 1 ? 0.28 : 0.34
    return `<g class="${cls}"${d.label ? ` style="--c:${d.colour}"` : ''}${why ? '' : ` data-action="ctl-mapkey" data-name="${esc(name)}"`} data-tip="${esc(why || d.tip)}">`
      + `<rect x="${c.x}" y="${c.y}" width="${c.w - 0.1}" height="${c.h - 0.1}" rx="0.12"/>`
      + `<text x="${c.x + (c.w - 0.1) / 2}" y="${c.y + (c.h - 0.1) / 2}" font-size="${fs}">${esc(c.legend)}</text></g>`
  })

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
