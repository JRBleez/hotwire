# hotwire-core changes from VODKA

Base: VODKA 0.8.1. Each line is one `engine:` commit. Newest first.

## Unreleased (goes out with the next release)

- **The item wheel's keys** (`mnk.rs` `ItemClick`, `hotwire_keymap.rs`, `larp-game/src/prompts.rs`; not tried in game yet):
  - `E` equipped an item and used a heal as well: `HUD_QUICK_SELECT_QUICK_USE_PRIMARY` had a keyboard input on `E` since
    0.8.3.110. The open wheel's controls are worked through the pad's buttons alone again, so the heal is on the jump key
    (X) and the adrenaline on the enter vehicle key (Y), as their prompts say.
  - Left click puts on or takes off an item with nothing to step through (A) and still steps through the others (LT). The
    controls don't tell the two apart, the prompts do: the keyboard's live icons now report which of them are on screen,
    going by `visible` and `alpha` up to the stage. With an LT or RT prompt up, or no A prompt, the click steps as before.
    The A prompt shows the left click while that is what it does; `E` still equips everywhere.
  - In the item wheel the mouse wheel only changes how an item is worn; it stepped to another item too.
- **Two driving controls** (`mnk.rs` `ride_keys`, `hotwire_keymap.rs`; not tried in game yet):
  - Holding Interact (`E`, D-pad right) in a car flashed its menu. That menu turns the handbrake off and puts a script
    button on A, so it read as a rented ride; the ride's keys made `E` another button, the D-pad was let go and the menu
    shut 0.1 s later. A ride's keys no longer come in while a D-pad key is held.
  - In the vehicle menu (`Q`) the wheel's tilt changed no station since 0.8.3.110. The tilt presses LB / RB, and
    `HUD_QUICK_SELECT_AUDIO_SELECTION_PREV` / `NEXT` had been given a keyboard input too; as with the wheel's RB before,
    the title then seems to take the control from the keyboard alone. They, the volume pair, `FRONTEND_LB` and
    `GAME_MENU_TAB_LEFT` are back on LB / RB only, and `OPEN_VEHICLE_TRUNK_MENU` (LB) no longer sits on `Q`.
- **Fast Lighting, a quick test** (`larp-gpu/src/hotwire_fast.rs`, `shaders/fast-lighting`; not tried in game yet): PengVIn's
  shortcuts (joshdude, GPL-3.0), off unless `HOTWIRE_FAST_LIGHTING` is set in `hotwire-test-switches.ini`. `rays` ends the
  rays of indirect light after 20 m, of reflections after 40 m and of the light on transparent things after 14 m; `shading`
  shades glass, smoke and particles once per 2x2 pixels; `1` does both. The log's "fast lighting" lines say what is on.
  Not taken: its rewritten shaders and the earlier culling of distant shadow casters. One commit, to take out if unwanted.
- **The engine fixes of VODKA Continued 1.1.5** (`c978c885`; what was taken and what was kept is in ENGINE.md). Fewer
  crashes at the start and in mission scripts, tighter video memory, less memory taken in the background, ray tracing
  that reads triangle corners from NVIDIA's own structures (`LARP_RT_NVAPI_NATIVE=0` turns it off), quicker sound
  decoding, 25 as a frame rate limit, first person in vehicles only, the F9 panel at the top or bottom centre.
  - New in F10 and the launcher: Smooth lamp shadows (Hotwire: off by default, it costs frame rate) and AMD Anti-Lag 2.
  - Without a frame rate limit of your own the engine now uses 60 in place of the game's 30.
  - Not taken: the early search for controllers at the start (it needs their input code), path tracing's F10 page.
  - CI fetches AMD's FidelityFX SDK files (checked by hash) for FSR frame generation's fixes.
- **Submissions go to the card from their own thread, in parts** (`larp-gpu/src/submitahead.rs`, `host/sendprep.rs`):
  `LARP_SUBMIT_AHEAD` is on by default from 16 processor threads up, and while it is on
  `LARP_SEND_AS_PREPARED_MAX_INFLIGHT` defaults to 0 (the limit of two kept every batch whole during play). The two were
  tested as one change on an i7-12700K and RTX 4070 Ti Super: 37.7 fps against 35.5 on average, different drives.
  Frame generation was off in those tests. `LARP_SUBMIT_AHEAD=0` in `hotwire-test-switches.ini` turns both off.
- larp-gpu's own unit tests compile again (two of them had not followed the F9 counter).
- **Names for the title's controls** (`hotwire_control_names.rs`, 748 names; `native_actions.rs`): the logs and the input
  atlas name every control they can instead of 15 of them, and once a session the log says how many controls the title
  has, how many have a name, and the hashes of the rest. Shared atlas data stays raw hashes. Names from Clancy and
  PengVIn (GPL-3.0), a few found here.
- **A key straight on one control** (`hotwire_direct.rs`, `native_actions.rs` `SLOT_DIRECT`; not tried in game yet): lines
  such as `INPUT_VEH_ROOF = K` in an optional `hotwire-actions.ini` beside `hotwire-controls.ini`. Each key (16 at most)
  is an input of its own on that control's mapping, as the headlights' and dive keys already are, so nothing else on the
  same controller button is pressed. Hotwire never writes the file; without it nothing changes. Stick controls, mouse
  wheel notches and controls `hotwire-controls.ini` already feeds are refused, with a log line.
- **Moving the mouse in a shop steps the selection** (`gameinput/menumouse.rs`, `hold_in_shop` / `shop_motion`): the
  Pay 'n' Spray, mod shops, wardrobe and gun stores report no item positions, so there is nothing to hover yet. Until
  the real pointer, mouse motion is read each poll (the hidden pointer goes back to the middle) and each twelfth of
  the window's height is one D-pad step: up / down through rows (with the wheel's queue), left / right across colour
  grids (paced the same way). Only the stronger axis counts. `HOTWIRE_SHOP_STEP_PX` sets the step size.
- **NVIDIA shader heap and own shader cache** (`larp-gpu/src/nvprofile.rs`, `apps/larp/src/main.rs`, `larp-gpu/src/drivercache.rs`):
  the heap setting (0x001ABC0F) is a size in bytes and is now only raised (never OR-ed, which turned 2048 into 0xC0000000).
  `nvprofile --heap-mb 1024|2048` sets it, `--isolate-cache` moves the driver's shader cache for the engine to
  `cache\nv-dxcache` beside it (0x00199FFF) with no size limit (0x00AC8497), `--status` prints one line for the launcher.
  The RAM trimmer counts the moved cache's `.nvph` files. Values from Vertex (via CNF's larp and Darner's larp-rtx).
- **Black squares and blooms under DLSS** (`larp-gpu/src/dlss/sanitize.rs`, called in `dlss.rs` before the Super
  Resolution and Ray Reconstruction evaluations): a NaN or infinity in the colour or motion vectors spreads over a DLSS
  block and stays in its history (near the sun, on car paint, on glass). One compute pass copies both into pooled
  rings of four, with non-finite values set to 0 (and negative colour to 0); UNORM inputs pass through. RR's own colour
  copy is left alone. Ported from Vertex v3.3.0 (Neon and the Vertex Team), which adapted it from Tequila; Hotwire
  flushes the list's pending barriers first. `LARP_DLSS_SANITIZE=0` turns it off.
- **Picture in F10** (`larp-game/src/hotwire_picture.rs`, shared with the launcher; `larp-hle/src/settings/menu/hotwire_picture.rs`):
  a Picture row (Console, Sharp, Pro) in the Graphics tab, before Detail. Choosing a level writes each of its title
  settings through the menu's own `change`, so they apply at once. Mixed hand-set values show as Custom.
- **Quit to launcher in F10** (`larp-hle/src/settings/menu/`: `controls.rs` `Id::QuitToLauncher`, `change.rs`, `view.rs`,
  `catalog.rs` group "Game" at the top of Graphics; works without the mouse and keyboard layer): press twice to end the game the way its window's close button does
  (`lifecycle::end_title`: saves drained, pipeline cache kept). F10 still opens on the first setting below it. The
  launcher comes back to the front whenever the game ends.
- **Headlight and lamp shadow ripples** (`larp-gpu/src/pipeline/hotwire_d16.rs`, `pipeline/host.rs`): the title's 16-bit
  depth with stencil (format 118) is hosted as 24-bit depth, so its constant depth bias was 256 times too small and
  surfaces shadowed themselves. Pipelines on that format now get the bias in 24-bit steps (slope bias and clamp
  unchanged); their cache name gains ` hotwire-d16-bias`, so only those pipelines rebuild. Adapted from
  larp-more-better v0.8.1 (Beer). `HOTWIRE_D16_BIAS=0` or `LARP_D16_BIAS=0` turns it off.
- **Shops: tabs on the arrow keys, W / A / S / D move** (`hotwire_controls.rs`: Shops & wardrobe `tab_left` /
  `tab_right` default Left / Right, `left` / `right` default A / D, so colour grids move on W / A / S / D). While shop
  tab keys are set, the On foot LB / RB keys (Tab, the cover key) no longer switch shop tabs (`vodka_text`). The menu
  mouse's wheel tilt still switches tabs; a mouse that can't tilt-scroll can send the arrow keys instead. The stock
  GTA V Classic layouts match (`layouts.rs`).
- **Weapon wheel: wear style on the mouse wheel** (`hotwire_controls.rs`: Weapon wheel `dpad_up` / `dpad_down`
  default WheelUp / WheelDown, "Wear style up / down"). The wheel's prompts keep the mouse wheel's notches as keys
  (`mnk.rs` `bound_keys_with`) and draw them as the mouse with its wheel lit (`prompts.rs` `MW↑` / `MW↓`).
- **Menus: quick wheel scrolls keep up; the wheel's tilt moves between tabs** (`menumouse.rs`): with notches waiting,
  each press is shorter (36 ms down, 30 ms up, from 70 / 40); tilting the wheel left / right is LB / RB (Settings'
  tab row, a shop's tabs).
- **Shops take the mouse like keys** (`menumouse.rs`): still no pointer there (a shop's items don't follow it), but
  the wheel moves up and down, the tilt moves between tabs, a left click is A on what's selected and a right click
  is B (the Pay 'n' Spray, the wardrobe, the gun store).
- **A key held into another key set waits to be let go** (`mnk.rs` `held_across`): when the key set changes (a shop
  or menu closing, the weapon wheel opening, a seat changing), a key held through it that means something else in the
  new set is ignored there until released. Esc held to leave the Pay 'n' Spray (Back) no longer opens the pause menu.
  A key that means the same in both (Tab opening the weapon wheel) carries on.
- **The weapon wheel's prompts name its own keys** (`prompts.rs` `WHEEL_LOOK`, `hook.rs`, `mnk.rs`): a third
  situation look beside the menus' and the shops' (`platform_hwwheel`, `larp_look.L20`), shown while the wheel's own
  key set is in use, so "next wheel" shows Shift and the item steps show the clicks that do them.
- **The map's side panel works by mouse** (`hotwire_map_hover.rs`, `menumouse.rs`): a click on the icon strip opens
  its list (right, as D, not A); a click on a list's row sends right too, and A a moment later unless a new list
  opened (a › row opens with right, any other row's action is A). Pointing at the other column moves the title's
  input there (back to the strip, or right into the list; at most two presses until an item answers), so the
  hover follows the mouse across columns. Presses are sent after the panel's lock is let go.
- **The map's wheel click is 2D view** (R3, as the map's prompt shows; VODKA made it X, add marker). X still adds a
  marker.
- **Space doesn't add a marker on the map** (`hotwire_controls.rs` `map_text`, `hotwire_mnk.rs`): the map has its
  own key set, the Menus keys without the On foot jump key on X, unless a Menus key is that key too.
- **Weapon wheel: Shift switches weapons / items, clicks go the way you click** (`hotwire_controls.rs`): the wheel's
  RB (`next_panel`, now "Weapons / items") defaults to Shift, so Shift isn't the wheel's A any more (E and Enter are);
  your cover key still works too. (0.8.3.28 put Shift on L3, the wrong button.) New `item_left` (LT, Mouse1) and `item_right` (RT, Mouse2) put left click on the
  wheel's left step and right click on its right one (on foot they were the other way round: shoot is RT).
- **Esc goes back in shops and the wardrobe too** (Shops & wardrobe back default `Esc`; GTA V Classic
  `Backspace, Esc`): it opened the pause menu over the shop.
- **Esc goes back in menus** (`hotwire_controls.rs`, Menus & map back default `Backspace, Esc`): Esc was Pause
  everywhere, so in the pause menu's map it closed the whole pause menu. Now, in the map from the pause menu, it
  goes back to the pause menu, and at the pause menu's top it goes back to the game. Existing key files keep their
  keys (the Controls page can add Esc to Back).
- **On VODKA 0.9.2** (was 0.8.1). VODKA's GitHub repository was taken down on 22 December 2026; it now lives at
  [git.gtahub.st/skuza/vodka](https://git.gtahub.st/skuza/vodka). Merged with Hotwire's changes kept:
  - Prompts: VODKA now picks the look from the last device, else what was connected at start (SDL pads too);
    Hotwire still looks for a PlayStation pad again each second until the first input (`run.rs`), and mouse
    movement still never counts as the first input (`gameinput.rs` `mouse_moved`). VODKA's own experiment for
    pictures already on screen (`LARP_PROMPTS_LIVE_SYMBOLS=1`, off by default) replaces Hotwire's live exports, which
    are removed. Menus and shops still show their own keys (`hook.rs`).
  - Native actions: VODKA's three new pilot slots (yaw left / right, fire) come first; the wheel's next-wheel slot
    is now 12 (`0x102c`). The pilot's keys come from the Flying key set (`mnk.rs` `pilot_native_actions`); a drone
    keeps VODKA's drone keys.
  - Frame generation still pauses in menus; the F9 counter still follows the overlay's simple size (VODKA's
    `set_size` now takes a size); the crash dump still follows VODKA's crash report; the map's list and the menu
    mouse keep Hotwire's clicks alongside VODKA's new click and touchpad handling; the key layer keeps the
    situations on VODKA's new slow walk (`Walk`, unbound) and gas ramp.
- **Menu and shop prompts name their own keys** (`prompts.rs` `MENU_LOOK` / `SHOP_LOOK`, `use_menu_keys` /
  `use_shop_keys`, `show_caps_in`; `hook.rs` `combined` draws both once; `mnk.rs` hands over the keys and switches
  each poll): two more key cap looks on every gameplay icon, drawn from the Menus & map and the Shops & wardrobe key
  sets, shown while a menu or a shop is up (E for select in a shop, not the On foot Shift).
- **Frame generation pauses in menus** (`dlssfg.rs` `hotwire_pause_for_menu`, called from `hotwire_menu_tick::tick`):
  while a menu or the map is up no frames are generated (they smeared menu transitions and the pointer); DLSS keeps
  its resources while off, so it resumes without a rebuild. `HOTWIRE_FG_IN_MENUS=1` keeps it on.
- **Pop-up tips show their button pictures again** (`prompts.rs`, live exports now off unless
  `HOTWIRE_LIVE_EXPORTS=1`): 0.8.3.13 exported each title icon name from an empty sprite of its live class so
  imported pictures would follow the device. The HUD's pop-up tips draw their icons inline in the text, where an
  icon's code never runs, so they drew nothing. The exports are back to the title's own sprites; a tip keeps the
  look its movie loaded with, so that first pick matters (next entry). (`Movie::with_live_exports` stays for a later
  frame-based fix.)
- **Mouse movement is never the first input** (`mouselook.rs`): the mouse crossing the window while the game started
  counted as keyboard/mouse use, so the HUD loaded key caps with a pad in hand. Until a key, click or pad press, the
  start-time pad check picks the look.
- **Shops & wardrobe keys** (`hotwire_controls.rs` `Section::Shops`, `hotwire_mnk.rs` `Bindings::shops`, `mnk.rs`,
  `menumouse.rs` `in_shop`): the title's `shop_menu` screen (gun and clothing stores, the wardrobe) gets its own
  section, like the weapon wheel's: the On foot keys still work, a key set here takes over. Defaults: E selects (A),
  A / D the tabs along the top (LB / RB), W / S the items (D-pad); Back stays the On foot reload key. A file from
  before gets these where they are free in the section, and is never rewritten.
- **E selects in menus by default** (`menus.confirm` = Enter, E). Existing files keep their own Menus keys.
- **Prompts at start follow the pad that's connected** (`apps/larp/src/run.rs`, the live pick before any input): the
  pad check ran once at install, before a PlayStation pad's HID reader had connected, so the HUD's movies (the pop-up
  tips among them) loaded with key caps and kept them all run. It now looks for a pad on each pick until the first
  input (cached for a second, as the PlayStation check walks the HID list).
- **Icon movie outline (diagnostics)** (`prompts/hook.rs` `keep`, `larp-formats` `Movie::hotwire_outline`): once a run,
  how the title's icon movie binds its icons (code, class and export tags), to fix prompts that keep the look they
  loaded with.
- **Updated to VODKA 0.8.1** (with 0.7.7 and 0.8.0; `git-subtree-split: da4549a`). Upstream: a faster build (PGO, fewer
  hitches when driving fast), less VRAM on 8 GB cards, settings profiles, per-stick sensitivity and curves, PNG Photo
  Mode, water and reflection fixes, a redesigned F9 overlay and mouse-friendly F10, a 120 FPS cap, AMD RDNA 4 fixes,
  streetlamp light and mirror fixes, DLSS 5 (openNR) with native frame generation on RTX 40/50, and a larger draw
  record pool (crash fix). Shader cache keys changed in 0.7.7: the first start re-translates once.
- Merge conflicts, both sides kept: `Target::StickSensitivity` / `StickCurve` beside Hotwire's `Target::Counter`
  (larp-game and larp-hle `settings.rs`); frame-rate caps 20, 30, 40, 45, 50, 60 and 120; the launcher-default reset
  in `mnk.rs` keeps Hotwire's key file; Hotwire's cursor first in `window_message`, then VODKA's F10 cursor.
- The small F9 counter rides VODKA's new overlay pass (`overlay/copy.rs` `Batch::counter`, `places.rs` `shown`): the
  back buffer is now a render target for the whole pass, so the counter's own copy-target barriers are gone.
  VODKA's `frame_lows` now returns a `Lows` struct; it is `pub(super)` so the counter reads its 1 % low.
- **FPS counter in the new F10 menu** (`settings/menu/catalog.rs` `HOTWIRE_COUNTER`): its own group on the Display tab,
  before VODKA's Overlays (which its tests reach by wrapping to the bottom) (place, size and background as sliders, colours as steps, detail as a switch).

## 0.7.3 (Hotwire 0.8.3)

- **Map clicks on the icon strip and side list go to the item** (`menumouse.rs` `WM_LBUTTONDOWN`, `mouselook.rs`
  `map_cam_returned` / `map_center_cursor_before`): the map's own cursor followed the mouse everywhere, so a click on
  the strip (the map controller's list 9: rows `0x63100a0` at 112 px steps from y=236) or the side list landed on the
  map under it and set a destination. Over those lists the click is now A at once (no pan), and the map's cursor lets
  go (`MAP_SET_CURSOR_ACTIVE` 0) instead of following, so the press reaches the focused item. Logged: "pointer on a map
  list item" (list and item) and "the map's cursor lets go". Between a list's items (the strip's icons sit 16 px
  apart) the pointer stays the list's (its box, padded 12 px), so the map's cursor no longer pops up in each gap.
- **Frame-rate cap 45 and 50** (`larp-game` `settings.rs` `frame_rate` choices): the launcher's Game settings and F10
  offer 20, 30, 40, 45, 50 and 60. The pacer takes any whole rate (`larp-gpu` `frame.rs`).
- **Fixed-list hover** (`hotwire_menu_tick.rs` `static_row_at`, from `walk_focus`'s list branch): the pause menu is one
  list node (count 6 at +0x1a8) whose widget (`0x631ad00`) holds its rows (`0x6310470`, each with the row highlight
  `0x61a0f90`, 960x128 at 144 px steps); `FWUI_DYN_LIST_WIDGET` says it isn't a dynamic list, so `hovered_list_item`
  found nothing. The row under the pointer is now taken by position among the shown highlighted rows and focused
  the way VODKA focuses a list item (+0x180 wanted, `FWUI_CTRL_PROCESS_FOCUS`); the trace says whether it was taken.
- **One hover walk a frame over every layer on screen** (`hotwire_menu_tick.rs` `tick` / `hover`): on the map two
  managers' layers are up together (the map and its side list); walking each in turn made the side-list result flip
  between "list item" and "nothing" every frame (0.8.2.17), so the pointer and the map's cursor fought and clicks set
  waypoints. Their screens now go to the walk as one list, as the title's own loop sees a stack. The probe's 120-line
  log budget no longer stops the hover once spent.
- **Menu hover cost** (`hotwire_menu_tick.rs` `readable`, `Regions`, `image_size`, `note_cost`): every read was
  checked with its own `VirtualQuery` (and `widget_ok` re-read the PE header each time), so hovering dropped menus
  to about 11 FPS (93 ms frames, 0.8.2.18). Regions Windows has confirmed are now kept for the rest of the frame on
  that thread (memory can be freed between frames), the image size is read once, and `hotwire: menu tick cost`
  logs the slowest tick every 5 seconds while menus are up.
- **The wheel's "next wheel" (weapons/items) from keys** (`native_actions.rs` `SLOT_WHEEL_SWITCH_HUD`,
  `HASH_HUD_QUICK_SELECT_NEXT_WHEEL` `0x7bf44e8b`; `mnk.rs` `wheel_rb_held`): with keys in use the title takes the
  wheel's RB from its keyboard device, not the pad, so the RB our keys sent was ignored (a controller's worked). The
  control's hash sits beside `INPUT_HUD_QUICK_SELECT_NEXT_ITEM`/`PREV_ITEM` in the title's control list (`0x6191e5c`).
  It is now patched like those two and fed while the wheel is open and a key sends RB (cover, `Ctrl` by default, or the
  Weapon wheel tab's Next panel). Needs `NativeActions = 1`.
- **Menu probe (read-only)** (`hotwire_menu_tick.rs`, installed from `mouselook.rs`, ticked from `native_actions.rs`
  `input_update`): VODKA's hover walk sat on `UI_SCREENS_LOOP` (`0x22bf310`), which only runs when the screen stack
  changes (its one caller, `0x583fe00`, is reached from the stack manager's UI message handler `0x583f9b0`); on this
  game it has never run (`focus_hook=0`). 0.8.2.8 gave the walk the manager's top layer every frame and crashed on the
  pause menu inside `FWUI_IS_FOCUSABLE_1` (`0x232f250`) on a scrambled pointer. Now the manager (vtable `0x619e180`,
  caught in that handler) is only read: each new top layer (stack count +0x5c, layers +0x60, top last; layer count
  +0x2c, screens +0x30; entry: object +0, kind +8) is logged as `hotwire: menu probe`, every read checked with
  `VirtualQuery`, nothing of the title's called. `HOTWIRE_MENU_HOVER=0` turns it off.
  Probe v2 adds each new top screen's focus tree (node class, children at +0x60 / count +0x68, list flag +0x1a8,
  input flag, widget and its class and visibility), the controller's focus block +0x160..+0x1b0 each time it changes
  (at most every 300 ms), and the input-update and UI-message thread ids.
- **Menu hover rebuilt (experimental)** (`mouselook.rs` `walk_focus` / `hovered_list_item`, `hotwire_menu_tick.rs`
  `hover`, `node_ok`, `widget_ok`, `widget_readable`): the 0.8.2.8 crash was VODKA's walk asking
  `FWUI_IS_FOCUSABLE_1` / `_2` about the child focus node; the title asks it about the child's widget (holder +0x30
  through `0x14530dc70`: call sites `0x232edcd`, `0x2330b1b`, `0x2a281fd`), and the node's +0x78 is not that widget's
  context table. Now the widget is asked, every node, widget and list row the walk reads is checked readable first,
  and the walk runs every frame from the input update only when that is the thread the screen stack's message handler
  runs on; otherwise it logs `standing down` and leaves the menus alone. That test proved meaningless (0.8.2.15's
  log: the input update and the UI messages both run on a pool of worker threads that changes every frame), so the
  walk now runs every frame from the input update. The pause menu and the map's side list are each one list node
  with no child nodes (`list` 6 and 9); their rows are the node widget's child widgets. The probe now dumps those
  widgets (class, visibility, `FWUI_DYN_LIST_WIDGET`, box) and the walk's list branch is traced.
- **Weapon wheel keys** (`hotwire_controls.rs` `Section::Wheel`, `hotwire_mnk.rs` `Bindings::wheel`, one line in
  `mnk.rs`): a new `[Weapon wheel]` section of `hotwire-controls.ini`, used while the wheel is open on foot (every
  panel: weapons, outfits, masks). Like Menus, the On foot keys keep working and a key set here takes over. Defaults:
  `select = E` (the wheel's A: applies the highlighted outfit or item; Shift still works), `use_item` (the wheel's
  L3, Ctrl still works) and the rest unbound (next panel, the wheel's A/B/X/Y and D-pad). A file from before this
  section gets `E` for it even though Everywhere uses E for Interact, and the file isn't rewritten. The prompts still
  show the On foot key. `hotwire: weapon wheel keys on=…` is logged as the wheel's keys take over and hand back.
  `hotwire: weapon wheel sends buttons=…` logs the controller buttons the title gets while the wheel is open, as
  they change (E pressing A did not apply an outfit in 0.8.2.9).
- Hover diagnostics: `hotwire: screen changed` now carries `focus_hook`, how many times the menus' focus hook has run,
  so a screen where it never runs (the pause menu shows as `sys_pause`) shows at a glance.
- **Updated to VODKA 0.7.6** (`git-subtree-split: 0f331e0`). Upstream: fast-driving freeze and texture pop-in fix,
  non-blocking logging and lower CPU submit overhead, the 8 GB VRAM spill with Ray Reconstruction fixed, NVIDIA
  DXCache freezes warmed away, split-lighting striping and banding fixed, sun-tile guard on every GPU, SMT and hybrid
  CPU audio kept off E-cores, HDR peak / black level / brightness / HUD brightness settings, Perf Alerts (F11) with a
  live Limiter readout, and HUD scaling at high ASLR addresses. No shader rebuild.
- Merge conflicts, both sides kept: `Target::PerfAlerts` beside Hotwire's `Target::Counter` (larp-game and larp-hle
  `settings.rs`, with both sides' tests), and VODKA's reworked panel loop in `overlay.rs` with Hotwire's F9 counter
  drawn after it.
- Launcher: the HDR sliders show under Display & HUD and Perf Alerts under FPS Counter, from the engine's settings
  table; `LARP_HDR_PAPER_WHITE` is cleared before launch like the other settings variables.
- **No mouse in shops** (`menumouse.rs` `MOUSE_OFF_SCREENS`, `hotwire_cursor.rs` `wanted`): on the `shop_menu`
  screen (the gun store and the other shops) the mouse does nothing and its pointer is hidden. Shop items don't
  follow the pointer, so a click pressed whatever was selected, or Back if the pointer was over the back area. Keys
  and the controller work as before, so the prompts' keys (Shift, R, Space) are the ones that work. Hover-to-select,
  clicks and drag-to-inspect for shops are planned instead.
- **Menu hover diagnostics** (`hotwire_hover_diag.rs`, traced from `mouselook.rs` `ui_screens_before` and
  `walk_focus`, watched from `hotwire_cursor.rs`): hover-to-select doesn't follow the pointer on the pause menu yet.
  When the pointer moves on a menu, a `hotwire: menu hover` line (at most one a second, 80 a session) says which
  screens took input, the point, how many focusable items and bounds were found, and whether an item was focused and
  taken. If the title's menu focus hook never runs on a screen, that is logged once instead.

## 0.7.2

- **Updated to VODKA 0.7.5** (with 0.7.4; `git-subtree-split: 926b76c`). Upstream: CPU, streaming, ray-tracing and
  audio speed-ups with no shader rebuild, the missing falling-rain fix and an opt-in Rain Fix, Reflex 2 Frame Warp
  upgrades (now a normal setting with a reach option), keyboard and mouse fixes (safe drilling versus the gym),
  fullscreen recovery, a View + Menu chord for F10, and RAM telemetry.
- Merge conflicts, both sides kept: `Target::RainFix` beside Hotwire's `Target::Counter` (larp-game `settings.rs`,
  larp-hle `settings.rs`), and `TriggerContext` beside Hotwire's key-set modules (`mnk.rs`).
- Launcher: the Frame Warp download (`nvngx_latewarp.dll`, VODKA's pinned SHA-256) is on Mods & DLLs.

## 0.7.1

- **Crash dumps** (`larp-loader/src/hotwire_dump.rs`, one call in `crash.rs` `report_unhandled`, and the
  `Win32_Security` / `Win32_Storage_FileSystem` features in larp-loader's `Cargo.toml`): an unhandled exception writes
  a minidump (thread stacks and registers, modules; no heap) to `dumps\hotwire-<time>-<pid>.dmp` beside
  `crashes.log`, keeps the newest five and logs `hotwire: crash dump written to …`. None for a stack overflow.
  `HOTWIRE_NO_DUMP=1` turns it off. The launcher puts the dump in its crash report.

## 0.7.0

- **Updated to VODKA 0.7.3** (with 0.7.2; `git-subtree-split: 8ae22b0`). Upstream: shaders bound straight through
  the root signature (+8–15% GPU-bound FPS in VODKA's prologue tests), shared constant buffers (less VRAM),
  ray-tracing lifetime and barrier fixes, the RTX 40 dark 16×16 tile hotfix, faster texture streaming and BCPack
  decompression, better CPU scheduling on 6–8 core CPUs, SMT audio fixes, and opt-in DLSS 5 Neural Rendering
  (RTX 50 signed runtime; RTX 20/30/40 through a pinned openNR loader).
- Merge conflicts in `mnk.rs`, resolved keeping both sides:
  - `parse_bindings`: Hotwire files still go to `hotwire::parse`; VODKA's new rule (old custom bindings.ini files
    read literally unless `AutoPadLayout` is set) applies to plain VODKA files. Hotwire writes `AutoPadLayout`
    explicitly in every key set (default 1, the launcher switch), so its behaviour is unchanged.
  - VODKA's held-key layout routing (`HeldLayout::select`) and its foot/driving caps use the situation set (`sb`).
  - `save_edit` keeps the Hotwire guard; `decode_bindings` now returns three values (also in `hotwire_mnk.rs`).
- `tools/package-engine.ps1` ships VODKA 0.7.2's binding sidecars (`.cbvs .srvs .tsrvs .tuavs`) beside the
  replacement shaders and checks each is identical to its source. Without them the four faster shaders fall back
  to translation.

## 0.6.0

- **Updated to VODKA 0.7.1** (`git-subtree-split: 0585b40`). Upstream: particle/smoke blinking fix, texture and
  streaming stability, audio fixes, shader preparation fixes, opt-in Frame Warp, Radeon and Linux work, and keyboard
  and mouse fixes (R and Ctrl kept apart, radial wheel keys, missed button-ups, quick map clicks, focus loss).
- Merge conflicts, resolved keeping both sides:
  - `mnk.rs`: VODKA's `driving_buttons` (no lean on the radial wheel) with Hotwire's lean keys (`lean_key(b, vk)`,
    also in VODKA's new boat-literal line); VODKA's new aircraft key caps and `on_foot_layout` use the situation set
    (`sb`) for driving and flying caps.
  - `menumouse.rs`: VODKA's `poll_buttons` (a map click goes by message order, so a fast click is not lost) now also
    covers Hotwire's right drag on the map; `map_move_buttons` ends a right drag whose release was missed.
- **Your key file stays yours**: VODKA's new F10 "automatic on-foot layout" switch, and the icons switch, write
  through Hotwire's settings writer (`hotwire_controls::set_setting`, the settings part, comments kept), never a
  generic line at the end of the file. `AutoPadLayout` is a Hotwire setting (default 1, VODKA's default); the
  launcher's Controls page has the switch.
- On foot "Take cover" is now "Take cover / next wheel panel" (same action id `cover`, keys unchanged).

## 0.5.3

- Diagnostics for pop-up tips that keep keyboard glyphs on a controller: every picture-like class name the title looks
  up is logged once ("prompts: the title looks up a picture class", with whether it was swapped for a live icon), and
  each icon movie load is logged ("prompts: icon movie load"). VODKA file touched: `larp-game/src/prompts/hook.rs`.

## 0.5.2

- **Launcher changes apply while the game runs** (`settings/hotwire_watch.rs`, new, child of `settings`): settings.ini
  is checked every 0.4 s; each option whose value changed is given to the title as F10 gives it (at once, at its
  frame reset, or at the next start, as the option allows). Logged as "settings  launcher: key old -> new, when".
  The engine's own F10 saves are no-ops there. Launch options and options a variable fixes stay as started.
- Map turning faster: 2.5 px of right drag per poll is full stick (was 6).
- VODKA files touched: `settings.rs` (module line, starts the watcher in `load`), `menumouse.rs` (`turn_stick`).

## 0.5.1

- **Right-drag turns the map** (the game turns it with the right stick when zoomed in). 0.4.1's drag never reached
  the game: `mnk::eval_pad` took the map mouse's buttons and triggers but not its right stick; now it does (after
  keyboard look keys). The drag's stick holds 40 ms between mouse messages so turning is smooth; a right click without
  a drag is still Back (on release on the map).
- VODKA files touched: `mnk.rs` (`eval_pad` right stick), `menumouse.rs` (right drag back).

## 0.5.0

- **Map side list by mouse**: the item under the mouse is selected (VODKA's pause-menu hover, now also on the map's
  side list and category column: `hotwire_map_hover::select`), a click is A, the wheel scrolls the list instead of
  zooming. Places come from the game's own widgets, so text size and each category's layout don't matter.
- **W/A/S/D in Menus & map press the D-pad** (`up`/`down`/`left`/`right` now `DpadUp`...): they move through menus and
  the map's side list and no longer slide the map; the mouse moves the map.
- The View-button action is labelled "Map" (it opens the map in GTA VI).
- (Right-drag on the map was taken out here and put back in 0.5.1.)
- VODKA files touched: `menumouse.rs` (wheel over the side list; right-drag reverted).

## 0.4.2

- Menus & map keys are exactly the On foot keys (with their Everywhere keys, as on foot) plus the Menus keys; an
  Everywhere key the On foot keys take over (e.g. C for crouch while look behind is C) no longer also presses its
  Everywhere button in menus (0.4.1 pressed both).

## 0.4.1

- **Prompts tell the truth on the map and in menus.** The title's key-cap pictures are made once, one key per
  controller button, from the on-foot keys, so the map showed on-foot keys (Shift, R...) while the Menus keys were
  active. Now: the Menus & map keys fall back to the On foot keys (with their Everywhere keys) wherever a Menus key
  doesn't take the same key, and each prompt names an On foot key that does the same in menus (the mouse counted as
  menus use it: left A, right B, side buttons the shoulders), else the On foot one (gameplay wins), else a Menus-only
  key (`hotwire_mnk::prompt_keys`). New files' Menus defaults no longer take On foot keys (confirm Enter; tabs left to
  the weapon wheel and cover keys).
- **Map: right-drag turns it** (the right stick, from the drag's motion each poll; `menumouse`), a right click
  without a drag is still Back (now on release on the map).
- The title's screen is logged when it changes ("hotwire: screen changed", e.g. gameplay, pause_menu, shop_menu, map).
- VODKA files touched: `mnk.rs` (`bound_keys`), `menumouse.rs` (right drag on the map, `turn_stick`, a test).

## 0.4.0

- **Native PC mouse cursor** (`modules/gameinput/hotwire_cursor.rs`, new): no cursor in gameplay, applied the
  moment a menu or the map closes (VODKA waited for the next mouse movement, so the arrow lingered); on the map only
  the game's own map cursor (VODKA also showed the Windows arrow over it), with a pointer only over the map's side
  list; Hotwire's own pointer in the game's menus (`hotwire_cursor_art.rs`: white arrow, ring in the in-game menu
  colour from `LARP_OVERLAY_THEME`, sized from Windows' cursor size); hidden while the controller is in use, back on
  mouse movement or a key. Coming out of gameplay the hidden cursor goes to the middle, where the map's cursor starts,
  so it doesn't jump; between the map and a menu it stays put. F10, F6 and builds without the look hook keep VODKA's
  cursor; `HOTWIRE_SYSTEM_CURSOR=1` turns it all off.
- Map side list detection (`src/hotwire_map_hover.rs`, new, child of `mouselook`): VODKA's menu hover walk, look
  only (never moves a selection); a list item or a small focusable widget under the mouse counts. Logged when it
  changes ("hotwire cursor: mouse over the map's side list").
- VODKA files touched: `mnk.rs` (module line, 3 lines at the top of `window_message`, 1 call in `sample`),
  `mouselook.rs` (module + re-export, `ui_screens_before` routes the map to the side-list check),
  `menumouse.rs` (`place_quietly`).

## 0.3.1

- Your keys are never changed by an update: an action added later only gets its default keys where they're free
  (never a key you already use in that situation or everywhere), and the file is never rewritten for it. Action
  names are locked by a test (renaming one would drop players' keys).
- The mouse is the right stick: the keyboard right-stick keys (I/J/K/L) and the mouse-as-stick hold (Alt) are
  unbound by default (still there for anyone who wants them). The engine already switches the mouse to stick mode
  by itself in hotwiring, lockpicking, fishing and the wheels.

## 0.3.0

- **Separate keys for each situation** (keyboard & mouse port, step 1): Hotwire's own key file
  `hotwire-controls.ini` with `[On foot]`, `[Driving]`, `[Flying]`, `[Menus & map]` and `[Everywhere]` sections,
  every action named for what it does (`walk_forward` and `gas` are separate binds). Defaults: LarpCity's Classic
  PC feel (Shift sprint, Ctrl crouch, Tab weapon wheel; LarpCity's flight keys; G horn). An Everywhere key steps
  aside where a situation uses the same key. The launcher points `LARP_MNK_BINDINGS` at it; a VODKA
  `bindings.ini` still works exactly as before.
- How: no second input system. Each section becomes a complete VODKA bindings text, read by VODKA's own decoder;
  `mnk::sample` presses the set for the seat (driver / boat -> Driving, pilot -> Flying, menus or map up -> Menus,
  else On foot), and the game's native PC actions (headlights, quick throw, shoulder, dive) work only in their own
  situation. New files `larp-hle/src/modules/gameinput/hotwire_controls.rs` (the action table, std only; the
  launcher compiles it too) and `hotwire_mnk.rs` (child of `mnk`).
- Lean keys are bindable (`LeanForward` / `LeanBack`, VODKA's Shift / Ctrl by default). Key names F13-F24 (what
  G Hub gives extra mouse buttons) and NumAdd / NumSubtract / NumMultiply / NumDivide / NumDecimal.
- VODKA files touched: `mnk.rs` (module line, 2 `Bindings` fields, Lean parse, `lean_key` takes the bindings,
  routing in `parse_bindings`, default file by name, `sample` uses the situation's set in 3 spots, prompts' driving
  keys, pilot actions, F10 rebind/reset/display, key names), `native_actions.rs` (1 call).

## 0.2.1

- FPS counter laid out as `FPS 30 | FG 120 | ms 33.3 | 1% 29` (label, then number; `|` dividers; FG only with frame
  generation, ms and 1% with `counter_detail`). Numbers, labels and dividers each have their own colour:
  `counter_text`, `counter_labels` (new), `counter_dividers` (new), from one list of 12 colours. Settings renamed
  "FPS counter ..." in F10 -> Picture and the launcher.

## 0.2.0

- **Small F9 counter** (LarpCity's): F9 now goes Off -> small counter -> full panel -> Off. One line (FPS, with frame
  generation the rate shown, then frame time and 1% low), painted with Windows' fonts and blended over the picture
  with a see-through background. Ported from LarpCity (`overlay/painted*`, the overlay's blend pass) into new files
  `crates/larp-gpu/src/overlay/hotwire_counter.rs` + `hotwire_counter/{canvas,small,blend}.rs`.
- Hotwire's own settings for it (F10 -> Picture, settings.ini, the launcher): `counter_x`, `counter_y` (anywhere on
  the screen, 0-100%), `counter_opacity`, `counter_background`, `counter_text`, `counter_size`, `counter_detail`.
- VODKA files touched: `larp-gpu/src/overlay.rs` (module, `shown()`, `record()`: 3 lines), `overlay/perf.rs` (route
  the simple size to the counter: 3 spots), `larp-gpu/Cargo.toml` (`Win32_Graphics_Gdi`), `larp-game/src/settings.rs`
  (`Target::Counter`, `Counter`, 7 table rows, choices, a test), `larp-hle/src/settings.rs` (apply + 4 match arms).

## 0.1.0

- Imported VODKA 0.7.0 unchanged. Shipped as `hotwire-core.exe` (renamed when packaged; the engine finds its
  files and its NVIDIA driver profile from its own path, so the name is safe to change).
