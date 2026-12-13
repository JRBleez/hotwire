/* ============================================================================
 * Hotwire — Controls. One page, two key-file formats:
 *   controls.ini (LarpCity's format: action names like sprint = SPACE), which Hotwire's engine
 *     reads once the keyboard and mouse port lands (bootstrap hotwireControlsIni)
 *   bindings.ini (VODKA's format: pad buttons like A = Space), read by VODKA and, until then,
 *     by Hotwire's engine
 * Press Change, then a key or mouse button. Esc cancels, Delete clears.
 * The two files are never mixed up: each engine's backend refuses the other's.
 * ============================================================================ */
import { invoke } from '@tauri-apps/api/core'
import { ENGINE_INFO, S, engine, esc, icons, notice, on, redraw, errorText, confirmDialog, usesControlsIni } from './core'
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

const PUNCT_LARP: Record<string, string> = {
  Comma: 'COMMA', Period: 'PERIOD', Minus: 'MINUS', Equal: 'EQUALS', Slash: 'SLASH', Backslash: 'BACKSLASH',
  Semicolon: 'SEMICOLON', Backquote: 'GRAVE', Quote: 'QUOTE', BracketLeft: 'LBRACKET', BracketRight: 'RBRACKET',
  NumpadAdd: 'NUMADD', NumpadSubtract: 'NUMSUBTRACT', NumpadMultiply: 'NUMMULTIPLY', NumpadDivide: 'NUMDIVIDE', NumpadDecimal: 'NUMDECIMAL',
}
const PUNCT_VK: Record<string, string> = {
  Comma: '0xBC', Period: '0xBE', Minus: '0xBD', Equal: '0xBB', Slash: '0xBF', Backslash: '0xDC', Semicolon: '0xBA',
  Backquote: '0xC0', Quote: '0xDE', BracketLeft: '0xDB', BracketRight: '0xDD',
  NumpadAdd: '0x6B', NumpadSubtract: '0x6D', NumpadMultiply: '0x6A', NumpadDivide: '0x6F', NumpadDecimal: '0x6E',
}
/** A keyboard key as the active engine's file names it, or '' when it has no name for it. */
function keyName(code: string): string {
  const larp = usesControlsIni()
  let m = code.match(/^Key([A-Z])$/)
  if (m) return m[1]
  m = code.match(/^Digit(\d)$/)
  if (m) return m[1]
  m = code.match(/^F(\d{1,2})$/)
  if (m && Number(m[1]) <= 12) return `F${m[1]}`
  m = code.match(/^Numpad(\d)$/)
  if (m) return larp ? `NUM${m[1]}` : `Num${m[1]}`
  const both: Record<string, [string, string]> = {
    Space: ['SPACE', 'Space'], Enter: ['ENTER', 'Enter'], NumpadEnter: ['ENTER', 'Enter'], Backspace: ['BACKSPACE', 'Backspace'],
    Tab: ['TAB', 'Tab'], CapsLock: ['CAPSLOCK', 'CapsLock'], ShiftLeft: ['SHIFT', 'Shift'], ShiftRight: ['SHIFT', 'Shift'],
    ControlLeft: ['CTRL', 'Ctrl'], ControlRight: ['CTRL', 'Ctrl'], AltLeft: ['ALT', 'Alt'], AltRight: ['ALT', 'Alt'],
    ArrowUp: ['UP', 'Up'], ArrowDown: ['DOWN', 'Down'], ArrowLeft: ['LEFT', 'Left'], ArrowRight: ['RIGHT', 'Right'],
    Home: ['HOME', 'Home'], End: ['END', 'End'], PageUp: ['PGUP', 'PageUp'], PageDown: ['PGDN', 'PageDown'], Insert: ['INSERT', 'Insert'],
    // (Not through Change, where Esc cancels and Delete clears; the keyboard picture can bind them.)
    Escape: ['ESC', 'Esc'], Delete: ['DELETE', 'Delete'],
  }
  if (both[code]) return larp ? both[code][0] : both[code][1]
  return (larp ? PUNCT_LARP : PUNCT_VK)[code] ?? ''
}
const mouseName = (n: 3 | 4 | 5) => (usesControlsIni() ? `MOUSE${n}` : `Mouse${n}`)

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

/* ---------- what each engine's keys mean ---------- */
type Bind = [key: string, group: string, title: string, desc: string]
const GROUPS: [string, string, string][] = [
  ['options', 'Mouse & options', ''],
  ['foot', 'On foot', 'The (A), (X), (LS)... after a name is the controller button that key presses.'],
  ['driving', 'Driving', 'At the wheel these replace the key\'s on-foot action.'],
  ['menus', 'Menus & phone', 'The arrow keys are the D-pad by default.'],
  ['puzzle', 'Camera & puzzles', 'For minigames and puzzles that use the sticks.'],
  ['flying', 'Flying', 'Pilot seat only. Numpad keys need Num Lock on.'],
  ['other', 'Other', 'Keys in your file that Hotwire has no description for.'],
]
const LARP_BINDS: Bind[] = [
  ['move_up', 'foot', 'Move forward / Gas', 'Forward on foot. Gas in a vehicle with Keyboard driving on; otherwise left click.'],
  ['move_down', 'foot', 'Move backward / Brake', 'Backward on foot. Brake / reverse with Keyboard driving on.'],
  ['move_left', 'foot', 'Move left / Steer left', 'Strafe left on foot, steer left in a vehicle.'],
  ['move_right', 'foot', 'Move right / Steer right', 'Strafe right on foot, steer right in a vehicle.'],
  ['sprint', 'foot', 'Jump / Confirm  (A)', 'Pad A: jump on foot, confirm in menus, handbrake in vehicles.'],
  ['crouch', 'foot', 'Sprint / Horn  (LS)', 'Left stick click: sprint on foot, horn in vehicles.'],
  ['jump', 'foot', 'Melee  (X)', 'Pad X: melee on foot and contextual actions.'],
  ['reload', 'foot', 'Reload / Crouch / Back  (B)', 'Pad B: reload, crouch on foot, back in menus.'],
  ['walk', 'foot', 'Walk (hold)', 'Hold to walk slowly.'],
  ['enter_vehicle', 'foot', 'Enter / Hijack  (Y)', 'Enter, hijack or exit vehicles.'],
  ['interact', 'foot', 'Interact  (D-pad Right)', 'Context interact action.'],
  ['weapon_wheel', 'foot', 'Weapon wheel  (LB)', 'Hold to open the weapon / item wheel.'],
  ['cover', 'foot', 'Cover / Next inventory  (RB)', 'Take cover, switch inventory panels while holding the wheel key.'],
  ['look_behind', 'foot', 'Look behind  (RS)', 'Right stick click.'],
  ['focus', 'foot', 'Focus / Special  (LS+RS)', 'Presses both sticks together.'],
  ['shoot_key', 'foot', 'Shoot, extra key  (RT)', 'Left click always shoots / accelerates.'],
  ['aim_key', 'foot', 'Aim, extra key  (LT)', 'Right click always aims / brakes.'],
  ['handbrake', 'driving', 'Handbrake  (A)', 'Needs Keyboard driving on.'],
  ['horn', 'driving', 'Horn', 'Hold to sound the horn while driving.'],
  ['radio_wheel', 'driving', 'Radio / vehicle menu', 'Radio, indicators and the vehicle menu.'],
  ['headlights', 'driving', 'Headlights', 'Toggles the headlights.'],
  ['confirm', 'menus', 'Confirm (menus)', 'Accept in menus.'],
  ['cancel', 'menus', 'Back (menus)', 'Go back in menus.'],
  ['menu', 'menus', 'Pause / Menu  (Start)', 'Open the pause menu.'],
  ['pause', 'menus', 'Pause', 'Pause the game.'],
  ['view', 'menus', 'Camera / View  (Back)', 'Cycle the camera distance or view.'],
  ['map', 'menus', 'Map', 'Open the map.'],
  ['dpad_up', 'menus', 'D-pad Up (Phone)', 'Phone / menu up.'],
  ['dpad_down', 'menus', 'D-pad Down', 'Character switch / menu down.'],
  ['dpad_left', 'menus', 'D-pad Left', 'Context action / menu left.'],
  ['dpad_right', 'menus', 'D-pad Right', 'Interact / menu right.'],
  ['right_stick_mouse', 'puzzle', 'Mouse as right stick (hold)', 'Steer the right stick with the mouse (minigames).'],
  ['right_stick_up', 'puzzle', 'Right stick up', 'While the mouse is still.'],
  ['right_stick_down', 'puzzle', 'Right stick down', 'While the mouse is still.'],
  ['right_stick_left', 'puzzle', 'Right stick left', 'While the mouse is still.'],
  ['right_stick_right', 'puzzle', 'Right stick right', 'While the mouse is still.'],
  ['left_stick_drag', 'puzzle', 'Puzzle drag: left stick (hold)', 'Hold and move the mouse; letting go centers the stick.'],
  ['right_stick_drag', 'puzzle', 'Puzzle drag: right stick (hold)', 'When a puzzle shows the R stick icon.'],
  ['flight_throttle_up', 'flying', 'Throttle up / climb', 'Plane throttle, helicopter climb.'],
  ['flight_throttle_down', 'flying', 'Throttle down / descend', 'Brake / reverse, helicopter descend.'],
  ['flight_yaw_left', 'flying', 'Yaw left', 'Rudder left.'],
  ['flight_yaw_right', 'flying', 'Yaw right', 'Rudder right.'],
  ['flight_pitch_down', 'flying', 'Nose down', 'Pitch forward.'],
  ['flight_pitch_up', 'flying', 'Nose up', 'Pitch back.'],
  ['flight_roll_left', 'flying', 'Roll left', ''],
  ['flight_roll_right', 'flying', 'Roll right', ''],
  ['flight_fire', 'flying', 'Fire aircraft weapons', ''],
  ['flight_gear', 'flying', 'Landing gear', ''],
]
const LARP_CLASSIC: Record<string, string> = {
  move_up: 'W', move_down: 'S', move_left: 'A', move_right: 'D', walk: 'G', sprint: 'SPACE', jump: 'B', crouch: 'SHIFT',
  reload: 'CTRL', enter_vehicle: 'F, E', interact: 'none', weapon_wheel: 'TAB', cover: 'Q, MOUSE3', look_behind: 'C',
  focus: 'CAPSLOCK', confirm: 'ENTER', cancel: 'BACKSPACE', view: 'V, M', menu: 'ESC', pause: 'P', map: 'none',
  dpad_up: 'UP, T', dpad_down: 'DOWN', dpad_left: 'LEFT', dpad_right: 'RIGHT', aim_key: 'Z', shoot_key: 'X',
  handbrake: 'SPACE', right_stick_mouse: 'ALT', horn: 'G', radio_wheel: 'Q', headlights: 'H',
  left_stick_drag: 'MOUSE4', right_stick_drag: 'R, MOUSE5', flight_throttle_up: 'W, NUMADD', flight_throttle_down: 'S, NUMSUBTRACT',
  flight_yaw_left: 'A, NUM7', flight_yaw_right: 'D, NUM9', flight_pitch_down: 'NUM8, I', flight_pitch_up: 'NUM5, K',
  flight_roll_left: 'NUM4, J', flight_roll_right: 'NUM6, L', flight_fire: 'SPACE, NUM0', flight_gear: 'G',
}
type Opt = [key: string, kind: 'switch' | 'slider' | 'seg', title: string, desc: string, def: string, min?: number, max?: number]
const LARP_OPTS: Opt[] = [
  ['enabled', 'switch', 'Mouse & keyboard', 'Play with mouse and keyboard. Controllers work either way.', '1'],
  ['sensitivity', 'slider', 'Mouse sensitivity', 'How fast the camera turns with the mouse. 1 is normal. In game, [ and ] change it too.', '1', 0.1, 3],
  ['ads_sensitivity', 'slider', 'Aiming sensitivity', 'Mouse speed while aiming, on top of the one above. 1 is no change.', '1', 0.1, 2],
  ['invert_y', 'switch', 'Invert mouse up / down', 'Moving the mouse forward looks down.', '0'],
  ['wheel_invert', 'switch', 'Invert mouse wheel', 'The wheel scrolls weapons and radio the other way.', '0'],
  ['keyboard_driving', 'switch', 'Keyboard driving', 'W / S are gas and brake in cars, boats and bikes, Space is the handbrake. Off: left / right click are gas and brake.', '1'],
  ['vehicle_auto_center', 'seg', 'Driving camera re-centers', 'On: the game\'s own. Auto: after the mouse has been still a moment. Off: stays where you leave it. F8 switches it in game.', '1'],
  ['walk_scale', 'slider', 'Walk speed', 'How fast you go while holding the Walk key (0.4 is normal).', '0.4', 0.1, 1],
  ['lmb_melee', 'switch', 'Punch with left click', 'With no weapon out, left click also punches.', '0'],
  ['flight_mouse', 'switch', 'Fly with the mouse', 'In the pilot\'s seat the mouse flies instead of turning the camera.', '0'],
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
/** What a VODKA bind does in each situation, short, for the keyboard picture (from the
 *  descriptions above). VODKA sends one controller button per key, so the same key does the
 *  button's job in every situation; a bind shows in the situations listed here. */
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

/** The kind of action each VODKA bind is, for the picture's colours. */
const VODKA_CAT: Record<string, Category> = {
  MoveUp: 'move', MoveDown: 'move', MoveLeft: 'move', MoveRight: 'move', A: 'move', LS: 'move', Sprint: 'move', Dive: 'move',
  RT: 'combat', LT: 'combat', X: 'combat', B: 'combat', LB: 'combat', RB: 'combat', RS: 'combat', Focus: 'combat', QuickThrow: 'combat', SwitchShoulder: 'combat',
  Y: 'vehicle', Handbrake: 'vehicle', Headlights: 'vehicle', VehicleAim: 'vehicle', DpadRight: 'vehicle',
  Menu: 'menus', View: 'menus', DpadUp: 'menus', DpadDown: 'menus', DpadLeft: 'menus',
  RightStickMouse: 'special', LookUp: 'special', LookDown: 'special', LookLeft: 'special', LookRight: 'special', AircraftYawLeft: 'special', AircraftYawRight: 'special',
}
/** The kind of action a bind is, in situation `sit`. */
function categoryOf(b: Bind, sit: string): Category {
  if (!usesControlsIni() && VODKA_CAT[b[0]]) {
    // At the wheel the movement and trigger keys drive.
    if (sit === 'driving' && ['RT', 'LT', 'LS'].includes(b[0])) return 'move'
    return VODKA_CAT[b[0]]
  }
  if (b[1] === 'driving') return 'vehicle'
  if (b[1] === 'menus') return 'menus'
  if (b[1] === 'flying' || b[1] === 'puzzle') return 'special'
  return /^move|walk|sprint|jump|crouch/i.test(b[0]) ? 'move' : 'combat'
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

/** VODKA reads these as one key only; a second key makes it reject the whole bindings.ini
 *  and turn keyboard and mouse off for the session. */
const VODKA_SINGLE = new Set(['Headlights', 'QuickThrow', 'SwitchShoulder', 'Dive', 'VehicleAim', 'Handbrake', 'AircraftYawLeft', 'AircraftYawRight', 'RightStickMouse'])
const singleKey = (key: string): boolean => !usesControlsIni() && VODKA_SINGLE.has(key)

/* ---------- state ---------- */
let group = 'foot'
let capture: { key: string; add: boolean } | null = null
let cancelledAt = 0
let cancelledKey = ''
// LarpCity
let larpSaved: Record<string, string> | null = null
let larpEdit: Record<string, string> = {}
let larpExists = false
let larpProfileNew: string | null = null
// VODKA
let vodkaSaved: Bindings | null = null
let vodkaEdit: Bindings | null = null
let loadError = ''
let loading = false
let loadedKey = ''
// The keyboard and mouse picture
let mapPick = ''
let mapLayout: Layout = (() => { try { return localStorage.getItem('hotwire.keyboardLayout') === 'tkl' ? 'tkl' : 'full' } catch { return 'full' } })()
let mapAll = (() => { try { return localStorage.getItem('hotwire.keyboardNames') === 'all' } catch { return false } })()
let mapShown = (() => { try { return localStorage.getItem('hotwire.keyboardMap') !== 'hidden' } catch { return true } })()

function loadKey(): string {
  return `${engine()}|${S.config.paths.larpExe}|${S.config.paths.bindings}|${S.config.paths.gameDir}`
}

export async function loadControls(force = false): Promise<void> {
  const key = loadKey()
  if (!force && key === loadedKey) return
  loadedKey = key
  loadError = ''
  capture = null
  loading = true
  try {
    if (usesControlsIni()) {
      const payload = await invoke<{ path: string; exists: boolean; values: Record<string, string> }>('load_controls', { config: S.config })
      larpSaved = payload.values
      larpEdit = { ...payload.values }
      larpExists = payload.exists
      larpProfileNew = null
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
export function forgetControls(): void {
  loadedKey = ''
  larpSaved = null
  vodkaSaved = null
}

/* ---------- LarpCity helpers ---------- */
function larpChanges(): Record<string, string> {
  const out: Record<string, string> = {}
  if (!larpSaved) return out
  let binds = false
  for (const [k, v] of Object.entries(larpEdit)) {
    const before = larpSaved[k]
    const isBind = LARP_BINDS.some(b => b[0] === k) || (k in larpSaved && !LARP_OPTS.some(o => o[0] === k) && k !== 'profile')
    const same = isBind ? norm(v) === norm(before) : String(v) === String(before ?? '')
    if (!same && !(before === undefined && v === (LARP_OPTS.find(o => o[0] === k)?.[4] ?? ''))) {
      out[k] = isBind ? (list(v).length ? list(v).join(', ') : 'none') : v
      if (isBind) binds = true
    }
  }
  // F10's rule: a preset (classic / modern) replaces every key; your own keys are "custom".
  let profile = larpSaved.profile ?? 'classic'
  if (larpProfileNew) {
    profile = larpProfileNew
    if (LARP_BINDS.some(([k]) => k in larpEdit && norm(larpEdit[k]) !== norm(LARP_CLASSIC[k] ?? larpEdit[k]))) profile = 'custom'
  } else if (binds) profile = 'custom'
  if (profile !== (larpSaved.profile ?? 'classic') || (!larpExists && Object.keys(out).length)) out.profile = profile
  return out
}

/* ---------- VODKA helpers ---------- */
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
  if (usesControlsIni()) return Object.keys(larpChanges()).filter(k => k !== 'profile').length || (larpChanges().profile ? 1 : 0)
  return vodkaChanges()
}

/* ---------- rendering ---------- */
function bindValue(key: string): string[] {
  return usesControlsIni() ? list(larpEdit[key]) : list(vodkaEdit?.keys[key])
}
function bindSaved(key: string): string[] {
  return usesControlsIni() ? list(larpSaved?.[key]) : list(vodkaSaved?.keys[key])
}

function clashes(binds: Bind[]): Map<string, string[]> {
  const byKey = new Map<string, Bind[]>()
  for (const b of binds) for (const k of bindValue(b[0])) {
    const id = `${b[1]}|${k.toUpperCase()}`
    byKey.set(id, [...(byKey.get(id) ?? []), b])
  }
  const out = new Map<string, string[]>()
  for (const b of binds) {
    const others = new Set<string>()
    for (const k of bindValue(b[0])) for (const o of byKey.get(`${b[1]}|${k.toUpperCase()}`) ?? []) if (o !== b) others.add(o[2].replace(/\s+\(.*$/, ''))
    if (others.size) out.set(b[0], [...others])
  }
  return out
}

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
  const classic = usesControlsIni() ? LARP_CLASSIC[key] : VODKA_LARP_STYLE[key]?.join(', ')
  const tags = `${dirty ? '<span class="tag unsaved">Not saved</span>' : ''}${clash ? `<span class="tag clash">Same key as ${esc(clash.join(', '))}</span>` : ''}`
  return `<div class="row${dirty ? ' dirty' : ''}${capturing ? ' capturing' : ''}">
    <div class="row-info"><div class="row-title">${esc(title)}${tags}</div>${desc ? `<div class="row-desc">${esc(desc)}</div>` : ''}</div>
    <div class="caps">${caps}</div>
    <div class="row-ctl">
      <button class="btn sm" style="min-width:78px" data-action="ctl-change" data-key="${esc(key)}" data-tip="Then press the new key or mouse button">${capturing ? 'Cancel' : 'Change'}</button>
      ${singleKey(key) ? '' : `<button class="icon-btn" data-action="ctl-add" data-key="${esc(key)}" data-tip="Add a second key for this">${icons.plus}</button>`}
      <button class="icon-btn" data-action="ctl-clear" data-key="${esc(key)}" data-tip="Remove every key from this"${cur.length ? '' : ' disabled'}>${icons.x}</button>
      <button class="icon-btn" data-action="ctl-default" data-key="${esc(key)}" data-tip="${esc(classic !== undefined ? `Back to the LarpCity Classic PC key: ${classic || 'none'}` : 'No default known')}"${classic !== undefined && norm(classic) !== norm(cur) ? '' : ' style="visibility:hidden"'}>${icons.undo}</button>
    </div></div>`
}

function sliderRow(id: string, title: string, desc: string, value: number, min: number, max: number, step: number, shown: string, dirty: boolean): string {
  return `<div class="row${dirty ? ' dirty' : ''}"><div class="row-info"><div class="row-title">${esc(title)}${dirty ? '<span class="tag unsaved">Not saved</span>' : ''}</div><div class="row-desc">${esc(desc)}</div></div>
    <div class="row-ctl slider"><input type="range" min="${min}" max="${max}" step="${step}" value="${value}" data-input="${esc(id)}"><output>${esc(shown)}</output></div></div>`
}

function renderLarpOptions(): string {
  return LARP_OPTS.map(o => {
    const [key, kind, title, desc, def, min, max] = o
    const cur = larpEdit[key] ?? def
    const savedV = larpSaved?.[key] ?? def
    const dirty = kind === 'slider' ? Number(cur) !== Number(savedV) : String(cur) !== String(savedV)
    if (kind === 'slider') {
      const v = Math.min(max!, Math.max(min!, Number(cur) || Number(def)))
      return sliderRow(`ctl-lopt:${key}`, title, desc, v, min!, max!, 0.05, key === 'walk_scale' ? `${Math.round(v * 100)}%` : `${v.toFixed(2)}x`, dirty)
    }
    if (kind === 'seg') {
      const n = cur === 'on' || cur === 'true' ? '1' : cur === 'off' || cur === 'false' ? '0' : cur
      return `<div class="row${dirty ? ' dirty' : ''}"><div class="row-info"><div class="row-title">${esc(title)}${dirty ? '<span class="tag unsaved">Not saved</span>' : ''}</div><div class="row-desc">${esc(desc)}</div></div>
        <div class="row-ctl"><div class="seg">${[['1', 'On'], ['auto', 'Auto'], ['0', 'Off']].map(([v, l]) => `<button data-seg="ctl-lopt:${key}" data-value="${v}" aria-pressed="${v === n}">${l}</button>`).join('')}</div></div></div>`
    }
    const onNow = /^(1|on|true|yes)$/i.test(cur)
    return `<div class="row${dirty ? ' dirty' : ''}"><div class="row-info"><div class="row-title">${esc(title)}${dirty ? '<span class="tag unsaved">Not saved</span>' : ''}</div><div class="row-desc">${esc(desc)}</div></div>
      <div class="row-ctl"><label class="switch"><input type="checkbox" data-toggle="ctl-lopt:${key}"${onNow ? ' checked' : ''}><span></span></label></div></div>`
  }).join('')
}

function renderVodkaOptions(): string {
  const e = vodkaEdit!
  const s = vodkaSaved!
  const sw = (k: keyof Bindings, title: string, desc: string) => {
    const dirty = e[k] !== s[k]
    return `<div class="row${dirty ? ' dirty' : ''}"><div class="row-info"><div class="row-title">${esc(title)}${dirty ? '<span class="tag unsaved">Not saved</span>' : ''}</div><div class="row-desc">${esc(desc)}</div></div>
      <div class="row-ctl"><label class="switch"><input type="checkbox" data-toggle="ctl-vopt:${k}"${e[k] ? ' checked' : ''}><span></span></label></div></div>`
  }
  const sg = (k: keyof Bindings, title: string, desc: string, opts: [string, string][]) => {
    const dirty = e[k] !== s[k]
    return `<div class="row${dirty ? ' dirty' : ''}"><div class="row-info"><div class="row-title">${esc(title)}${dirty ? '<span class="tag unsaved">Not saved</span>' : ''}</div><div class="row-desc">${esc(desc)}</div></div>
      <div class="row-ctl"><div class="seg">${opts.map(([v, l]) => `<button data-seg="ctl-vopt:${k}" data-value="${v}" aria-pressed="${e[k] === v}">${l}</button>`).join('')}</div></div></div>`
  }
  const aimX = e.aimSensitivity / 0.0015
  const stickX = e.sensitivity / 0.135
  return [
    sliderRow('ctl-vopt:aimSensitivity', 'Mouse sensitivity', 'How fast the camera turns with the mouse (1:1 aiming). 1x is VODKA\'s normal. In game, [ and ] change it too.', Number(aimX.toFixed(2)), 0.1, 5, 0.05, `${aimX.toFixed(2)}x`, e.aimSensitivity !== s.aimSensitivity),
    sw('nativeAim', 'Native 1:1 mouse aiming', 'The mouse moves the camera directly, like a PC game. Off: the mouse moves a virtual right stick. Needs a restart.'),
    sliderRow('ctl-vopt:sensitivity', 'Stick sensitivity', 'Used when native aiming is off. 1x is normal.', Number(stickX.toFixed(2)), 0.1, 5, 0.05, `${stickX.toFixed(2)}x`, e.sensitivity !== s.sensitivity),
    sw('invertY', 'Invert mouse up / down', 'Moving the mouse forward looks down.'),
    sw('keyboardDriving', 'Keyboard driving', 'W / S are gas and brake, A / D steer.'),
    sg('vehicleAutoCenter', 'Driving camera re-centers', 'On: the game\'s own. Auto: after the mouse has been still a moment. Off: stays where you leave it.', [['on', 'On'], ['auto', 'Auto'], ['off', 'Off']]),
    sg('prompts', 'Button icons', 'Auto switches between controller and keyboard icons as you change input. Needs a restart.', [['auto', 'Auto'], ['keys', 'Keyboard'], ['xbox', 'Xbox'], ['playstation', 'PlayStation']]),
    sg('sprintMode', 'Sprint mode', 'How the optional Auto-sprint key sprints: tap A repeatedly, hold A, click LS once, or hold LS.', [['tap', 'Tap'], ['holda', 'Hold'], ['click', 'Click LS'], ['hold', 'Hold LS']]),
    sw('nativeActions', 'VODKA extra actions', 'Headlights, quick throw, shoulder swap, underwater dive and drive-by aiming keys.'),
    sw('wheelWeaponSwitch', 'Mouse wheel switches weapons', ''),
    sw('menuMouse', 'Mouse in menus', 'Use the mouse pointer in the game\'s menus. Needs a restart.'),
  ].join('')
}

/* ---------- the keyboard and mouse picture ---------- */
const RESERVED_F = () => (usesControlsIni() ? [7, 8, 9, 10] : [5, 6, 7, 8, 9, 10])
/** The situation the picture shows: the chosen tab's, On foot for the others. */
function situation(): string {
  return ['options', 'all', 'other'].includes(group) ? 'foot' : group
}
/** Whether bind `b` works in situation `sit`, and what to call it there. */
function inSituation(b: Bind, sit: string): string | null {
  if (!usesControlsIni() && VODKA_SHORT[b[0]]) return VODKA_SHORT[b[0]][sit] ?? null
  if (b[1] !== sit) return null
  const t = b[2].replace(/\s+\(.*$/, '').split(' / ')[0]
  return t.length > 14 ? `${t.slice(0, 13)}…` : t
}
/** The four movement binds share one name in the picture, on the forward key. */
const MOVE_GROUP: Record<string, string[]> = { vodka: ['MoveUp', 'MoveDown', 'MoveLeft', 'MoveRight'], larp: ['move_up', 'move_down', 'move_left', 'move_right'] }
function onKey(binds: Bind[], name: string, sit: string): OnKey[] {
  const out: OnKey[] = []
  const move = MOVE_GROUP[usesControlsIni() ? 'larp' : 'vodka']
  for (const b of binds) {
    let shortName = inSituation(b, sit)
    const keys = bindValue(b[0])
    if (!shortName || !keys.some(k => k.toUpperCase() === name.toUpperCase())) continue
    let primary = keys[0].toUpperCase() === name.toUpperCase()
    if (move.includes(b[0])) {
      primary = primary && b[0] === move[0]
      if (b[0] === move[0]) shortName = sit === 'driving' ? 'Drive' : 'Move'
    }
    out.push({ key: b[0], short: shortName, title: b[2].replace(/\s+\(.*$/, ''), cat: categoryOf(b, sit), primary })
  }
  return out
}
function renderKeyboardMap(binds: Bind[]): string {
  const sit = situation()
  const sitName = GROUPS.find(g => g[0] === sit)?.[1] ?? 'On foot'
  const larp = usesControlsIni()
  const map = renderMap({
    layout: mapLayout,
    keyName,
    mouseName: part => (larp ? part[2] : part[1]),
    on: name => onKey(binds, name, sit),
    blocked: code => {
      const f = code.match(/^F(\d{1,2})$/)
      return f && RESERVED_F().includes(Number(f[1])) ? `${code} is one of the engine's own hotkeys` : ''
    },
    selected: mapPick,
    all: mapAll,
  })
  let pick = ''
  if (mapPick) {
    const acts = onKey(binds, mapPick, sit)
    const choices = binds
      .filter(b => inSituation(b, sit) && !bindValue(b[0]).some(k => k.toUpperCase() === mapPick.toUpperCase()))
      .map(b => [b[0], b[2].replace(/\s+\(.*$/, '')] as [string, string])
    pick = renderPick(keyLabel(mapPick), sitName, acts, choices)
  }
  return `<div class="card kbm-card">
    <div class="hstack" style="justify-content:space-between;flex-wrap:wrap;gap:8px">
      <div><b>${esc(sitName)}</b> <span class="small">Click a key, mouse button or name to change it.${larp ? '' : ' Each key presses one controller button, so it does that button\'s job in every situation.'}</span></div>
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

export function renderControls(): string {
  if (!S.ready) return `<div class="card empty"><strong>Set up the engine first</strong>Point Hotwire at the game and the engine on the Play page.</div>`
  if (loading) return `<div class="card empty">Loading your keys...</div>`
  if (loadError) return `<div class="card empty"><strong>Couldn't read your keys</strong>${esc(loadError)}<div style="margin-top:12px"><button class="btn sm" data-action="ctl-reload">${icons.refresh} Try again</button></div></div>`
  const larp = usesControlsIni()
  if (larp ? !larpSaved : !vodkaEdit) return `<div class="card empty">Loading your keys...</div>`
  const binds = larp ? [...LARP_BINDS.filter(b => b[0] in larpEdit || b[0] in (larpSaved ?? {}))] : VODKA_BINDS
  if (larp) for (const k of Object.keys(larpEdit)) if (!LARP_BINDS.some(b => b[0] === k) && !LARP_OPTS.some(o => o[0] === k) && k !== 'profile' && k !== 'stick_drag_range') binds.push([k, 'other', k.replace(/_/g, ' '), ''])
  const groups = GROUPS.filter(([id]) => id === 'options' || binds.some(b => b[1] === id))
  if (!groups.some(([id]) => id === group) && group !== 'all') group = 'foot'
  const clash = clashes(binds)
  const dirty = controlsDirty()
  const profile = larp ? (larpChanges().profile ?? larpSaved?.profile ?? 'classic') : ''
  const body = (id: string) => {
    const [, name, sub] = GROUPS.find(g => g[0] === id)!
    const inner = id === 'options' ? (larp ? renderLarpOptions() : renderVodkaOptions()) : binds.filter(b => b[1] === id).map(b => bindRow(b, clash.get(b[0]))).join('')
    return `<div class="section-h">${esc(name)}</div>${sub ? `<div class="small" style="margin:-4px 0 10px">${esc(sub)}</div>` : ''}${inner}`
  }
  return `
    <div class="card" style="display:flex;align-items:center;gap:14px;flex-wrap:wrap">
      <div style="flex:1;min-width:260px">
        <b>${esc(ENGINE_INFO[engine()].name)} keys</b>
        ${larp ? `<span class="chip ${profile === 'custom' ? 'hot' : ''}" style="margin-left:8px">${profile === 'custom' ? 'Your own keys' : profile === 'modern' ? 'Modern PC' : 'Classic PC'}</span>` : ''}
        <div class="small">Press Change, then the key or mouse button you want. ${larp ? 'Saved to controls.ini; the game picks it up at the next start (F10 in game edits the same file live).' : 'Saved to bindings.ini; the engine reloads it even while you play.'}</div>
      </div>
      <div class="hstack">
        ${larp
          ? `<button class="btn sm" data-action="ctl-preset" data-preset="classic" data-tip="Every key back to LarpCity's Classic PC layout, mouse settings back to normal">Classic PC keys</button>`
          : `<button class="btn sm" data-action="ctl-preset" data-preset="larpstyle" data-tip="LarpCity's Classic PC keys for VODKA: Shift sprints, Space jumps, Ctrl crouches">LarpCity-style keys</button>
             <button class="btn sm" data-action="ctl-preset" data-preset="vodka" data-tip="VODKA's own default keys">VODKA defaults</button>`}
        ${larp ? `<button class="btn sm ghost" data-action="ctl-open" data-tip="Open controls.ini in Notepad">${icons.folder} File</button>` : ''}
      </div>
    </div>
    <div class="pills">${groups.map(([id, name]) => `<button class="pill" data-action="ctl-group" data-group="${id}" aria-pressed="${id === group}">${esc(name)}</button>`).join('')}<button class="pill" data-action="ctl-group" data-group="all" aria-pressed="${group === 'all'}">All keys</button>${mapShown ? '' : '<button class="pill" data-action="ctl-maptoggle" data-tip="Show the keyboard and mouse picture">Show keyboard</button>'}</div>
    ${mapShown && group !== 'options' ? renderKeyboardMap(binds) : ''}
    ${group === 'all' ? groups.filter(([id]) => id !== 'options').map(([id]) => body(id)).join('') : body(group)}
    <div class="footer"><div class="footer-inner">
      <div class="footer-state${dirty ? ' dirty' : ''}"><span class="dot ${dirty ? 'bad' : 'ok'}"></span>${dirty ? `${dirty} change${dirty === 1 ? '' : 's'} not saved yet` : larp && !larpExists ? 'Using the Classic PC keys (no controls.ini yet)' : 'Everything is saved'}</div>
      <span class="spacer"></span>
      <button class="btn" data-action="ctl-undo"${dirty ? '' : ' disabled'}>Undo changes</button>
      <button class="btn primary" data-action="ctl-save" style="min-width:110px"${dirty ? '' : ' disabled'}>Save</button>
    </div></div>`
}

/* ---------- editing ---------- */
function setBind(key: string, keys: string[]): void {
  if (singleKey(key)) keys = keys.slice(-1)
  if (usesControlsIni()) larpEdit[key] = keys.length ? keys.join(', ') : 'none'
  else if (vodkaEdit) vodkaEdit.keys[key] = keys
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
  const keys = add ? [...bindValue(key).filter(k => k.toUpperCase() !== name.toUpperCase()), name] : [name]
  setBind(key, keys)
  capture = null
  notice(`Set to ${keys.map(keyLabel).join(' or ')}. Press Save to keep it.`)
  redraw()
}

/** Keyboard while a Change waits. Returns true when it used the key. */
export function captureKey(e: KeyboardEvent): boolean {
  if (!capture) return false
  e.preventDefault()
  e.stopPropagation()
  if (e.code === 'Escape') { capture = null; notice('Not changed.'); redraw(); return true }
  if (e.code === 'Delete') { setBind(capture.key, []); capture = null; notice('Key removed. Press Save to keep it.'); redraw(); return true }
  const fkey = e.code.match(/^F(\d{1,2})$/)
  const reserved = usesControlsIni() ? [7, 8, 9, 10] : [5, 6, 7, 8, 9, 10]
  if (fkey && reserved.includes(Number(fkey[1]))) {
    notice(`${e.code} is one of the engine's own hotkeys. Pick another key.`, true)
    return true
  }
  const name = keyName(e.code)
  if (!name) { notice(`That key (${e.code}) can't be used. Pick another one.`, true); return true }
  finish(name)
  return true
}

/** Mouse while a Change waits: middle and side buttons bind, left / right click cancel. */
export function captureMouse(e: MouseEvent): boolean {
  if (!capture) return false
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
}

on.action['ctl-group'] = t => { group = t.dataset.group ?? 'foot'; capture = null; redraw() }
on.action['ctl-mapkey'] = t => { const n = t.dataset.name ?? ''; mapPick = mapPick.toUpperCase() === n.toUpperCase() ? '' : n; redraw() }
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
  setBind(key, bindValue(key).filter(k => k.toUpperCase() !== mapPick.toUpperCase()))
  notice(`${keyLabel(mapPick)} taken off. Press Save to keep it.`)
  redraw()
}
on.select['ctl-mapassign'] = (_t, value) => {
  if (!value || !mapPick) return
  setBind(value, [...bindValue(value), mapPick])
  notice(`${keyLabel(mapPick)} added. Press Save to keep it.`)
  redraw()
}
on.action['ctl-change'] = t => startCapture(t.dataset.key ?? '', false)
on.action['ctl-add'] = t => startCapture(t.dataset.key ?? '', true)
on.action['ctl-clear'] = t => { setBind(t.dataset.key ?? '', []); redraw() }
on.action['ctl-default'] = t => {
  const key = t.dataset.key ?? ''
  const def = usesControlsIni() ? list(LARP_CLASSIC[key]) : VODKA_LARP_STYLE[key] ?? []
  setBind(key, def)
  redraw()
}
on.action['ctl-reload'] = async () => { await loadControls(true); redraw() }
on.action['ctl-open'] = async () => { try { await invoke('open_controls') } catch (error) { notice(error, true) } }
on.action['ctl-undo'] = () => {
  if (usesControlsIni()) { larpEdit = { ...(larpSaved ?? {}) }; larpProfileNew = null } else if (vodkaSaved) vodkaEdit = structuredClone(vodkaSaved)
  capture = null
  notice('Changes undone.')
  redraw()
}
on.action['ctl-preset'] = async t => {
  const which = t.dataset.preset
  if (which === 'classic') {
    if (!(await confirmDialog('Classic PC keys', 'Put every key back to LarpCity\'s Classic PC layout and the mouse settings back to normal? Nothing is kept until you press Save.', 'Reset keys'))) return
    for (const [k, v] of Object.entries(LARP_CLASSIC)) if (k in larpEdit || LARP_BINDS.some(b => b[0] === k)) larpEdit[k] = v
    larpEdit.sensitivity = '1'
    larpEdit.ads_sensitivity = larpSaved?.ads_sensitivity !== undefined ? '1' : larpEdit.ads_sensitivity ?? '1'
    larpEdit.invert_y = '0'
    larpEdit.wheel_invert = '0'
    larpProfileNew = 'classic'
  } else if (which === 'larpstyle' && vodkaEdit) {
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
on.toggle['ctl-lopt'] = (t, _v, key) => { larpEdit[key] = (t as HTMLInputElement).checked ? '1' : '0'; redraw() }
on.seg['ctl-lopt'] = (_t, value, key) => { larpEdit[key] = value; redraw() }
on.input['ctl-lopt'] = (t, value, key) => {
  larpEdit[key] = String(Number(Number(value).toFixed(2)))
  const out = t.parentElement?.querySelector('output')
  if (out) out.textContent = key === 'walk_scale' ? `${Math.round(Number(value) * 100)}%` : `${Number(value).toFixed(2)}x`
}
on.toggle['ctl-vopt'] = (t, _v, key) => { if (vodkaEdit) (vodkaEdit as unknown as Record<string, unknown>)[key] = (t as HTMLInputElement).checked; redraw() }
on.seg['ctl-vopt'] = (_t, value, key) => { if (vodkaEdit) (vodkaEdit as unknown as Record<string, unknown>)[key] = value; redraw() }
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
    if (usesControlsIni()) {
      if (S.process?.active) { notice('Close the game first: its F10 menu writes controls.ini while it runs.', true); return }
      const changes = larpChanges()
      const payload = await invoke<{ values: Record<string, string>; exists: boolean }>('save_controls', { config: S.config, changes })
      larpSaved = payload.values
      larpEdit = { ...payload.values }
      larpExists = payload.exists
      larpProfileNew = null
      notice(`Controls saved: ${Object.keys(changes).length} changed. They work at the next start.`)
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
