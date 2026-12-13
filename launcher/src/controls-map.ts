/* ============================================================================
 * Hotwire — the keyboard and mouse picture on the Controls page.
 * Every key and mouse button shows what it does in the chosen situation (On foot, Driving, ...).
 * Click one to see what's on it and give it an action. Full size or tenkeyless keyboard.
 * Rendering only: page-controls.ts owns the binds and passes them in.
 * ============================================================================ */
import { esc } from './core'

export type Layout = 'full' | 'tkl'

/** One action on a key in the shown situation: its row key, short label and full title. */
export interface OnKey {
  key: string
  short: string
  title: string
}

/** A physical key: its `KeyboardEvent.code`, legend, width and position in key units. */
interface Cap {
  code: string
  legend: string
  x: number
  y: number
  w: number
  h: number
}

/* ---------- the keyboard (US ANSI) ---------- */
type Row = [code: string, legend: string, w?: number][]
const GAP = '' // a blank of the given width
const MAIN: Row[] = [
  [['Escape', 'Esc'], [GAP, '', 1], ['F1', 'F1'], ['F2', 'F2'], ['F3', 'F3'], ['F4', 'F4'], [GAP, '', 0.5], ['F5', 'F5'], ['F6', 'F6'], ['F7', 'F7'], ['F8', 'F8'], [GAP, '', 0.5], ['F9', 'F9'], ['F10', 'F10'], ['F11', 'F11'], ['F12', 'F12']],
  [['Backquote', '`'], ['Digit1', '1'], ['Digit2', '2'], ['Digit3', '3'], ['Digit4', '4'], ['Digit5', '5'], ['Digit6', '6'], ['Digit7', '7'], ['Digit8', '8'], ['Digit9', '9'], ['Digit0', '0'], ['Minus', '-'], ['Equal', '='], ['Backspace', 'Backspace', 2]],
  [['Tab', 'Tab', 1.5], ['KeyQ', 'Q'], ['KeyW', 'W'], ['KeyE', 'E'], ['KeyR', 'R'], ['KeyT', 'T'], ['KeyY', 'Y'], ['KeyU', 'U'], ['KeyI', 'I'], ['KeyO', 'O'], ['KeyP', 'P'], ['BracketLeft', '['], ['BracketRight', ']'], ['Backslash', '\\', 1.5]],
  [['CapsLock', 'Caps', 1.75], ['KeyA', 'A'], ['KeyS', 'S'], ['KeyD', 'D'], ['KeyF', 'F'], ['KeyG', 'G'], ['KeyH', 'H'], ['KeyJ', 'J'], ['KeyK', 'K'], ['KeyL', 'L'], ['Semicolon', ';'], ['Quote', "'"], ['Enter', 'Enter', 2.25]],
  [['ShiftLeft', 'Shift', 2.25], ['KeyZ', 'Z'], ['KeyX', 'X'], ['KeyC', 'C'], ['KeyV', 'V'], ['KeyB', 'B'], ['KeyN', 'N'], ['KeyM', 'M'], ['Comma', ','], ['Period', '.'], ['Slash', '/'], ['ShiftRight', 'Shift', 2.75]],
  [['ControlLeft', 'Ctrl', 1.25], ['MetaLeft', 'Win', 1.25], ['AltLeft', 'Alt', 1.25], ['Space', 'Space', 6.25], ['AltRight', 'Alt', 1.25], ['MetaRight', 'Win', 1.25], ['ContextMenu', 'Menu', 1.25], ['ControlRight', 'Ctrl', 1.25]],
]
/** The block between the main keys and the numpad, by row. */
const NAV: Row[] = [
  [['PrintScreen', 'PrtSc'], ['ScrollLock', 'ScrLk'], ['Pause', 'Pause']],
  [['Insert', 'Ins'], ['Home', 'Home'], ['PageUp', 'PgUp']],
  [['Delete', 'Del'], ['End', 'End'], ['PageDown', 'PgDn']],
  [],
  [[GAP, '', 1], ['ArrowUp', '↑'], [GAP, '', 1]],
  [['ArrowLeft', '←'], ['ArrowDown', '↓'], ['ArrowRight', '→']],
]

function layoutCaps(layout: Layout): { caps: Cap[]; width: number; height: number } {
  const caps: Cap[] = []
  const place = (rows: Row[], x0: number) => {
    rows.forEach((row, r) => {
      // The function row sits a little apart from the rest.
      const y = r === 0 ? 0 : r + 0.35
      let x = x0
      for (const [code, legend, w = 1] of row) {
        if (code) caps.push({ code, legend, x, y, w, h: 1 })
        x += w
      }
    })
  }
  place(MAIN, 0)
  place(NAV, 15.35)
  let width = 18.35
  if (layout === 'full') {
    const nx = 18.7
    const y = (r: number) => r + 0.35
    const k = (code: string, legend: string, col: number, row: number, w = 1, h = 1) => caps.push({ code, legend, x: nx + col, y: y(row), w, h })
    k('NumLock', 'Num', 0, 1); k('NumpadDivide', '/', 1, 1); k('NumpadMultiply', '*', 2, 1); k('NumpadSubtract', '-', 3, 1)
    k('Numpad7', '7', 0, 2); k('Numpad8', '8', 1, 2); k('Numpad9', '9', 2, 2); k('NumpadAdd', '+', 3, 2, 1, 2)
    k('Numpad4', '4', 0, 3); k('Numpad5', '5', 1, 3); k('Numpad6', '6', 2, 3)
    k('Numpad1', '1', 0, 4); k('Numpad2', '2', 1, 4); k('Numpad3', '3', 2, 4); k('NumpadEnter', 'Enter', 3, 4, 1, 2)
    k('Numpad0', '0', 0, 5, 2); k('NumpadDecimal', '.', 2, 5)
    width = nx + 4
  }
  return { caps, width, height: 6.35 }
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

/** What the picture needs from the Controls page. */
export interface MapInput {
  layout: Layout
  situation: string
  situations: [id: string, name: string][]
  /** The engine's name for a keyboard key (`KeyboardEvent.code`), or '' when it can't be bound. */
  keyName: (code: string) => string
  /** The engine's name for a mouse part. */
  mouseName: (part: (typeof MOUSE_PARTS)[number]) => string
  /** The actions on an engine key name in the shown situation. */
  on: (name: string) => OnKey[]
  /** Why a key can't be bound (engine hotkeys...), or ''. */
  blocked: (code: string) => string
  selected: string
}

const short = (acts: OnKey[]) => (acts.length === 0 ? '' : acts.length === 1 ? acts[0].short : `${acts[0].short} +${acts.length - 1}`)
const tipFor = (label: string, acts: OnKey[], why: string) =>
  why || (acts.length ? `${label}: ${acts.map(a => a.title).join(', ')}` : `${label}: nothing here. Click to give it an action.`)

export function renderMap(m: MapInput): string {
  const { caps, width, height } = layoutCaps(m.layout)
  const keys = caps
    .map(c => {
      const name = m.keyName(c.code)
      const why = m.blocked(c.code) || (name ? '' : `${c.legend} can't be bound`)
      const acts = name && !why ? m.on(name) : []
      const cls = ['kb-key', why ? 'off' : acts.length > 1 ? 'clash' : acts.length ? 'bound' : '', name && name.toUpperCase() === m.selected.toUpperCase() ? 'sel' : '']
        .filter(Boolean)
        .join(' ')
      const style = `left:calc(${c.x} * var(--u));top:calc(${c.y} * var(--u));width:calc(${c.w} * var(--u) - var(--g));height:calc(${c.h} * var(--u) - var(--g))`
      const act = short(acts)
      return `<button class="${cls}" style="${style}" ${why ? 'disabled' : `data-action="ctl-mapkey" data-name="${esc(name)}"`} data-tip="${esc(tipFor(c.legend, acts, why))}"><span class="kb-legend">${esc(c.legend)}</span>${act ? `<span class="kb-act">${esc(act)}</span>` : ''}</button>`
    })
    .join('')
  const parts = MOUSE_PARTS.map(p => {
    const name = m.mouseName(p)
    const acts = m.on(name)
    return { p, name, acts, sel: name.toUpperCase() === m.selected.toUpperCase() }
  })
  const zone = (id: string) => {
    const z = parts.find(x => x.p[0] === id)!
    const cls = ['ms-zone', `ms-${id}`, z.acts.length > 1 ? 'clash' : z.acts.length ? 'bound' : '', z.sel ? 'sel' : ''].filter(Boolean).join(' ')
    return `<button class="${cls}" data-action="ctl-mapkey" data-name="${esc(z.name)}" data-tip="${esc(tipFor(z.p[3], z.acts, ''))}" aria-label="${esc(z.p[3])}"></button>`
  }
  const legend = parts
    .map(z => `<button class="ms-row${z.sel ? ' sel' : ''}${z.acts.length > 1 ? ' clash' : ''}" data-action="ctl-mapkey" data-name="${esc(z.name)}"><span>${esc(z.p[3])}</span><b>${esc(z.acts.map(a => a.short).join(', ') || '—')}</b></button>`)
    .join('')
  return `<div class="kbm">
    <div class="kbm-keys" style="--cols:${width};--rows:${height}"><div class="kb-board">${keys}</div></div>
    <div class="kbm-mouse">
      <div class="ms-body">${zone('m1')}${zone('m2')}<div class="ms-wheel">${zone('wu')}${zone('m3')}${zone('wd')}</div>${zone('m5')}${zone('m4')}</div>
      <div class="ms-legend">${legend}</div>
    </div>
  </div>`
}

/** The panel under the picture for the selected key or button. */
export function renderPick(label: string, situation: string, acts: OnKey[], choices: [key: string, title: string][]): string {
  return `<div class="kbm-pick">
    <div class="kbm-pick-h"><span class="cap">${esc(label)}</span> <span class="small">in ${esc(situation)}</span></div>
    <div class="kbm-pick-acts">${acts.length
      ? acts.map(a => `<span class="chip">${esc(a.title)}<button class="chip-x" data-action="ctl-mapunbind" data-key="${esc(a.key)}" data-tip="Take ${esc(label)} off this">×</button></span>`).join('')
      : '<span class="small">Nothing on this yet.</span>'}</div>
    <label class="kbm-pick-add"><span class="small">Give it an action:</span>
      <select data-select="ctl-mapassign"><option value="">Choose...</option>${choices.map(([k, t]) => `<option value="${esc(k)}">${esc(t)}</option>`).join('')}</select>
    </label>
  </div>`
}
