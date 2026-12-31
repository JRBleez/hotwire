/* ============================================================================
 * Hotwire — Controls. One page, two key files:
 *   hotwire-controls.ini (Hotwire's engine): separate keys for each situation (On foot,
 *     Driving, Flying, Menus & map, Everywhere), every action named for what it does. The list
 *     of actions comes from the engine's own table (engine/.../hotwire_controls.rs), so the page
 *     always matches the engine.
 *   hotwire-actions.ini (the Advanced view): a key for one single control of the game. Its list is
 *     the engine's too (hotwire_keymap.rs).
 *   bindings.ini (VODKA, the backup): pad buttons like A = Space.
 * Press Change, then a key or mouse button. Esc cancels, Delete clears.
 * The two files are never mixed up: each engine's backend refuses the other's.
 * ============================================================================ */
import { invoke } from '@tauri-apps/api/core'
import { ENGINE_INFO, S, engine, esc, icons, notice, on, redraw, errorText, confirmDialog, askText, usesHotwireControls } from './core'
import type { Bindings, BindingsPayload } from './types'
import { renderLegend, renderMap, renderPick, type Category, type Layout, type OnKey } from './controls-map'

/* ---------- key names ---------- */
const LABELS: Record<string, string> = {
  SPACE: 'Space', ENTER: 'Enter', RETURN: 'Enter', ESC: 'Esc', ESCAPE: 'Esc', BACKSPACE: 'Backspace', TAB: 'Tab',
  CAPSLOCK: 'Caps Lock', CAPS: 'Caps Lock', SHIFT: 'Shift', LSHIFT: 'Left Shift', RSHIFT: 'Right Shift',
  CTRL: 'Ctrl', LCTRL: 'Left Ctrl', RCTRL: 'Right Ctrl', ALT: 'Alt', LALT: 'Left Alt', RALT: 'Right Alt',
  UP: 'Up', DOWN: 'Down', LEFT: 'Left', RIGHT: 'Right', PGUP: 'Page Up', PAGEUP: 'Page Up', PGDN: 'Page Down', PAGEDOWN: 'Page Down',
  INS: 'Insert', INSERT: 'Insert', DEL: 'Delete', DELETE: 'Delete', HOME: 'Home', END: 'End',
  MOUSE1: 'Left click', LMB: 'Left click', MOUSE2: 'Right click', RMB: 'Right click', MOUSE3: 'Middle click', MMB: 'Middle click',
  MOUSE4: 'Mouse back', MOUSE5: 'Mouse forward', WHEELUP: 'Wheel up', WHEELDOWN: 'Wheel down',
  NUMADD: 'Num +', NUMSUBTRACT: 'Num -', NUMMINUS: 'Num -', NUMMULTIPLY: 'Num *', NUMDIVIDE: 'Num /', NUMDECIMAL: 'Num .',
  COMMA: ',', PERIOD: '.', MINUS: '-', EQUALS: '=', PLUS: '+', SLASH: '/', BACKSLASH: '\\', SEMICOLON: ';',
  GRAVE: '`', TILDE: '~', QUOTE: "'", LBRACKET: '[', RBRACKET: ']',
  '0XBC': ',', '0XBE': '.', '0XBD': '-', '0XBB': '=', '0XBF': '/', '0XDC': '\\', '0XBA': ';', '0XC0': '`', '0XDE': "'",
  '0XDB': '[', '0XDD': ']', '0X6B': 'Num +', '0X6D': 'Num -', '0X6A': 'Num *', '0X6F': 'Num /', '0X6E': 'Num .',
}
function keyLabel(k: string): string {
  const u = k.trim().toUpperCase()
  if (LABELS[u]) return LABELS[u]
  const num = u.match(/^NUM(?:PAD)?(\d)$/)
  if (num) return `Num ${num[1]}`
  return u.length === 1 ? u : k
}

/** Punctuation and numpad operators: Hotwire's engine reads names, VODKA hex codes. */
const PUNCT_HOTWIRE: Record<string, string> = {
  Comma: 'Comma', Period: 'Period', Minus: 'Minus', Equal: 'Equals', Slash: 'Slash', Backslash: 'Backslash',
  Semicolon: 'Semicolon', Backquote: 'Grave', Quote: 'Quote', BracketLeft: 'LBracket', BracketRight: 'RBracket',
  NumpadAdd: 'NumAdd', NumpadSubtract: 'NumSubtract', NumpadMultiply: 'NumMultiply', NumpadDivide: 'NumDivide', NumpadDecimal: 'NumDecimal',
}
const PUNCT_VK: Record<string, string> = {
  Comma: '0xBC', Period: '0xBE', Minus: '0xBD', Equal: '0xBB', Slash: '0xBF', Backslash: '0xDC', Semicolon: '0xBA',
  Backquote: '0xC0', Quote: '0xDE', BracketLeft: '0xDB', BracketRight: '0xDD',
  NumpadAdd: '0x6B', NumpadSubtract: '0x6D', NumpadMultiply: '0x6A', NumpadDivide: '0x6F', NumpadDecimal: '0x6E',
}
const NAMED: Record<string, string> = {
  Space: 'Space', Enter: 'Enter', NumpadEnter: 'Enter', Backspace: 'Backspace', Tab: 'Tab', CapsLock: 'CapsLock',
  ShiftLeft: 'Shift', ShiftRight: 'Shift', ControlLeft: 'Ctrl', ControlRight: 'Ctrl', AltLeft: 'Alt', AltRight: 'Alt',
  ArrowUp: 'Up', ArrowDown: 'Down', ArrowLeft: 'Left', ArrowRight: 'Right', Home: 'Home', End: 'End',
  PageUp: 'PageUp', PageDown: 'PageDown', Insert: 'Insert',
  // (Not through Change, where Esc cancels and Delete clears; the keyboard picture can bind them.)
  Escape: 'Esc', Delete: 'Delete',
}
/** A keyboard key as the active engine's file names it, or '' when it has no name for it. */
function keyName(code: string): string {
  const hw = usesHotwireControls()
  let m = code.match(/^Key([A-Z])$/)
  if (m) return m[1]
  m = code.match(/^Digit(\d)$/)
  if (m) return m[1]
  // F13-F24: what G Hub and similar software give extra mouse buttons (Hotwire's engine reads them).
  m = code.match(/^F(\d{1,2})$/)
  if (m && Number(m[1]) <= (hw ? 24 : 12)) return `F${m[1]}`
  m = code.match(/^Numpad(\d)$/)
  if (m) return `Num${m[1]}`
  if (NAMED[code]) return NAMED[code]
  return (hw ? PUNCT_HOTWIRE : PUNCT_VK)[code] ?? ''
}
const mouseName = (n: 3 | 4 | 5) => `Mouse${n}`

function list(v: string | string[] | undefined): string[] {
  const parts = Array.isArray(v) ? v : String(v ?? '').split(',')
  const out: string[] = []
  for (const p of parts) {
    const t = p.trim()
    if (t && t.toLowerCase() !== 'none' && !out.some(o => o.toUpperCase() === t.toUpperCase())) out.push(t)
  }
  return out
}
const norm = (v: string | string[] | undefined) => (list(v).length ? list(v).map(k => k.toUpperCase()).join(', ') : 'NONE')
const same = (a: string, b: string) => a.toUpperCase() === b.toUpperCase()

/* ---------- binds: [key, group, title, desc] ---------- */
type Bind = [key: string, group: string, title: string, desc: string]

/* ---------- Hotwire's engine: hotwire-controls.ini ---------- */
interface HwSection { id: string; title: string; about: string }
interface HwAction { key: string; section: string; label: string; short: string; about: string; default: string[]; single: boolean; pad: string }
/** A key that interferes (`hotwire_controls.rs` `interference`): kind, the situation it happens in, the key, the actions (the winner first). */
interface Issue { kind: 'clash' | 'shadowed' | 'reserved'; section: string; key: string; actions: string[]; note: string }
interface HwPayload { path: string; exists: boolean; sections: HwSection[]; actions: HwAction[]; keys: Record<string, string[]>; settings: Record<string, string>; ignored: string[]; issues?: Issue[] }
/** One control of the game (`advanced.rs`), with the key it has now and how it got it. */
interface AdvControl { control: string; name: string; label: string; basis: string; group: string; keys: string[]; how: 'own' | 'linked' | 'default' | 'button' | 'stick'; default: string[]; link: string | null; takenBy: string | null }
interface AdvPayload { path: string; groups: { id: string; title: string }[]; controls: AdvControl[] }
/** Stock key layouts and the player's saved ones (`layouts.rs`). */
interface LayoutsPayload { folder: string; stock: { id: string; name: string; about: string }[]; saved: string[]; current: string | null }

/** The controller input behind each action, in words (VODKA's names in the engine's table). */
const PAD_WORDS: Record<string, string> = {
  A: 'A', B: 'B', X: 'X', Y: 'Y', LB: 'LB', RB: 'RB', LT: 'LT', RT: 'RT', LS: 'LS', RS: 'RS', Menu: 'Start', View: 'View',
  DpadUp: 'D-pad up', DpadDown: 'D-pad down', DpadLeft: 'D-pad left', DpadRight: 'D-pad right',
  MoveUp: 'Left stick', MoveDown: 'Left stick', MoveLeft: 'Left stick', MoveRight: 'Left stick',
  LookUp: 'Right stick', LookDown: 'Right stick', LookLeft: 'Right stick', LookRight: 'Right stick',
  Focus: 'LS + RS', Horn: 'LS', Handbrake: 'A', LeanForward: 'Left stick', LeanBack: 'Left stick',
  AircraftYawLeft: 'X', AircraftYawRight: 'B', AircraftPitchForward: 'Left stick', AircraftPitchBack: 'Left stick', AircraftGear: 'LS',
}
/** At the wheel and in the pilot's seat VODKA turns these into triggers (drive-by fire into RB). */
const PAD_AT_THE_WHEEL: Record<string, string> = {
  'driving.gas': 'RT', 'driving.brake': 'LT', 'driving.shoot': 'RB', 'flying.throttle_up': 'RT', 'flying.throttle_down': 'LT',
}
/** The kind of action each Hotwire action is, for the picture's colours. */
function hwCategory(key: string): Category {
  const [section, id] = key.split('.')
  if (section === 'menus' || section === 'shops' || section === 'rental') return 'menus'
  if (section === 'swimming' || section === 'parachute') return 'move'
  if (section === 'wheel') return id.startsWith('dpad_') ? 'menus' : 'combat'
  if (section === 'everywhere') return id === 'look_behind' ? 'combat' : id === 'interact' ? 'vehicle' : id === 'mouse_stick' ? 'special' : 'menus'
  if (/^(walk_|sprint|jump|crouch|dive|auto_sprint|gas|brake|steer_|handbrake|lean_|throttle_|yaw_|pitch_|roll_)/.test(id)) return 'move'
  if (/^(aim|shoot|fire|reload|cover|weapon_wheel|wheel|focus|quick_throw|switch_shoulder|look_behind)$/.test(id)) return 'combat'
  if (/^(stick_|free_look)/.test(id)) return 'special'
  return 'vehicle'
}
/** Same-key pairs that are fine (one works under water, the other on land; leaning is for bikes, where looking behind steps aside). */
const HW_SHARED = [['foot.crouch', 'foot.dive'], ['driving.lean_forward', 'driving.look_behind'], ['driving.lean_back', 'driving.look_behind']]
/** The four movement binds share one name on the forward key in the picture. */
const HW_MOVE: Record<string, [string[], string]> = {
  foot: [['foot.walk_forward', 'foot.walk_back', 'foot.walk_left', 'foot.walk_right'], 'Move'],
  driving: [['driving.gas', 'driving.brake', 'driving.steer_left', 'driving.steer_right'], 'Drive'],
  menus: [['menus.up', 'menus.down', 'menus.left', 'menus.right'], 'Navigate'],
  shops: [['shops.up', 'shops.down', 'shops.left', 'shops.right'], 'Navigate'],
}

/* ---------- VODKA: bindings.ini ---------- */
const GROUPS: [string, string, string][] = [
  ['options', 'Mouse & options', ''],
  ['foot', 'On foot', 'The (A), (X), (LS)... after a name is the controller button that key presses.'],
  ['driving', 'Driving', 'At the wheel these replace the key\'s on-foot action.'],
  ['menus', 'Menus & phone', 'The arrow keys are the D-pad by default.'],
  ['puzzle', 'Camera & puzzles', 'For minigames and puzzles that use the sticks.'],
  ['flying', 'Flying', 'Pilot seat only.'],
]
const VODKA_BINDS: Bind[] = [
  ['MoveUp', 'foot', 'Move forward / Gas', 'Forward on foot, gas with Keyboard driving on.'],
  ['MoveDown', 'foot', 'Move back / Brake', 'Back on foot, brake / reverse with Keyboard driving on.'],
  ['MoveLeft', 'foot', 'Move left / Steer left', ''],
  ['MoveRight', 'foot', 'Move right / Steer right', ''],
  ['A', 'foot', 'Jump / Confirm  (A)', 'Pad A: jump on foot, confirm in menus.'],
  ['LS', 'foot', 'Sprint / Horn  (LS)', 'Left stick click: sprint on foot, horn in vehicles.'],
  ['X', 'foot', 'Melee  (X)', 'Pad X: melee and contextual actions.'],
  ['B', 'foot', 'Reload / Crouch / Back  (B)', 'Pad B: reload, crouch, back in menus.'],
  ['Y', 'foot', 'Enter / Hijack  (Y)', 'Enter, hijack or exit vehicles.'],
  ['LB', 'foot', 'Weapon wheel  (LB)', 'Hold to open the weapon wheel.'],
  ['RB', 'foot', 'Cover / Next item  (RB)', 'Take cover, next inventory panel.'],
  ['RS', 'foot', 'Look behind  (RS)', 'Right stick click.'],
  ['RT', 'foot', 'Shoot / Gas  (RT)', 'Right trigger.'],
  ['LT', 'foot', 'Aim / Brake  (LT)', 'Left trigger.'],
  ['Focus', 'foot', 'Focus / Special  (LS+RS)', 'Presses both sticks together.'],
  ['Sprint', 'foot', 'Auto-sprint key (optional)', 'Hold while moving to sprint the way Sprint mode says.'],
  ['QuickThrow', 'foot', 'Quick throw / detonate', 'VODKA extra.'],
  ['SwitchShoulder', 'foot', 'Swap camera shoulder', 'VODKA extra.'],
  ['Dive', 'foot', 'Dive (underwater)', 'VODKA extra.'],
  ['Handbrake', 'driving', 'Handbrake', 'Needs Keyboard driving on.'],
  ['Headlights', 'driving', 'Headlights', ''],
  ['VehicleAim', 'driving', 'Drive-by aim (no brake)', ''],
  ['Menu', 'menus', 'Pause / Menu  (Start)', ''],
  ['View', 'menus', 'Camera / View  (Back)', ''],
  ['DpadUp', 'menus', 'Phone  (D-pad Up)', ''],
  ['DpadDown', 'menus', 'D-pad Down', ''],
  ['DpadLeft', 'menus', 'D-pad Left (radio)', ''],
  ['DpadRight', 'menus', 'D-pad Right (interact)', ''],
  ['RightStickMouse', 'puzzle', 'Mouse as right stick (hold)', 'Minigames.'],
  ['LookUp', 'puzzle', 'Right stick up', ''],
  ['LookDown', 'puzzle', 'Right stick down', ''],
  ['LookLeft', 'puzzle', 'Right stick left', ''],
  ['LookRight', 'puzzle', 'Right stick right', ''],
  ['AircraftYawLeft', 'flying', 'Yaw left', ''],
  ['AircraftYawRight', 'flying', 'Yaw right', ''],
]
/** What a VODKA bind does in each situation, short, for the keyboard picture. VODKA sends one
 *  controller button per key, so the same key does the button's job in every situation. */
const VODKA_SHORT: Record<string, Partial<Record<string, string>>> = {
  MoveUp: { foot: 'Forward', driving: 'Gas' }, MoveDown: { foot: 'Back', driving: 'Brake' },
  MoveLeft: { foot: 'Left', driving: 'Steer left' }, MoveRight: { foot: 'Right', driving: 'Steer right' },
  A: { foot: 'Jump', menus: 'Confirm' }, LS: { foot: 'Sprint', driving: 'Horn' }, X: { foot: 'Melee' },
  B: { foot: 'Reload / crouch', menus: 'Back' }, Y: { foot: 'Enter vehicle', driving: 'Exit vehicle' },
  LB: { foot: 'Weapon wheel' }, RB: { foot: 'Cover' }, RS: { foot: 'Look behind', driving: 'Look behind' },
  RT: { foot: 'Shoot', driving: 'Gas' }, LT: { foot: 'Aim', driving: 'Brake' }, Focus: { foot: 'Focus' },
  Sprint: { foot: 'Auto-sprint' }, QuickThrow: { foot: 'Quick throw' }, SwitchShoulder: { foot: 'Shoulder' }, Dive: { foot: 'Dive' },
  Handbrake: { driving: 'Handbrake' }, Headlights: { driving: 'Headlights' }, VehicleAim: { driving: 'Drive-by aim' },
  Menu: { foot: 'Pause', driving: 'Pause', menus: 'Pause', flying: 'Pause' }, View: { foot: 'Camera', driving: 'Camera', menus: 'View', flying: 'Camera' },
  DpadUp: { foot: 'Phone', driving: 'Phone', menus: 'Up' }, DpadDown: { menus: 'Down' },
  DpadLeft: { foot: 'Radio', driving: 'Radio', menus: 'Left' }, DpadRight: { foot: 'Interact', menus: 'Right' },
  RightStickMouse: { puzzle: 'Mouse as stick' }, LookUp: { puzzle: 'Stick up' }, LookDown: { puzzle: 'Stick down' },
  LookLeft: { puzzle: 'Stick left' }, LookRight: { puzzle: 'Stick right' },
  AircraftYawLeft: { flying: 'Yaw left' }, AircraftYawRight: { flying: 'Yaw right' },
}
const VODKA_CAT: Record<string, Category> = {
  MoveUp: 'move', MoveDown: 'move', MoveLeft: 'move', MoveRight: 'move', A: 'move', LS: 'move', Sprint: 'move', Dive: 'move',
  RT: 'combat', LT: 'combat', X: 'combat', B: 'combat', LB: 'combat', RB: 'combat', RS: 'combat', Focus: 'combat', QuickThrow: 'combat', SwitchShoulder: 'combat',
  Y: 'vehicle', Handbrake: 'vehicle', Headlights: 'vehicle', VehicleAim: 'vehicle', DpadRight: 'vehicle',
  Menu: 'menus', View: 'menus', DpadUp: 'menus', DpadDown: 'menus', DpadLeft: 'menus',
  RightStickMouse: 'special', LookUp: 'special', LookDown: 'special', LookLeft: 'special', LookRight: 'special', AircraftYawLeft: 'special', AircraftYawRight: 'special',
}
/** LarpCity's Classic PC layout, written as VODKA pad buttons. */
const VODKA_LARP_STYLE: Record<string, string[]> = {
  Handbrake: ['Space'], Headlights: ['H'], QuickThrow: ['G'], SwitchShoulder: [], Dive: ['Ctrl'], VehicleAim: ['Mouse2'],
  AircraftYawLeft: ['Q'], AircraftYawRight: ['E'], Focus: ['CapsLock'], RightStickMouse: ['Alt'],
  MoveUp: ['W'], MoveDown: ['S'], MoveLeft: ['A'], MoveRight: ['D'], Sprint: [], RT: ['Mouse1', 'X'], LT: ['Mouse2', 'Z'],
  A: ['Space', 'Enter'], B: ['Ctrl', 'Backspace'], X: ['B'], Y: ['F', 'E'], LB: ['Tab'], RB: ['Q', 'Mouse3'], LS: ['Shift'],
  RS: ['C'], Menu: ['Esc', 'P'], View: ['V', 'M'], DpadUp: ['Up', 'T'], DpadDown: ['Down'], DpadLeft: ['Left'], DpadRight: ['Right'],
  LookUp: ['I'], LookDown: ['K'], LookLeft: ['J'], LookRight: ['L'],
}
/** VODKA reads these as one key only; a second key makes it reject the whole bindings.ini. */
const VODKA_SINGLE = new Set(['Headlights', 'QuickThrow', 'SwitchShoulder', 'Dive', 'VehicleAim', 'Handbrake', 'AircraftYawLeft', 'AircraftYawRight', 'RightStickMouse'])

/* ---------- state ---------- */
let group = 'foot'
let capture: { key: string; add: boolean } | null = null
let cancelledAt = 0
let cancelledKey = ''
// Hotwire
let hwSaved: HwPayload | null = null
let hwKeys: Record<string, string[]> = {}
let hwSettings: Record<string, string> = {}
let layouts: LayoutsPayload | null = null
let adv: AdvPayload | null = null
let advError = ''
/** Advanced changes not saved yet: the keys, or null for the default again. */
let advEdit: Record<string, string[] | null> = {}
let advGroup = 'foot'
let advSearch = ''
let layoutPick = ''
// VODKA
let vodkaSaved: Bindings | null = null
let vodkaEdit: Bindings | null = null
let loadError = ''
let loading = false
let loadedKey = ''
// The keyboard and mouse picture
let mapPick = ''
/** Controls page view: the keys list with the picture, the editor, or every single control. */
type View = 'keys' | 'editor' | 'advanced'
const asView = (v: string | null | undefined): View => (v === 'editor' || v === 'advanced' ? v : 'keys')
let view: View = (() => { try { return asView(localStorage.getItem('hotwire.controlsView')) } catch { return 'keys' } })()
/** Interfering keys for the keys as edited (saved ones from the payload, then `check_controls`). */
let issues: Issue[] = []
let issuesSeq = 0
let edSearch = ''
let edSit = 'foot'
/** The action the editor scrolls to and marks (from an interference's Show). */
let edFocus = ''
/** The editor's key slot being changed (0 the main key, 1 the second). */
let edSlot = -1
let mapLayout: Layout = (() => { try { return localStorage.getItem('hotwire.keyboardLayout') === 'tkl' ? 'tkl' : 'full' } catch { return 'full' } })()
let mapAll = (() => { try { return localStorage.getItem('hotwire.keyboardNames') === 'all' } catch { return false } })()
let mapShown = (() => { try { return localStorage.getItem('hotwire.keyboardMap') !== 'hidden' } catch { return true } })()

function loadKey(): string {
  return `${engine()}|${S.config.paths.larpExe}|${S.config.paths.bindings}|${S.config.paths.gameDir}|${S.config.paths.dataDir}`
}

function takeHotwire(payload: HwPayload): void {
  hwSaved = payload
  hwKeys = structuredClone(payload.keys)
  hwSettings = { ...payload.settings }
  issues = payload.issues ?? []
  issuesSeq++
}

/** Asks the engine's own rules which keys interfere with the keys as edited now. */
async function refreshIssues(): Promise<void> {
  if (!usesHotwireControls() || !hwSaved) return
  const seq = ++issuesSeq
  try {
    const found = await invoke<Issue[]>('check_controls', { config: S.config, keys: hwChanges().keys })
    if (seq !== issuesSeq) return
    issues = found
    redraw()
  } catch { /* the list stays as it was; Save still says what's wrong */ }
}

export async function loadControls(force = false): Promise<void> {
  const key = loadKey()
  if (!force && key === loadedKey) return
  loadedKey = key
  loadError = ''
  capture = null
  advEdit = {}
  loading = true
  try {
    if (usesHotwireControls()) {
      takeHotwire(await invoke<HwPayload>('load_controls', { config: S.config }))
      await loadLayouts()
    } else {
      const payload = await invoke<BindingsPayload>('load_bindings', { bindingsPath: S.config.paths.bindings, gameDir: S.config.paths.gameDir })
      vodkaSaved = payload.bindings
      vodkaEdit = structuredClone(payload.bindings)
    }
  } catch (error) {
    loadError = errorText(error)
  } finally {
    loading = false
  }
}
async function loadLayouts(): Promise<void> {
  try {
    layouts = await invoke<LayoutsPayload>('list_layouts', { config: S.config })
    if (!layoutPick || !layoutName(layoutPick)) layoutPick = layouts.current ?? 'stock:hotwire'
  } catch (error) {
    layouts = null
    notice(error, true)
  }
  await loadAdvanced()
}
/** The Advanced list for the saved files (single controls follow the keys they go with). */
async function loadAdvanced(): Promise<void> {
  try {
    adv = await invoke<AdvPayload>('load_advanced', { config: S.config })
    advError = ''
  } catch (error) {
    adv = null
    advError = errorText(error)
  }
}
/** A layout's name, from `stock:<id>` / `saved:<name>`. */
function layoutName(which: string): string {
  const [kind, id] = [which.slice(0, which.indexOf(':')), which.slice(which.indexOf(':') + 1)]
  if (kind === 'stock') return layouts?.stock.find(l => l.id === id)?.name ?? ''
  return kind === 'saved' && layouts?.saved.includes(id) ? id : ''
}
function renderLayouts(): string {
  if (!layouts) return ''
  const options = [
    `<optgroup label="Stock">${layouts.stock.map(l => `<option value="stock:${esc(l.id)}"${layoutPick === `stock:${l.id}` ? ' selected' : ''}>${esc(l.name)}</option>`).join('')}</optgroup>`,
    layouts.saved.length ? `<optgroup label="Saved">${layouts.saved.map(n => `<option value="saved:${esc(n)}"${layoutPick === `saved:${n}` ? ' selected' : ''}>${esc(n)}</option>`).join('')}</optgroup>` : '',
  ].join('')
  const current = layouts.current ? layoutName(layouts.current) : ''
  const pending = Object.keys(hwChanges().keys).length > 0
  const about = layoutPick.startsWith('stock:') ? layouts.stock.find(l => `stock:${l.id}` === layoutPick)?.about ?? '' : 'One of your saved layouts.'
  const inUse = layoutPick === layouts.current
  return `<div class="layouts">
    <div class="hstack" style="gap:8px;flex-wrap:wrap">
      <span class="small">Layout</span>
      <div class="select"><select data-select="ctl-layout">${options}</select></div>
      <button class="btn sm" data-action="ctl-layout-use"${inUse && !pending ? ' disabled' : ''} data-tip="Put this layout's keys in every situation. Your mouse settings stay, and keys that aren't saved anywhere are saved first.">${inUse && !pending ? 'In use' : 'Use'}</button>
      <button class="btn sm ghost" data-action="ctl-layout-save" data-tip="Save your current keys as a layout of your own">Save as...</button>
      ${layoutPick.startsWith('saved:') ? `<button class="btn sm ghost" data-action="ctl-layout-delete" data-tip="Remove this saved layout">Delete</button>` : ''}
    </div>
    <div class="small" style="margin-top:6px">${esc(about)} <span class="muted">Now: ${current ? esc(current) : 'your own keys (Save as... to keep them)'}${pending ? ', with changes not saved yet' : ''}.</span></div>
  </div>`
}
on.select['ctl-layout'] = (_t, value) => { layoutPick = value; redraw() }
on.action['ctl-layout-use'] = async () => {
  const name = layoutName(layoutPick)
  if (!name) return
  const pending = Object.keys(hwChanges().keys).length > 0
  const text = `Put ${name}'s keys in every situation? Your mouse settings stay.${pending ? ' Your changes that aren\'t saved yet are dropped.' : ''} If your current keys aren't saved as a layout, they're saved first, so you can switch back.`
  if (!(await confirmDialog(`Use ${name}`, text, 'Use layout'))) return
  try {
    const applied = await invoke<{ controls: HwPayload; kept: string | null }>('apply_layout', { config: S.config, which: layoutPick })
    takeHotwire(applied.controls)
    await loadLayouts()
    notice(applied.kept ? `${name} keys saved. Your previous keys are saved as "${applied.kept}".` : `${name} keys saved.`)
  } catch (error) {
    notice(error, true)
  }
  redraw()
}
on.action['ctl-layout-save'] = async () => {
  if (Object.keys(hwChanges().keys).length && !(await confirmDialog('Save as a layout', 'This saves the keys in your key file. You have changes that aren\'t saved yet: press Save first to include them.', 'Save without them'))) return
  const name = await askText('Save as a layout', 'A name for your current keys (letters, numbers, spaces, - and _).', layoutPick.startsWith('saved:') ? layoutName(layoutPick) : '', 'Save')
  if (!name) return
  if (layouts?.saved.some(n => n.toLowerCase() === name.toLowerCase()) && !(await confirmDialog('Replace layout', `Replace your saved layout "${name}" with your current keys?`, 'Replace'))) return
  try {
    layouts = await invoke<LayoutsPayload>('save_layout', { config: S.config, name })
    layoutPick = `saved:${layouts.saved.find(n => n.toLowerCase() === name.toLowerCase()) ?? name}`
    notice(`Saved as "${name}".`)
  } catch (error) {
    notice(error, true)
  }
  redraw()
}
on.action['ctl-layout-delete'] = async () => {
  const name = layoutName(layoutPick)
  if (!name || !(await confirmDialog('Delete layout', `Remove your saved layout "${name}"? Your current keys don't change.`, 'Delete'))) return
  try {
    layouts = await invoke<LayoutsPayload>('delete_layout', { config: S.config, name })
    layoutPick = layouts.current ?? 'stock:hotwire'
    notice(`Removed "${name}".`)
  } catch (error) {
    notice(error, true)
  }
  redraw()
}

export function forgetControls(): void {
  loadedKey = ''
  hwSaved = null
  vodkaSaved = null
}

/* ---------- changes ---------- */
function hwChanges(): { keys: Record<string, string[]>; settings: Record<string, string> } {
  const keys: Record<string, string[]> = {}
  const settings: Record<string, string> = {}
  if (!hwSaved) return { keys, settings }
  for (const [k, v] of Object.entries(hwKeys)) if (norm(v) !== norm(hwSaved.keys[k])) keys[k] = list(v)
  for (const [k, v] of Object.entries(hwSettings)) if (String(v) !== String(hwSaved.settings[k] ?? '')) settings[k] = v
  return { keys, settings }
}
function vodkaChanges(): number {
  if (!vodkaSaved || !vodkaEdit) return 0
  let n = 0
  for (const k of new Set([...Object.keys(vodkaSaved.keys), ...Object.keys(vodkaEdit.keys)])) {
    if (norm(vodkaSaved.keys[k]) !== norm(vodkaEdit.keys[k])) n++
  }
  for (const k of ['sensitivity', 'nativeAim', 'aimSensitivity', 'invertY', 'menuMouse', 'prompts', 'keyboardDriving', 'vehicleAutoCenter', 'nativeActions', 'wheelWeaponSwitch', 'sprintMode'] as (keyof Bindings)[]) {
    if (JSON.stringify(vodkaSaved[k]) !== JSON.stringify(vodkaEdit[k])) n++
  }
  return n
}

export function controlsDirty(): number {
  if (usesHotwireControls()) {
    const c = hwChanges()
    return Object.keys(c.keys).length + Object.keys(c.settings).length + Object.keys(advEdit).length
  }
  return vodkaChanges()
}

/* ---------- binds ---------- */
function hwAction(key: string): HwAction | undefined {
  return hwSaved?.actions.find(a => a.key === key)
}
/** Advanced rows use the same key boxes as the actions, as `adv:<CONTROL>`. */
const advOf = (key: string) => (key.startsWith('adv:') ? adv?.controls.find(c => c.control === key.slice(4)) : undefined)
function singleKey(key: string): boolean {
  return usesHotwireControls() ? !!hwAction(key)?.single : VODKA_SINGLE.has(key)
}
function bindValue(key: string): string[] {
  const single = advOf(key)
  if (single) {
    const mine = advEdit[single.control]
    return mine === undefined ? single.keys : mine ?? single.default
  }
  return usesHotwireControls() ? list(hwKeys[key]) : list(vodkaEdit?.keys[key])
}
function bindSaved(key: string): string[] {
  return usesHotwireControls() ? list(hwSaved?.keys[key]) : list(vodkaSaved?.keys[key])
}
function bindDefault(key: string): string[] | undefined {
  return usesHotwireControls() ? hwAction(key)?.default : VODKA_LARP_STYLE[key]
}
function allBinds(): Bind[] {
  if (!usesHotwireControls()) return VODKA_BINDS
  return (hwSaved?.actions ?? []).map(a => [a.key, a.section, a.label, a.about] as Bind)
}
function groupsShown(): [string, string, string][] {
  if (!usesHotwireControls()) return GROUPS
  return [['options', 'Mouse & options', ''], ...(hwSaved?.sections ?? []).map(s => [s.id, s.title, s.about] as [string, string, string])]
}

function clashes(binds: Bind[]): Map<string, string[]> {
  const byKey = new Map<string, Bind[]>()
  for (const b of binds) for (const k of bindValue(b[0])) {
    const id = `${b[1]}|${k.toUpperCase()}`
    byKey.set(id, [...(byKey.get(id) ?? []), b])
  }
  const fine = (a: string, b: string) => usesHotwireControls() && HW_SHARED.some(([x, y]) => (x === a && y === b) || (x === b && y === a))
  const out = new Map<string, string[]>()
  for (const b of binds) {
    const others = new Set<string>()
    for (const k of bindValue(b[0])) for (const o of byKey.get(`${b[1]}|${k.toUpperCase()}`) ?? []) if (o !== b && !fine(o[0], b[0])) others.add(o[2].replace(/\s+\(.*$/, ''))
    if (others.size) out.set(b[0], [...others])
  }
  return out
}

/* ---------- rendering ---------- */
function bindRow(b: Bind, clash?: string[]): string {
  const [key, , title, desc] = b
  const cur = bindValue(key)
  const dirty = norm(cur) !== norm(bindSaved(key))
  const capturing = capture?.key === key
  const caps = capturing
    ? `<span class="capturing-text">${capture!.add ? 'Press the extra key...' : 'Press a key or mouse button...'}</span><span class="small" style="width:100%">Esc cancels, Delete clears</span>`
    : cur.length
      ? cur.map(k => `<span class="cap" data-tip="${esc(k)}">${esc(keyLabel(k))}</span>`).join('')
      : '<span class="cap none">No key</span>'
  const def = bindDefault(key)
  const pad = usesHotwireControls() ? PAD_AT_THE_WHEEL[key] ?? PAD_WORDS[hwAction(key)?.pad ?? ''] : undefined
  const tags = `${pad ? `<span class="tag engine" data-tip="The controller button this presses">${esc(pad)}</span>` : ''}${dirty ? '<span class="tag unsaved">Not saved</span>' : ''}${clash ? `<span class="tag clash">Same key as ${esc(clash.join(', '))}</span>` : ''}`
  const defName = usesHotwireControls() ? 'Hotwire\'s default key' : 'the LarpCity Classic PC key'
  return `<div class="row${dirty ? ' dirty' : ''}${capturing ? ' capturing' : ''}">
    <div class="row-info"><div class="row-title">${esc(title)}${tags}</div>${desc ? `<div class="row-desc">${esc(desc)}</div>` : ''}</div>
    <div class="caps">${caps}</div>
    <div class="row-ctl">
      <button class="btn sm" style="min-width:78px" data-action="ctl-change" data-key="${esc(key)}" data-tip="Then press the new key or mouse button">${capturing ? 'Cancel' : 'Change'}</button>
      ${singleKey(key) ? `<button class="icon-btn" style="visibility:hidden" tabindex="-1" aria-hidden="true">${icons.plus}</button>` : `<button class="icon-btn" data-action="ctl-add" data-key="${esc(key)}" data-tip="Add a second key for this">${icons.plus}</button>`}
      <button class="icon-btn" data-action="ctl-clear" data-key="${esc(key)}" data-tip="Remove every key from this"${cur.length ? '' : ' disabled'}>${icons.x}</button>
      <button class="icon-btn" data-action="ctl-default" data-key="${esc(key)}" data-tip="${esc(def !== undefined ? `Back to ${defName}: ${def.map(keyLabel).join(', ') || 'none'}` : 'No default known')}"${def !== undefined && norm(def) !== norm(cur) ? '' : ' style="visibility:hidden"'}>${icons.undo}</button>
    </div></div>`
}

function sliderRow(id: string, title: string, desc: string, value: number, min: number, max: number, step: number, shown: string, dirty: boolean): string {
  return `<div class="row${dirty ? ' dirty' : ''}"><div class="row-info"><div class="row-title">${esc(title)}${dirty ? '<span class="tag unsaved">Not saved</span>' : ''}</div><div class="row-desc">${esc(desc)}</div></div>
    <div class="row-ctl slider"><input type="range" min="${min}" max="${max}" step="${step}" value="${value}" data-input="${esc(id)}"><output>${esc(shown)}</output></div></div>`
}
const switchRow = (id: string, on: boolean, title: string, desc: string, dirty: boolean) =>
  `<div class="row${dirty ? ' dirty' : ''}"><div class="row-info"><div class="row-title">${esc(title)}${dirty ? '<span class="tag unsaved">Not saved</span>' : ''}</div><div class="row-desc">${esc(desc)}</div></div>
    <div class="row-ctl"><label class="switch"><input type="checkbox" data-toggle="${esc(id)}"${on ? ' checked' : ''}><span></span></label></div></div>`
const segRow = (id: string, cur: string, title: string, desc: string, opts: [string, string][], dirty: boolean) =>
  `<div class="row${dirty ? ' dirty' : ''}"><div class="row-info"><div class="row-title">${esc(title)}${dirty ? '<span class="tag unsaved">Not saved</span>' : ''}</div><div class="row-desc">${esc(desc)}</div></div>
    <div class="row-ctl"><div class="seg">${opts.map(([v, l]) => `<button data-seg="${esc(id)}" data-value="${v}" aria-pressed="${cur === v}">${l}</button>`).join('')}</div></div></div>`

/** The mouse and option rows: the same settings for both engines (both read VODKA's). */
interface Opts { aim: number; stick: number; nativeAim: boolean; invertY: boolean; keyboardDriving: boolean; autoCenter: string; prompts: string; sprintMode: string; nativeActions: boolean; wheelWeapons: boolean; menuMouse: boolean; autoPadLayout?: boolean; mouseFlight?: { on: boolean; speed: number; invert: boolean } }
function renderOptions(e: Opts, s: Opts, prefix: string): string {
  const aimX = e.aim / 0.0015
  const stickX = e.stick / 0.135
  const fly = e.mouseFlight
  const flyX = (fly?.speed ?? 0) / 0.0025
  return [
    sliderRow(`${prefix}:aimSensitivity`, 'Mouse sensitivity', 'How fast the camera turns with the mouse (1:1 aiming). 1x is normal. In game, [ and ] change it too.', Number(aimX.toFixed(2)), 0.1, 5, 0.05, `${aimX.toFixed(2)}x`, e.aim !== s.aim),
    switchRow(`${prefix}:nativeAim`, e.nativeAim, 'Native 1:1 mouse aiming', 'The mouse moves the camera directly, like a PC game. Off: the mouse moves a virtual right stick. Needs a restart.', e.nativeAim !== s.nativeAim),
    sliderRow(`${prefix}:sensitivity`, 'Stick sensitivity', 'Used when native aiming is off. 1x is normal.', Number(stickX.toFixed(2)), 0.1, 5, 0.05, `${stickX.toFixed(2)}x`, e.stick !== s.stick),
    switchRow(`${prefix}:invertY`, e.invertY, 'Invert mouse up / down', 'Moving the mouse forward looks down.', e.invertY !== s.invertY),
    switchRow(`${prefix}:keyboardDriving`, e.keyboardDriving, 'Keyboard driving', usesHotwireControls() ? 'The Driving and Flying keys work at the wheel. Off: the on-foot keys drive (W is the left stick).' : 'W / S are gas and brake, A / D steer.', e.keyboardDriving !== s.keyboardDriving),
    segRow(`${prefix}:vehicleAutoCenter`, e.autoCenter, 'Driving camera re-centers', 'On: the game\'s own. Auto: after the mouse has been still a moment. Off: stays where you leave it.', [['on', 'On'], ['auto', 'Auto'], ['off', 'Off']], e.autoCenter !== s.autoCenter),
    segRow(`${prefix}:prompts`, e.prompts, 'Button icons', 'Auto switches between controller and keyboard icons as you change input. Needs a restart.', [['auto', 'Auto'], ['keys', 'Keyboard'], ['xbox', 'Xbox'], ['playstation', 'PlayStation']], e.prompts !== s.prompts),
    segRow(`${prefix}:sprintMode`, e.sprintMode, 'Sprint mode', 'How the optional Auto-sprint key sprints: tap A repeatedly, hold A, click LS once, or hold LS.', [['tap', 'Tap'], ['holda', 'Hold'], ['click', 'Click LS'], ['hold', 'Hold LS']], e.sprintMode !== s.sprintMode),
    switchRow(`${prefix}:nativeActions`, e.nativeActions, 'Native PC actions', 'Keys the game reads the way a PC release would: switching weapons and items on the weapon wheel, headlights, quick throw, shoulder swap, underwater dive and drive-by aiming. Leave on. (NativeActions in the key file)', e.nativeActions !== s.nativeActions),
    switchRow(`${prefix}:wheelWeaponSwitch`, e.wheelWeapons, 'Mouse wheel switches weapons', 'Scroll to change weapon on foot and to move through the weapon wheel. Needs Native PC actions. (WheelWeaponSwitch in the key file)', e.wheelWeapons !== s.wheelWeapons),
    switchRow(`${prefix}:menuMouse`, e.menuMouse, 'Mouse in menus', 'Use the mouse pointer in the game\'s menus. Needs a restart.', e.menuMouse !== s.menuMouse),
    e.autoPadLayout === undefined ? '' : switchRow(`${prefix}:autoPadLayout`, e.autoPadLayout, 'Follow the game\'s on-foot layout', 'When the game swaps on-foot buttons (some layouts move reload), your keys follow. Turn off if you\'ve already set your keys for that layout. Vehicles aren\'t affected.', e.autoPadLayout !== s.autoPadLayout),
    !fly ? '' : [
      switchRow(`${prefix}:mouseFlight`, fly.on, 'Fly with the mouse', 'In planes and helicopters the mouse moves the nose and the roll. Hold Look around (right click) to look without steering; throttle and rudder keep working. Needs Keyboard driving.', fly.on !== s.mouseFlight?.on),
      sliderRow(`${prefix}:mouseFlightSensitivity`, 'Mouse flying sensitivity', 'How far a mouse movement pushes the stick. 1x is normal.', Number(flyX.toFixed(2)), 0.1, 5, 0.05, `${flyX.toFixed(2)}x`, fly.speed !== s.mouseFlight?.speed),
      switchRow(`${prefix}:mouseFlightInvert`, fly.invert, 'Invert mouse flying up / down', 'Off: moving the mouse forward puts the nose down.', fly.invert !== s.mouseFlight?.invert),
    ].join(''),
  ].join('')
}
function hwOpts(v: Record<string, string>): Opts {
  const on = (k: string) => v[k] === '1'
  return {
    aim: Number(v.AimSensitivity) || 0.0015, stick: Number(v.Sensitivity) || 0.135, nativeAim: on('NativeAim'), invertY: on('InvertY'),
    keyboardDriving: on('KeyboardDriving'), autoCenter: v.VehicleAutoCenter || 'auto', prompts: v.Prompts || 'auto', sprintMode: v.SprintMode || 'tap',
    nativeActions: on('NativeActions'), wheelWeapons: on('WheelWeaponSwitch'), menuMouse: on('MenuMouse'),
    autoPadLayout: v.AutoPadLayout !== '0',
    mouseFlight: { on: on('MouseFlight'), speed: Number(v.MouseFlightSensitivity) || 0.0025, invert: on('MouseFlightInvert') },
  }
}
function vodkaOpts(b: Bindings): Opts {
  return {
    aim: b.aimSensitivity, stick: b.sensitivity, nativeAim: b.nativeAim, invertY: b.invertY, keyboardDriving: b.keyboardDriving,
    autoCenter: b.vehicleAutoCenter, prompts: b.prompts, sprintMode: b.sprintMode, nativeActions: b.nativeActions, wheelWeapons: b.wheelWeaponSwitch, menuMouse: b.menuMouse,
  }
}

/* ---------- the keyboard and mouse picture ---------- */
const RESERVED_F = [5, 6, 7, 8, 9, 10]
/** The situation the picture shows: the chosen tab's, On foot for the others. */
function situation(): string {
  return ['options', 'all', 'puzzle'].includes(group) ? (group === 'puzzle' ? 'puzzle' : 'foot') : group
}
/** Whether bind `b` works in situation `sit`, and what to call it there. */
function inSituation(b: Bind, sit: string): string | null {
  if (!usesHotwireControls()) return VODKA_SHORT[b[0]]?.[sit] ?? null
  if (b[1] === sit || (b[1] === 'everywhere' && sit !== 'everywhere')) return hwAction(b[0])?.short ?? b[2]
  return null
}
function categoryOf(b: Bind, sit: string): Category {
  if (usesHotwireControls()) return hwCategory(b[0])
  // At the wheel the movement and trigger keys drive.
  if (sit === 'driving' && ['RT', 'LT', 'LS'].includes(b[0])) return 'move'
  return VODKA_CAT[b[0]] ?? 'special'
}
function onKey(binds: Bind[], name: string, sit: string): OnKey[] {
  const out: OnKey[] = []
  const hw = usesHotwireControls()
  const [move, moveName] = hw ? (HW_MOVE[sit] ?? [[], '']) : [['MoveUp', 'MoveDown', 'MoveLeft', 'MoveRight'], sit === 'driving' ? 'Drive' : 'Move']
  // An Everywhere key steps aside where the situation uses the same key.
  const takenHere = hw && binds.some(b => b[1] === sit && bindValue(b[0]).some(k => same(k, name)))
  for (const b of binds) {
    let shortName = inSituation(b, sit)
    const keys = bindValue(b[0])
    if (!shortName || !keys.some(k => same(k, name))) continue
    if (hw && b[1] === 'everywhere' && sit !== 'everywhere' && takenHere) continue
    let primary = same(keys[0], name)
    if (move.includes(b[0])) {
      primary = primary && b[0] === move[0]
      if (b[0] === move[0]) shortName = moveName
    }
    out.push({ key: b[0], short: shortName, title: b[2].replace(/\s+\(.*$/, ''), cat: categoryOf(b, sit), primary })
  }
  return out
}
function renderKeyboardMap(binds: Bind[]): string {
  const sit = situation()
  const sitName = groupsShown().find(g => g[0] === sit)?.[1] ?? 'On foot'
  const hw = usesHotwireControls()
  const map = renderMap({
    layout: mapLayout,
    keyName,
    mouseName: name => name,
    on: name => onKey(binds, name, sit),
    blocked: code => {
      const f = code.match(/^F(\d{1,2})$/)
      return f && RESERVED_F.includes(Number(f[1])) ? `${code} is one of the engine's own hotkeys` : ''
    },
    selected: mapPick,
    all: mapAll,
  })
  let pick = ''
  if (mapPick) {
    const acts = onKey(binds, mapPick, sit)
    // Assign to this situation's own actions (Everywhere ones from the Everywhere tab).
    const choices = binds
      .filter(b => (hw ? b[1] === sit : inSituation(b, sit)) && !bindValue(b[0]).some(k => same(k, mapPick)))
      .map(b => [b[0], b[2].replace(/\s+\(.*$/, '')] as [string, string])
    pick = renderPick(keyLabel(mapPick), sitName, acts, choices)
  }
  const note = hw
    ? sit === 'everywhere' ? 'These work in every situation, unless that situation uses the key for something else.' : 'Everywhere keys show here too; where this situation uses the same key, its own action wins.'
    : 'Each key presses one controller button, so it does that button\'s job in every situation.'
  return `<div class="card kbm-card">
    <div class="hstack" style="justify-content:space-between;flex-wrap:wrap;gap:8px">
      <div><b>${esc(sitName)}</b> <span class="small">Click a key, mouse button or name to change it. ${esc(note)}</span></div>
      <div class="hstack">
        <div class="seg">${([['full', 'Full size'], ['tkl', 'Tenkeyless']] as [Layout, string][]).map(([v, l]) => `<button data-seg="ctl-maplayout" data-value="${v}" aria-pressed="${mapLayout === v}">${l}</button>`).join('')}</div>
        <label class="hstack small" style="gap:6px" data-tip="Name every key, not only each action's main key"><span>All names</span><span class="switch"><input type="checkbox" data-toggle="ctl-mapall"${mapAll ? ' checked' : ''}><span></span></span></label>
        <button class="btn sm ghost" data-action="ctl-maptoggle" data-tip="Hide the picture">Hide</button>
      </div>
    </div>
    ${renderLegend(new Set(binds.filter(b => inSituation(b, sit) && bindValue(b[0]).length).map(b => categoryOf(b, sit))))}
    <div class="kbm-wrap kbm-${mapLayout}">${map}</div>${pick}
  </div>`
}

/* ---------- Controls / Editor ---------- */
const KIND_WORD: Record<Issue['kind'], string> = { clash: 'Clash', shadowed: 'Taken over', reserved: 'Hotkey' }
const KIND_TIP: Record<Issue['kind'], string> = {
  clash: 'Two actions of one situation on the same key: only one of them works.',
  shadowed: 'Fine to save: while this situation is up, the key does this instead of the other action.',
  reserved: 'One of the engine\'s own hotkeys (F5-F10): the action won\'t get it.',
}
const kindTag = (k: Issue['kind']) => `<span class="tag ed-${k}" data-tip="${esc(KIND_TIP[k])}">${KIND_WORD[k]}</span>`
const issuesOf = (key: string) => issues.filter(i => i.actions.includes(key))
const sitTitle = (id: string) => groupsShown().find(g => g[0] === id)?.[1] ?? id

/** The reminder that stays on the page while any key interferes (both views). */
function renderIssuesBanner(): string {
  if (!usesHotwireControls()) return ''
  if (!issues.length) return view === 'editor' ? '<div class="ed-allclear small"><span class="dot ok"></span>No interfering controls. Every key does one thing in each situation.</div>' : ''
  const worst = issues.some(i => i.kind === 'clash') ? 'clash' : 'shadowed'
  const shown = view === 'editor' ? issues : issues.slice(0, 3)
  const n = issues.length
  return `<div class="card ed-banner ed-banner-${worst}">
    <div class="hstack" style="justify-content:space-between;gap:10px;flex-wrap:wrap">
      <div><b>${n} interfering control${n === 1 ? '' : 's'}</b> <span class="small">Saving still works. This is your reminder: if a key does something odd in game, it's one of these.</span></div>
      ${view === 'editor' ? '' : '<button class="btn sm" data-action="ctl-view" data-view="editor">Open the editor</button>'}
    </div>
    <div class="ed-issues">${shown.map(i => `<div class="ed-issue">${kindTag(i.kind)}<span class="ed-issue-note">${esc(i.note)}</span><button class="btn sm ghost" data-action="ctl-ed-go" data-key="${esc(i.actions[0])}" data-sit="${esc(i.section)}">Show</button></div>`).join('')}${n > shown.length ? `<div class="small">and ${n - shown.length} more in the editor.</div>` : ''}</div>
  </div>`
}

function edRow(b: Bind, showSit: boolean): string {
  const [key, sit, title, desc] = b
  const cur = bindValue(key)
  const dirty = norm(cur) !== norm(bindSaved(key))
  const mine = issuesOf(key)
  const slots = singleKey(key) ? 1 : 2
  const def = bindDefault(key)
  const pad = PAD_AT_THE_WHEEL[key] ?? PAD_WORDS[hwAction(key)?.pad ?? '']
  const slot = (i: number) => {
    if (capture?.key === key && edSlot === i) {
      return `<div class="ed-key ed-capture" data-tip="Press a key, click a mouse button here, or turn the wheel. Esc cancels, Delete clears.">Press a key...</div>`
    }
    const k = cur[i]
    const bad = k && mine.some(x => same(x.key, k))
    return `<button class="ed-key${k ? '' : ' empty'}${bad ? ' bad' : ''}" data-action="ctl-ed-slot" data-key="${esc(key)}" data-slot="${i}" data-tip="${k ? `Change ${esc(keyLabel(k))}` : 'Add a key'}">${k ? esc(keyLabel(k)) : i === 0 ? 'No key' : '+'}</button>`
  }
  const tags = `${showSit ? `<span class="tag">${esc(sitTitle(sit))}</span>` : ''}${pad ? `<span class="tag engine" data-tip="The controller button this presses">${esc(pad)}</span>` : ''}${dirty ? '<span class="tag unsaved">Not saved</span>' : ''}${[...new Set(mine.map(i => i.kind))].map(kindTag).join('')}`
  const notes = mine.map(i => `<div class="ed-note ed-note-${i.kind}">${esc(i.note)}</div>`).join('')
  return `<div class="ed-row${dirty ? ' dirty' : ''}${edFocus === key ? ' focus' : ''}${mine.length ? ` has-${mine.some(i => i.kind === 'clash') ? 'clash' : 'warn'}` : ''}" id="ed-${esc(key.replace('.', '-'))}">
    <div class="ed-info"><div class="row-title">${esc(title)}${tags}</div>${desc ? `<div class="row-desc">${esc(desc)}</div>` : ''}${notes}</div>
    <div class="ed-keys">${Array.from({ length: slots }, (_, i) => slot(i)).join('')}</div>
    <div class="row-ctl">
      <button class="icon-btn" data-action="ctl-clear" data-key="${esc(key)}" data-tip="Remove every key from this"${cur.length ? '' : ' disabled'}>${icons.x}</button>
      <button class="icon-btn" data-action="ctl-default" data-key="${esc(key)}" data-tip="${esc(def !== undefined ? `Back to Hotwire's default: ${def.map(keyLabel).join(', ') || 'none'}` : 'No default known')}"${def !== undefined && norm(def) !== norm(cur) ? '' : ' style="visibility:hidden"'}>${icons.undo}</button>
    </div></div>`
}

function renderEditor(binds: Bind[]): string {
  const sits = groupsShown().filter(([id]) => id !== 'options' && binds.some(b => b[1] === id))
  if (!sits.some(([id]) => id === edSit)) edSit = sits[0]?.[0] ?? 'foot'
  const q = edSearch.trim().toLowerCase()
  const match = (b: Bind) => !q || b[2].toLowerCase().includes(q) || (b[3] ?? '').toLowerCase().includes(q) || bindValue(b[0]).some(k => k.toLowerCase() === q || keyLabel(k).toLowerCase() === q)
  const rows = q ? binds.filter(match) : binds.filter(b => b[1] === edSit)
  const count = (id: string) => issues.filter(i => i.actions.some(a => a.startsWith(`${id}.`))).length
  const nav = sits.map(([id, name]) => {
    const n = count(id)
    return `<button class="ed-sit" data-action="ctl-ed-sit" data-sit="${id}" aria-pressed="${!q && id === edSit}">${esc(name)}${n ? `<span class="ed-count">${n}</span>` : ''}</button>`
  }).join('')
  const about = q ? `${rows.length} result${rows.length === 1 ? '' : 's'} for "${esc(edSearch.trim())}"` : esc(sits.find(([id]) => id === edSit)?.[2] ?? '')
  return `<div class="ed">
    <div class="ed-nav">
      <input class="text ed-search" id="ed-search" type="search" placeholder="Search actions or a key" data-input="ctl-edsearch" value="${esc(edSearch)}" autocomplete="off" spellcheck="false">
      ${nav}
      <div class="small ed-help">Click a key to change it. A key another action of the same situation already has asks what to do; keys that take over in other situations show as warnings and still save.</div>
    </div>
    <div class="ed-main">
      <div class="small ed-about">${about}</div>
      ${rows.length ? rows.map(b => edRow(b, !!q)).join('') : '<div class="card empty">Nothing matches.</div>'}
    </div>
  </div>`
}

/** The Keys page's situations a group of single controls shares its keys with. */
const ADV_SECTION: Record<string, string> = { talk: 'foot', camera: 'foot', minigames: 'foot', races: 'driving', submarine: 'driving' }

function advRow(c: AdvControl, showGroup: boolean): string {
  const key = `adv:${c.control}`
  const pending = advEdit[c.control]
  const dirty = pending !== undefined
  const cur = bindValue(key)
  const own = dirty ? pending !== null : c.how === 'own'
  const slot = (i: number) => {
    if (capture?.key === key && edSlot === i) return '<div class="ed-key ed-capture" data-tip="Press a key, click a mouse button here, or turn the wheel. Esc cancels, Delete clears.">Press a key...</div>'
    const k = cur[i]
    const empty = i > 0 ? '+' : !own && c.how === 'button' ? 'Its button' : !own && c.how === 'stick' ? 'Mouse / stick' : 'No key'
    return `<button class="ed-key${k ? '' : ' empty'}" data-action="ctl-ed-slot" data-key="${esc(key)}" data-slot="${i}" data-tip="${k ? `Change ${esc(keyLabel(k))}` : 'Add a key'}">${k ? esc(keyLabel(k)) : empty}</button>`
  }
  const section = ADV_SECTION[c.group] ?? c.group
  const also = own ? allBinds().filter(b => (b[1] === section || b[1] === 'everywhere') && bindValue(b[0]).some(k => cur.some(o => same(o, k)))).map(b => b[2]) : []
  const about = c.link ? `Goes with ${c.link}` : [c.label, c.basis].filter(Boolean).join(', ')
  const note = own
    ? also.length ? `The same key also does: ${[...new Set(also)].join(', ')}.` : ''
    : c.takenBy ? `${cur.length ? 'Off in some situations' : 'Off'}: you use its key for ${c.takenBy}.` : ''
  const tags = `${showGroup ? `<span class="tag">${esc(adv?.groups.find(g => g.id === c.group)?.title ?? '')}</span>` : ''}${own ? '<span class="tag engine">Your key</span>' : ''}${dirty ? '<span class="tag unsaved">Not saved</span>' : ''}`
  return `<div class="ed-row${dirty ? ' dirty' : ''}">
    <div class="ed-info"><div class="row-title" data-tip="INPUT_${esc(c.control)}">${esc(c.name)}${tags}</div><div class="row-desc">${esc(about)}</div>${note ? `<div class="ed-note ed-note-shadowed">${esc(note)}</div>` : ''}</div>
    <div class="ed-keys">${slot(0)}${cur.length ? slot(1) : ''}</div>
    <div class="row-ctl">
      <button class="icon-btn" data-action="ctl-clear" data-key="${esc(key)}" data-tip="No key of its own"${own && !cur.length ? ' disabled' : ''}>${icons.x}</button>
      <button class="icon-btn" data-action="ctl-adv-default" data-control="${esc(c.control)}" data-tip="Back to the default${c.default.length ? `: ${esc(c.default.map(keyLabel).join(', '))}` : ''}"${own ? '' : ' style="visibility:hidden"'}>${icons.undo}</button>
    </div></div>`
}

function renderAdvanced(): string {
  if (!adv) return `<div class="card empty"><strong>Couldn't read the single controls</strong>${esc(advError)}</div>`
  const isOwn = (c: AdvControl) => (advEdit[c.control] !== undefined ? advEdit[c.control] !== null : c.how === 'own')
  const mine = adv.controls.filter(c => isOwn(c) || advEdit[c.control] !== undefined)
  if (advGroup !== 'mine' && !adv.groups.some(g => g.id === advGroup)) advGroup = 'foot'
  const q = advSearch.trim().toLowerCase()
  const text = (c: AdvControl) => `${c.name} ${c.label} ${c.link ?? ''} INPUT_${c.control}`.toLowerCase()
  const rows = q
    ? adv.controls.filter(c => text(c).includes(q) || bindValue(`adv:${c.control}`).some(k => same(k, q) || same(keyLabel(k), q)))
    : advGroup === 'mine' ? mine : adv.controls.filter(c => c.group === advGroup)
  const nav = [{ id: 'mine', title: 'Changed by you' }, ...adv.groups].map(g => {
    const n = g.id === 'mine' ? mine.length : adv!.controls.filter(c => c.group === g.id && isOwn(c)).length
    return `<button class="ed-sit" data-action="ctl-adv-group" data-group="${esc(g.id)}" aria-pressed="${!q && g.id === advGroup}">${esc(g.title)}${n ? `<span class="ed-count">${n}</span>` : ''}</button>`
  }).join('')
  const about = q
    ? `${rows.length} result${rows.length === 1 ? '' : 's'} for "${esc(advSearch.trim())}"`
    : 'Every single control the game has, with the key it\'s on. Change one here only if you want it apart from the action it goes with. A key set here is added: the controller button\'s own key still works too.'
  return `<div class="ed">
    <div class="ed-nav">
      <input class="text ed-search" id="adv-search" type="search" placeholder="Search controls or a key" data-input="ctl-advsearch" value="${esc(advSearch)}" autocomplete="off" spellcheck="false">
      ${nav}
      <div class="small ed-help">Saved to hotwire-actions.ini. The game reads it when it starts, so restart the game after a change here.</div>
    </div>
    <div class="ed-main">
      <div class="small ed-about">${about}</div>
      ${rows.length ? rows.map(c => advRow(c, !!q || advGroup === 'mine')).join('') : `<div class="card empty">${advGroup === 'mine' && !q ? 'You haven\'t changed any single control.' : 'Nothing matches.'}</div>`}
    </div>
  </div>`
}

export function renderControls(): string {
  if (!S.ready) return `<div class="card empty"><strong>Set up the engine first</strong>Point Hotwire at the game and the engine on the Play page.</div>`
  if (loading) return `<div class="card empty">Loading your keys...</div>`
  if (loadError) return `<div class="card empty"><strong>Couldn't read your keys</strong>${esc(loadError)}<div style="margin-top:12px"><button class="btn sm" data-action="ctl-reload">${icons.refresh} Try again</button></div></div>`
  const hw = usesHotwireControls()
  if (hw ? !hwSaved : !vodkaEdit) return `<div class="card empty">Loading your keys...</div>`
  const binds = allBinds()
  const groups = groupsShown().filter(([id]) => id === 'options' || binds.some(b => b[1] === id))
  if (!groups.some(([id]) => id === group) && group !== 'all') group = 'foot'
  const clash = clashes(binds)
  const dirty = controlsDirty()
  const body = (id: string) => {
    const [, name, sub] = groups.find(g => g[0] === id)!
    const inner = id === 'options'
      ? hw ? renderOptions(hwOpts(hwSettings), hwOpts(hwSaved!.settings), 'ctl-hopt') : renderOptions(vodkaOpts(vodkaEdit!), vodkaOpts(vodkaSaved!), 'ctl-vopt')
      : binds.filter(b => b[1] === id).map(b => bindRow(b, clash.get(b[0]))).join('')
    return `<div class="section-h">${esc(name)}</div>${sub ? `<div class="small" style="margin:-4px 0 10px">${esc(sub)}</div>` : ''}${inner}`
  }
  const ignored = hw && hwSaved!.ignored.length
    ? `<div class="small" style="margin-top:6px;color:var(--warn)">${hwSaved!.ignored.length} line${hwSaved!.ignored.length === 1 ? '' : 's'} in the file Hotwire doesn't know (kept, not used): ${esc(hwSaved!.ignored.slice(0, 3).join(' · '))}${hwSaved!.ignored.length > 3 ? '…' : ''}</div>`
    : ''
  return `
    <div class="card" style="display:flex;align-items:center;gap:14px;flex-wrap:wrap">
      <div style="flex:1;min-width:260px">
        <b>${esc(ENGINE_INFO[engine()].name)} keys</b>
        ${hw ? '<span class="chip" style="margin-left:8px">Separate keys for each situation</span>' : ''}
        <div class="small">Press Change, then the key or mouse button you want. ${hw ? 'Walking and driving have their own binds, so W can walk and Up can be the gas. Saved to hotwire-controls.ini; the engine picks it up even while you play.' : 'Saved to bindings.ini; the engine reloads it even while you play.'}</div>
        ${ignored}
        ${hw ? renderLayouts() : ''}
      </div>
      <div class="hstack">
        ${hw
          ? `<button class="btn sm ghost" data-action="ctl-open" data-tip="Open hotwire-controls.ini in Notepad">${icons.folder} File</button>`
          : `<button class="btn sm" data-action="ctl-preset" data-preset="larpstyle" data-tip="LarpCity's Classic PC keys for VODKA: Shift sprints, Space jumps, Ctrl crouches">LarpCity-style keys</button>
             <button class="btn sm" data-action="ctl-preset" data-preset="vodka" data-tip="VODKA's own default keys">VODKA defaults</button>`}
      </div>
    </div>
    ${hw ? `<div class="seg ed-view">${([['keys', 'Keys'], ['editor', 'Editor'], ['advanced', 'Advanced']] as const).map(([v, l]) => `<button data-action="ctl-view" data-view="${v}" aria-pressed="${view === v}">${l}</button>`).join('')}</div>` : ''}
    ${view === 'advanced' ? '' : renderIssuesBanner()}
    ${hw && view === 'advanced' ? renderAdvanced() : hw && view === 'editor' ? renderEditor(binds) : `
    <div class="pills">${groups.map(([id, name]) => `<button class="pill" data-action="ctl-group" data-group="${id}" aria-pressed="${id === group}">${esc(name)}</button>`).join('')}<button class="pill" data-action="ctl-group" data-group="all" aria-pressed="${group === 'all'}">All keys</button>${mapShown ? '' : '<button class="pill" data-action="ctl-maptoggle" data-tip="Show the keyboard and mouse picture">Show keyboard</button>'}</div>
    ${mapShown && group !== 'options' ? renderKeyboardMap(binds) : ''}
    ${group === 'all' ? groups.filter(([id]) => id !== 'options').map(([id]) => body(id)).join('') : body(group)}`}
    <div class="footer"><div class="footer-inner">
      <div class="footer-state${dirty ? ' dirty' : ''}"><span class="dot ${dirty ? 'bad' : 'ok'}"></span>${dirty ? `${dirty} change${dirty === 1 ? '' : 's'} not saved yet` : hw && !hwSaved!.exists ? 'Using Hotwire\'s default keys (no hotwire-controls.ini yet)' : 'Everything is saved'}</div>
      <span class="spacer"></span>
      <button class="btn" data-action="ctl-undo"${dirty ? '' : ' disabled'}>Undo changes</button>
      <button class="btn primary" data-action="ctl-save" style="min-width:110px"${dirty ? '' : ' disabled'}>Save</button>
    </div></div>`
}

/* ---------- editing ---------- */
function setBind(key: string, keys: string[]): void {
  const single = advOf(key)
  if (single) {
    if (single.how === 'own' && norm(keys) === norm(single.keys)) delete advEdit[single.control]
    else advEdit[single.control] = keys
    return
  }
  if (singleKey(key)) keys = keys.slice(-1)
  if (usesHotwireControls()) {
    hwKeys[key] = keys
    void refreshIssues()
  } else if (vodkaEdit) vodkaEdit.keys[key] = keys
}

function startCapture(key: string, add: boolean): void {
  if (cancelledKey === key && Date.now() - cancelledAt < 1200) { cancelledKey = ''; return }
  if (capture && capture.key === key && !add) { capture = null; redraw(); return }
  capture = { key, add }
  ;(document.activeElement as HTMLElement | null)?.blur()
  redraw()
}

function finish(name: string): void {
  if (!capture) return
  const { key, add } = capture
  const before = bindValue(key)
  let keys: string[]
  if (edSlot >= 0 && view !== 'keys') {
    keys = [...before]
    if (edSlot < keys.length) keys[edSlot] = name
    else keys.push(name)
    keys = keys.filter((k, i) => keys.findIndex(o => same(o, k)) === i)
  } else {
    keys = add ? [...before.filter(k => !same(k, name)), name] : [name]
  }
  const slot = edSlot
  capture = null
  edSlot = -1
  if (usesHotwireControls() && view === 'editor') {
    void fixIt(key, keys, name, slot >= 0 && slot < before.length ? before[slot] : undefined)
    return
  }
  setBind(key, keys)
  notice(`Set to ${keys.map(keyLabel).join(' or ')}. Press Save to keep it.`)
  redraw()
}

/** Actions of the same situation already on `name` (the ones that would clash with `key`). */
function sameSituationUsers(key: string, name: string): string[] {
  const sit = key.split('.')[0]
  const fine = (a: string, b: string) => HW_SHARED.some(([x, y]) => (x === a && y === b) || (x === b && y === a))
  return allBinds().filter(b => b[0] !== key && b[1] === sit && !fine(b[0], key) && bindValue(b[0]).some(k => same(k, name))).map(b => b[0])
}

/** Battlefield-style: a new key some other action of the situation already has asks what to
 *  do (swap, take it, keep both). Then the engine's rules check every situation. */
async function fixIt(key: string, keys: string[], name: string, old: string | undefined): Promise<void> {
  const users = sameSituationUsers(key, name)
  const label = (k: string) => hwAction(k)?.label ?? k
  const sitName = groupsShown().find(g => g[0] === key.split('.')[0])?.[1] ?? ''
  if (users.length) {
    const who = users.map(label).join(' and ')
    const choice = await choiceDialog(
      `${keyLabel(name)} is already used`,
      `${keyLabel(name)} is set for ${who} in ${sitName}. Both on one key means only one of them works.`,
      [
        ...(old ? [['swap', `Swap: ${who} gets ${keyLabel(old)}`] as [string, string]] : []),
        ['take', `Take it: ${who} loses ${keyLabel(name)}`],
        ['both', 'Keep both'],
        ['cancel', 'Cancel'],
      ],
    )
    if (choice === 'cancel' || choice === null) { notice('Not changed.'); redraw(); return }
    if (choice === 'swap' || choice === 'take') {
      for (const u of users) {
        const theirs = bindValue(u)
        const next = choice === 'swap' && old ? theirs.map(k => (same(k, name) ? old : k)) : theirs.filter(k => !same(k, name))
        setBind(u, next.filter((k, i) => next.findIndex(o => same(o, k)) === i))
      }
    }
  }
  setBind(key, keys)
  notice(`${label(key)}: ${keys.map(keyLabel).join(' or ') || 'no key'}. Press Save to keep it.`)
  redraw()
}

/** A dialog with several choices (`[value, label]`); the last one is the quiet one (Esc). */
function choiceDialog(title: string, text: string, choices: [string, string][]): Promise<string | null> {
  return new Promise(resolve => {
    const back = document.createElement('div')
    back.className = 'dialog-back'
    back.innerHTML = `<div class="dialog" role="dialog" aria-modal="true">
      <h3>${esc(title)}</h3><p>${esc(text)}</p>
      <div class="choice-list">${choices.map(([v, l], i) => `<button class="btn${i === 0 ? ' primary' : ''}" data-r="${esc(v)}">${esc(l)}</button>`).join('')}</div>
    </div>`
    const done = (value: string | null) => {
      back.remove()
      document.removeEventListener('keydown', onKey, true)
      resolve(value)
    }
    const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); done(null) } }
    back.addEventListener('click', e => {
      const b = (e.target as HTMLElement).closest<HTMLButtonElement>('button[data-r]')
      if (b) done(b.dataset.r ?? null)
      else if (e.target === back) done(null)
    })
    document.addEventListener('keydown', onKey, true)
    document.body.appendChild(back)
    back.querySelector<HTMLButtonElement>('button[data-r]')?.focus()
  })
}

/** Keyboard while a Change waits. Returns true when it used the key. */
export function captureKey(e: KeyboardEvent): boolean {
  if (!capture) return false
  e.preventDefault()
  e.stopPropagation()
  if (e.code === 'Escape') { capture = null; edSlot = -1; notice('Not changed.'); redraw(); return true }
  if (e.code === 'Delete') {
    const key = capture.key
    const slot = edSlot
    setBind(key, view !== 'keys' && slot >= 0 ? bindValue(key).filter((_, i) => i !== slot) : [])
    capture = null
    edSlot = -1
    notice('Key removed. Press Save to keep it.')
    redraw()
    return true
  }
  const fkey = e.code.match(/^F(\d{1,2})$/)
  if (fkey && RESERVED_F.includes(Number(fkey[1]))) {
    notice(`${e.code} is one of the engine's own hotkeys. Pick another key.`, true)
    return true
  }
  const name = keyName(e.code)
  if (!name) { notice(`That key (${e.code}) can't be used. Pick another one.`, true); return true }
  finish(name)
  return true
}

/** Mouse while a Change waits: middle and side buttons bind, left / right click cancel
 *  (in the editor, a left / right click inside the waiting key box binds that button). */
export function captureMouse(e: MouseEvent): boolean {
  if (!capture) return false
  if (view !== 'keys' && (e.button === 0 || e.button === 2) && (e.target as HTMLElement | null)?.closest('.ed-capture')) {
    e.preventDefault()
    e.stopPropagation()
    finish(e.button === 0 ? 'Mouse1' : 'Mouse2')
    return true
  }
  if (e.button === 1 || e.button === 3 || e.button === 4) {
    e.preventDefault()
    e.stopPropagation()
    finish(mouseName(e.button === 1 ? 3 : e.button === 3 ? 4 : 5))
    return true
  }
  cancelledKey = capture.key
  cancelledAt = Date.now()
  capture = null
  notice('Not changed.')
  redraw()
  return false
}

export function cancelCapture(): void {
  capture = null
  edSlot = -1
}

/** The wheel while an editor key waits: a notch binds WheelUp / WheelDown. */
export function captureWheel(e: WheelEvent): boolean {
  if (!capture || view === 'keys' || e.deltaY === 0) return false
  e.preventDefault()
  e.stopPropagation()
  finish(e.deltaY < 0 ? 'WheelUp' : 'WheelDown')
  return true
}

on.action['ctl-group'] = t => { group = t.dataset.group ?? 'foot'; capture = null; mapPick = ''; redraw() }
on.action['ctl-mapkey'] = t => { const n = t.dataset.name ?? ''; mapPick = same(mapPick, n) ? '' : n; redraw() }
on.action['ctl-maptoggle'] = () => {
  mapShown = !mapShown
  try { localStorage.setItem('hotwire.keyboardMap', mapShown ? 'shown' : 'hidden') } catch { /* only a convenience */ }
  redraw()
}
on.toggle['ctl-mapall'] = t => {
  mapAll = (t as HTMLInputElement).checked
  try { localStorage.setItem('hotwire.keyboardNames', mapAll ? 'all' : 'main') } catch { /* only a convenience */ }
  redraw()
}
on.seg['ctl-maplayout'] = (_t, value) => {
  mapLayout = value === 'tkl' ? 'tkl' : 'full'
  try { localStorage.setItem('hotwire.keyboardLayout', mapLayout) } catch { /* only a convenience */ }
  redraw()
}
on.action['ctl-mapunbind'] = t => {
  const key = t.dataset.key ?? ''
  setBind(key, bindValue(key).filter(k => !same(k, mapPick)))
  notice(`${keyLabel(mapPick)} taken off. Press Save to keep it.`)
  redraw()
}
on.select['ctl-mapassign'] = (_t, value) => {
  if (!value || !mapPick) return
  setBind(value, [...bindValue(value), mapPick])
  notice(`${keyLabel(mapPick)} added. Press Save to keep it.`)
  redraw()
}
on.action['ctl-view'] = t => {
  view = asView(t.dataset.view)
  capture = null
  edSlot = -1
  try { localStorage.setItem('hotwire.controlsView', view) } catch { /* only a convenience */ }
  redraw()
}
on.action['ctl-ed-sit'] = t => { edSit = t.dataset.sit ?? 'foot'; edSearch = ''; edFocus = ''; capture = null; edSlot = -1; redraw() }
on.action['ctl-adv-group'] = t => { advGroup = t.dataset.group ?? 'foot'; advSearch = ''; capture = null; edSlot = -1; redraw() }
on.action['ctl-adv-default'] = t => {
  const c = adv?.controls.find(o => o.control === t.dataset.control)
  if (!c) return
  if (c.how === 'own') advEdit[c.control] = null
  else delete advEdit[c.control]
  redraw()
}
on.input['ctl-advsearch'] = (_t, value) => {
  advSearch = value
  redraw()
  requestAnimationFrame(() => {
    const box = document.getElementById('adv-search') as HTMLInputElement | null
    if (box) { box.focus(); box.setSelectionRange(box.value.length, box.value.length) }
  })
}
on.action['ctl-ed-slot'] = t => {
  const key = t.dataset.key ?? ''
  const slot = Number(t.dataset.slot ?? 0)
  if (capture?.key === key && edSlot === slot) { capture = null; edSlot = -1; redraw(); return }
  capture = { key, add: slot > 0 }
  edSlot = slot
  edFocus = ''
  ;(document.activeElement as HTMLElement | null)?.blur()
  redraw()
}
on.action['ctl-ed-go'] = t => {
  view = 'editor'
  try { localStorage.setItem('hotwire.controlsView', view) } catch { /* only a convenience */ }
  const key = t.dataset.key ?? ''
  edSit = key.split('.')[0] || t.dataset.sit || 'foot'
  edSearch = ''
  edFocus = key
  redraw()
  requestAnimationFrame(() => document.getElementById(`ed-${key.replace('.', '-')}`)?.scrollIntoView({ block: 'center', behavior: 'smooth' }))
}
on.input['ctl-edsearch'] = (_t, value) => {
  edSearch = value
  redraw()
  requestAnimationFrame(() => {
    const box = document.getElementById('ed-search') as HTMLInputElement | null
    if (box) { box.focus(); box.setSelectionRange(box.value.length, box.value.length) }
  })
}
on.action['ctl-change'] = t => startCapture(t.dataset.key ?? '', false)
on.action['ctl-add'] = t => startCapture(t.dataset.key ?? '', true)
on.action['ctl-clear'] = t => { setBind(t.dataset.key ?? '', []); redraw() }
on.action['ctl-default'] = t => {
  const key = t.dataset.key ?? ''
  setBind(key, [...(bindDefault(key) ?? [])])
  redraw()
}
on.action['ctl-reload'] = async () => { await loadControls(true); redraw() }
on.action['ctl-open'] = async () => { try { await invoke('open_controls') } catch (error) { notice(error, true) } }
on.action['ctl-undo'] = () => {
  advEdit = {}
  if (usesHotwireControls()) { if (hwSaved) takeHotwire(hwSaved) } else if (vodkaSaved) vodkaEdit = structuredClone(vodkaSaved)
  capture = null
  notice('Changes undone.')
  redraw()
}
on.action['ctl-preset'] = async t => {
  const which = t.dataset.preset
  if (which === 'hotwire') {
    if (!(await confirmDialog('Hotwire defaults', 'Put every key in every situation back to Hotwire\'s defaults? Your mouse settings stay, and your current keys are kept in hotwire-controls.ini.bak. This saves straight away.', 'Reset keys'))) return
    try {
      takeHotwire(await invoke<HwPayload>('reset_controls', { config: S.config }))
      await loadAdvanced()
      notice('Hotwire\'s default keys saved.')
    } catch (error) {
      notice(error, true)
    }
    redraw()
    return
  }
  if (which === 'larpstyle' && vodkaEdit) {
    for (const [k, v] of Object.entries(VODKA_LARP_STYLE)) vodkaEdit.keys[k] = [...v]
    vodkaEdit.prompts = vodkaEdit.prompts || 'auto'
  } else if (which === 'vodka') {
    if (!(await confirmDialog('VODKA defaults', 'Put every key back to VODKA\'s own defaults? This saves straight away.', 'Reset keys'))) return
    try {
      const payload = await invoke<BindingsPayload>('reset_bindings', { bindingsPath: S.config.paths.bindings, gameDir: S.config.paths.gameDir })
      vodkaSaved = payload.bindings
      vodkaEdit = structuredClone(payload.bindings)
      notice('VODKA default keys saved.')
    } catch (error) {
      notice(error, true)
    }
    redraw()
    return
  }
  notice('Filled in. Press Save to keep it.')
  redraw()
}
/** Hotwire's settings, by the option rows' names. */
const HW_SETTING: Record<string, string> = {
  aimSensitivity: 'AimSensitivity', sensitivity: 'Sensitivity', nativeAim: 'NativeAim', invertY: 'InvertY', keyboardDriving: 'KeyboardDriving',
  vehicleAutoCenter: 'VehicleAutoCenter', prompts: 'Prompts', sprintMode: 'SprintMode', nativeActions: 'NativeActions', wheelWeaponSwitch: 'WheelWeaponSwitch', menuMouse: 'MenuMouse',
  autoPadLayout: 'AutoPadLayout', mouseFlight: 'MouseFlight', mouseFlightInvert: 'MouseFlightInvert',
}
on.toggle['ctl-hopt'] = (t, _v, key) => { hwSettings[HW_SETTING[key]] = (t as HTMLInputElement).checked ? '1' : '0'; redraw() }
on.seg['ctl-hopt'] = (_t, value, key) => { hwSettings[HW_SETTING[key]] = value; redraw() }
on.input['ctl-hopt'] = (t, value, key) => {
  const x = Number(value)
  if (key === 'aimSensitivity') hwSettings.AimSensitivity = String(Number((x * 0.0015).toFixed(6)))
  if (key === 'sensitivity') hwSettings.Sensitivity = String(Number((x * 0.135).toFixed(4)))
  if (key === 'mouseFlightSensitivity') hwSettings.MouseFlightSensitivity = String(Number((x * 0.0025).toFixed(6)))
  const out = t.parentElement?.querySelector('output')
  if (out) out.textContent = `${x.toFixed(2)}x`
}
/** VODKA's settings, by the option rows' names. */
const VODKA_SETTING: Record<string, keyof Bindings> = {
  aimSensitivity: 'aimSensitivity', sensitivity: 'sensitivity', nativeAim: 'nativeAim', invertY: 'invertY', keyboardDriving: 'keyboardDriving',
  vehicleAutoCenter: 'vehicleAutoCenter', prompts: 'prompts', sprintMode: 'sprintMode', nativeActions: 'nativeActions', wheelWeaponSwitch: 'wheelWeaponSwitch', menuMouse: 'menuMouse',
}
on.toggle['ctl-vopt'] = (t, _v, key) => { if (vodkaEdit) (vodkaEdit as unknown as Record<string, unknown>)[VODKA_SETTING[key]] = (t as HTMLInputElement).checked; redraw() }
on.seg['ctl-vopt'] = (_t, value, key) => { if (vodkaEdit) (vodkaEdit as unknown as Record<string, unknown>)[VODKA_SETTING[key]] = value; redraw() }
on.input['ctl-vopt'] = (t, value, key) => {
  if (!vodkaEdit) return
  const x = Number(value)
  if (key === 'aimSensitivity') vodkaEdit.aimSensitivity = Number((x * 0.0015).toFixed(6))
  if (key === 'sensitivity') vodkaEdit.sensitivity = Number((x * 0.135).toFixed(4))
  const out = t.parentElement?.querySelector('output')
  if (out) out.textContent = `${x.toFixed(2)}x`
}
on.action['ctl-save'] = async () => {
  try {
    if (usesHotwireControls()) {
      const { keys, settings } = hwChanges()
      const n = Object.keys(keys).length + Object.keys(settings).length
      const single = Object.keys(advEdit).length
      if (n) takeHotwire(await invoke<HwPayload>('save_controls', { config: S.config, keys, settings }))
      if (single) {
        await invoke<AdvPayload>('save_advanced', { config: S.config, changes: advEdit })
        advEdit = {}
      }
      await loadLayouts()
      notice(`Keys saved: ${n + single} changed. ${single ? 'Single controls start working the next time the game starts.' : 'The engine picks them up even mid-game.'}`)
    } else if (vodkaEdit) {
      const payload = await invoke<BindingsPayload>('save_bindings', { bindingsPath: S.config.paths.bindings, gameDir: S.config.paths.gameDir, bindings: vodkaEdit })
      vodkaSaved = payload.bindings
      vodkaEdit = structuredClone(payload.bindings)
      notice('Keys saved. The engine picks them up even mid-game.')
    }
  } catch (error) {
    notice(error, true)
  }
  redraw()
}

/* ---------- the Couch layout (couch.ts) ---------- */
/** The key layouts to pick from. `pick` is the one shown, `current` the one in use (empty: your own keys). */
export function couchLayouts(): { list: [string, string, string][], pick: string, current: string } {
  const list: [string, string, string][] = [
    ...(layouts?.stock ?? []).map((l): [string, string, string] => [`stock:${l.id}`, l.name, l.about]),
    ...(layouts?.saved ?? []).map((n): [string, string, string] => [`saved:${n}`, n, 'One of your saved layouts.']),
  ]
  return { list, pick: layoutPick, current: layouts?.current ?? '' }
}
export const pickLayout = (which: string): void => { layoutPick = which }
