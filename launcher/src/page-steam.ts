/* ============================================================================
 * Steam: add Hotwire to the Steam library as a non-Steam game (steam.rs).
 * ============================================================================ */
import { invoke } from '@tauri-apps/api/core'
import wideArt from './assets/steam-wide.jpg'
import { S, confirmDialog, esc, notice, on, redraw, row } from './core'
import type { SteamStart, SteamStatus } from './types'

let st: SteamStatus | null = null
let busy = false
/** The start choice before Hotwire is in Steam (sent with Add). */
let start: SteamStart = 'launcher'

export async function loadSteam(): Promise<void> {
  try {
    st = await invoke<SteamStatus>('steam_status')
    start = st.start
  } catch {
    st = null
  }
  if (S.page === 'play') redraw()
}

function chip(): string {
  if (!st?.added) return '<span class="chip"><span class="dot"></span>Not in Steam</span>'
  if (st.targetMissing) return '<span class="chip bad"><span class="dot bad"></span>Points at a missing copy</span>'
  if (!st.pointsHere) return '<span class="chip ok"><span class="dot ok"></span>In Steam · opens your newest Hotwire</span>'
  return '<span class="chip ok"><span class="dot ok"></span>In your Steam library</span>'
}

export function renderSteamSection(): string {
  const head = '<div class="section-h">Steam</div>'
  if (!st) return `${head}<div class="card empty">Checking for Steam…</div>`
  if (!st.found) {
    return `${head}<div class="card empty">Steam isn't on this PC, or no one has signed in to it yet. Sign in to Steam once and this fills in.</div>`
  }
  const seg = `<div class="seg">${([['launcher', 'Open the launcher'], ['game', 'Start the game']] as const)
    .map(([v, n]) => `<button data-seg="steamstart" data-value="${v}" aria-pressed="${start === v}"${busy ? ' disabled' : ''}>${n}</button>`).join('')}</div>`
  const where = st.account ? ` (${esc(st.account)})` : ''
  const action = !st.added
    ? `<button class="btn primary" data-action="steam-add"${busy ? ' disabled' : ''}>${busy ? 'Adding…' : 'Add to Steam'}</button>`
    : st.targetMissing || !st.pointsHere
      ? `<button class="btn primary" data-action="steam-add"${busy ? ' disabled' : ''}>${busy ? 'Updating…' : 'Point Steam at this copy'}</button>`
      : `<button class="btn" data-action="steam-add"${busy ? ' disabled' : ''} data-tip="Writes the entry and any missing artwork again. Art you set in Steam stays.">${busy ? 'Updating…' : 'Refresh Steam entry'}</button>`
  const remove = st.added ? `<button class="btn ghost" data-action="steam-remove"${busy ? ' disabled' : ''}>Remove from Steam</button>` : ''
  const note = st.added && st.targetMissing
    ? `<div class="small" style="margin-top:8px">Steam's entry points at <b>${esc(st.target ?? '')}</b>, which isn't there any more. Point it here so Steam can start Hotwire.</div>`
    : st.added && !st.pointsHere && st.target
      ? `<div class="small" style="margin-top:8px">Steam's entry is at <b>${esc(st.target)}</b>. That copy hands off to the newest Hotwire you've opened, so this one runs. You can point Steam straight here too.</div>`
      : ''
  return `${head}
    <div class="card steam-card">
      <img class="steam-art" src="${wideArt}" alt="Hotwire's Steam artwork">
      <div style="flex:1;min-width:0">
        <b>Play from your Steam library</b>
        <div class="small" style="margin:4px 0 10px">Adds Hotwire to Steam${where} as a non-Steam game with its own artwork. Then it's in your library on this PC, and on a Steam Deck or any device you stream to from it with Steam Remote Play. Updates you get through Hotwire carry over: Steam always starts the newest copy.</div>
        <div class="hstack">${chip()}</div>
        ${note}
        <div class="hstack" style="margin-top:12px">${action}${remove}</div>
      </div>
    </div>
    ${row('When Steam starts Hotwire', 'Start the game: plays right away with the settings saved here, and closes when you quit the game, which suits a Steam Deck or the couch. If the game can\'t start, the launcher opens and says why. Changing this doesn\'t need Steam to restart.', seg)}`
}

const CLOSE_NOTE = 'Steam reads its library only when it starts, so Hotwire closes Steam for a moment, writes the entry and opens Steam again. Anything running through Steam closes too.'

on.seg.steamstart = async (_t, value) => {
  start = value as SteamStart
  if (st?.added) {
    try {
      await invoke('steam_set_start', { start })
      st.start = start
      notice(start === 'game' ? 'Steam now starts the game with your saved settings.' : 'Steam now opens the launcher.')
    } catch (error) {
      notice(error, true)
    }
  }
  redraw()
}

on.action['steam-add'] = async () => {
  if (!st || busy) return
  if (st.running && !(await confirmDialog(st.added ? 'Update Hotwire in Steam' : 'Add Hotwire to Steam', CLOSE_NOTE, 'Close Steam and continue'))) return
  busy = true
  redraw()
  try {
    const was = st.added
    st = await invoke<SteamStatus>('steam_add', { start })
    notice(was ? 'Steam entry updated.' : 'Hotwire is in your Steam library. Look for it under Non-Steam games.')
  } catch (error) {
    notice(error, true)
    await loadSteam()
  }
  busy = false
  redraw()
}

on.action['steam-remove'] = async () => {
  if (!st || busy) return
  if (!(await confirmDialog('Remove Hotwire from Steam', `Takes Hotwire and its artwork out of your Steam library. Hotwire itself stays.${st.running ? ' ' + CLOSE_NOTE : ''}`, st.running ? 'Close Steam and remove' : 'Remove'))) return
  busy = true
  redraw()
  try {
    st = await invoke<SteamStatus>('steam_remove')
    notice('Hotwire is out of your Steam library.')
  } catch (error) {
    notice(error, true)
    await loadSteam()
  }
  busy = false
  redraw()
}
