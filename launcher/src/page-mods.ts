/* Hotwire: Kerosene one-click install, installed mods and files you pick (part of the Mods page).
 * The mod browser and packs are in page-modstore.ts. */
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import { S, confirmDialog, engine, esc, icons, notice, on, redraw, row, toggle, ENGINE_INFO } from './core'
import { fetchHelpers, installed, refreshInstalled, renderInstalled } from './page-modstore'
import type { KeroseneRelease, ModImport, ModsStatus } from './types'

let status: ModsStatus | undefined
let latest: KeroseneRelease | undefined
let latestError = ''
let latestAsked = false
let busy = ''
let dragOver = false

const FOREIGN = "Another mod's xinput1_4.dll"

export function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

function versionKey(v: string): number[] | null {
  const m = /^v?(\d+)\.(\d+)\.(\d+)(?:-([A-Za-z]+)(\d*))?$/.exec(v)
  if (!m) return null
  const word = (m[4] ?? '').toLowerCase()
  const rank = !m[4] ? 9 : word === 'alpha' ? 1 : word === 'beta' ? 2 : word === 'rc' ? 3 : 0
  return [+m[1], +m[2], +m[3], rank, m[5] ? +m[5] : 0]
}

function newer(a: string, b: string): boolean {
  const ka = versionKey(a)
  const kb = versionKey(b)
  if (!ka || !kb) return false
  for (let i = 0; i < ka.length; i++) if (ka[i] !== kb[i]) return ka[i] > kb[i]
  return false
}

export function size(bytes: number): string {
  return bytes >= 1048576 ? `${(bytes / 1048576).toFixed(1)} MB` : `${Math.max(1, Math.round(bytes / 1024))} KB`
}

export async function refreshMods(checkLatest = false): Promise<void> {
  if (!S.config.paths.larpExe) return
  try {
    status = await invoke<ModsStatus>('mods_status', { config: S.config })
  } catch (error) {
    status = undefined
    notice(`Could not read the mods folder: ${errorText(error)}`, true)
  }
  await refreshInstalled()
  if (S.page === 'mods') redraw()
  if (checkLatest || !latestAsked) void findLatest()
}

async function findLatest(): Promise<void> {
  latestAsked = true
  latestError = ''
  try {
    latest = await invoke<KeroseneRelease>('kerosene_latest')
  } catch (error) {
    latest = undefined
    latestError = errorText(error)
  }
  if (S.page === 'mods') redraw()
}

/** Forget what was read (engine switched). */
export function forgetMods(): void {
  status = undefined
}

/** Runs an install-type call; asks before replacing another mod's loader. */
async function withLoaderCheck<T>(call: (replace: boolean) => Promise<T>): Promise<T | undefined> {
  try {
    return await call(false)
  } catch (error) {
    const text = errorText(error)
    if (!text.includes(FOREIGN)) throw error
    const ok = await confirmDialog(
      'Replace the other loader?',
      `There's already an xinput1_4.dll next to ${ENGINE_INFO[engine()].exe} that isn't Kerosene's. It probably belongs to another mod. Replace it with Kerosene's loader? The old one is moved into the Kerosene-backup folder, so you can put it back.`,
      'Replace it',
    )
    if (!ok) return undefined
    return await call(true)
  }
}

/** Whether something is being installed, or the game is running: nothing can change now. */
export function modsLocked(): boolean {
  return !!busy || !!S.process?.active
}
export const keroseneInstalled = (): boolean => !!status?.kerosene

/** What's happening now, for every tab of the page. */
export function renderModsBusy(): string {
  const prog = S.runtimeProgress?.id === 'kerosene' ? S.runtimeProgress : undefined
  return `${busy
    ? `<div class="small mods-busy" role="status">${esc(prog ? `${prog.message}${prog.total ? ` · ${Math.round((prog.bytes / prog.total) * 100)}%` : prog.bytes ? ` · ${size(prog.bytes)}` : ''}` : busy)}</div>`
    : ''}${S.process?.active ? '<div class="small warn-text">Close the game to install, update or remove mods.</div>' : ''}`
}

export async function run(label: string, job: () => Promise<void>): Promise<void> {
  if (busy) return
  busy = label
  S.runtimeProgress = undefined
  redraw()
  try {
    await job()
  } catch (error) {
    notice(error, true)
  }
  busy = ''
  S.runtimeProgress = undefined
  await refreshMods()
}

export async function importFiles(files: string[]): Promise<void> {
  const picked = files.filter(f => /\.(asi|zip|dll|luau|7z|rar)$/i.test(f))
  if (!picked.length) {
    notice('Hotwire installs .zip, .asi, .dll and .luau mods.', true)
    return
  }
  const inside = files.length === 1 ? 'this file' : 'these files'
  if (!(await confirmDialog('Add mods from your own files?', `Mods run with full access to your PC, and nobody has checked ${inside} for you. Only add mods from people you trust.`, 'Add'))) return
  let missing: string[] = []
  await run('Adding mods...', async () => {
    const done = await withLoaderCheck(replace => invoke<ModImport>('mods_import', { config: S.config, files: picked, replaceLoader: replace }))
    if (!done) return
    missing = done.missing
    const left = done.programs.length ? ` Left out, because Hotwire doesn't install programs: ${done.programs.join(', ')}.` : ''
    if (done.added.length) notice(`Added ${done.added.join(', ')}.${left}`)
  })
  if (missing.length) await fetchHelpers(missing)
}

/* ---------------------------------------------------------------- render */

export function renderModsSection(): string {
  const st = status
  const dis = busy || S.process?.active ? ' disabled' : ''

  // ---- Kerosene card
  let chip: string
  let desc: string
  let buttons: string
  const have = st?.kerosene
  const update = have && latest && (have === 'unknown' || newer(latest.version, have))
  if (!st) {
    chip = '<span class="chip">Checking...</span>'
    desc = 'Free story-mode mod menu by ACDevkit: spawner, outfits, teleports, freecam and more.'
    buttons = ''
  } else if (!have) {
    chip = '<span class="chip warn">Not installed</span>'
    desc = latest
      ? `Free story-mode mod menu by ACDevkit. One click downloads version ${latest.version} from its official GitHub page, checks it against Kerosene's published checksum and puts the files where ${ENGINE_INFO[engine()].name} loads them.`
      : 'Free story-mode mod menu by ACDevkit. One click downloads the newest version from its official GitHub page, checks it and puts the files in the right place.'
    buttons = `<button class="btn sm primary" data-action="ks-install" data-tip="Download and install the newest Kerosene"${dis}>${icons.download} Install</button>`
  } else {
    chip = update
      ? `<span class="chip warn" data-tip="You have ${esc(have)}">${esc(latest!.version)} available</span>`
      : `<span class="chip ok">Installed ${esc(have)}</span>`
    desc = (update ? `You have ${have}. ` : '') + (st.keroseneOn
      ? 'Open it in game with F4. On a controller: RB + D-pad left (PlayStation: R1 + left). Your Kerosene settings, outfits and bookmarks are kept when you update.'
      : 'Switched off: the game starts without the mod menu. Switch it on to use it again.')
    buttons = update
      ? `<button class="btn sm primary" data-action="ks-install" data-tip="Download and install ${esc(latest!.version)}"${dis}>${icons.download} Update</button>`
      : `<button class="btn sm" data-action="ks-check" data-tip="Look for a newer Kerosene"${dis}>${icons.refresh} Check for updates</button>`
    buttons = toggle('mod-on:Kerosene.asi', st.keroseneOn, `data-tip="Switch the mod menu on or off"${dis}`) + buttons
    buttons += `<button class="btn sm ghost" data-action="ks-uninstall" data-tip="Moves Kerosene into the Kerosene-backup folder; add-ons stay"${dis}>${icons.x} Uninstall</button>`
  }
  const latestNote = latestError && !latest ? `<div class="small">Couldn't check for the newest Kerosene right now. You can still install from a zip you downloaded.</div>` : ''
  const foreign = st?.foreignLoader
    ? `<div class="small warn-text">There's another mod's xinput1_4.dll next to the engine. Installing Kerosene asks before replacing it.</div>`
    : ''

  // ---- add-ons
  const addons = st?.addons ?? []
  const list = addons.length
    ? addons
        .map(a =>
          row(
            a.name.replace(/\.asi$/i, ''),
            `${a.name} · ${size(a.bytes)}${a.enabled ? '' : ' · switched off'}`,
            `${toggle(`mod-on:${a.name}`, a.enabled, `data-tip="Switch this add-on on or off"${dis}`)}<button class="icon-btn" data-action="mod-remove" data-name="${esc(a.name)}" data-tip="Remove (moved to Kerosene-backup)"${dis}>${icons.x}</button>`,
          ),
        )
        .join('')
    : installed().length ? '' : '<div class="card empty"><strong>No mods yet</strong>Find some under Browse or Packs, or drop files above.</div>'

  // ---- every mod at once
  const master = st && (st.loader || st.viceHook || addons.length || installed().length)
    ? row(
        'Mods',
        st.modsOn
          ? 'Mods load when the game starts. Switch off to play without any of them; nothing is removed.'
          : 'Switched off: the game starts without any mods. Nothing was removed; switch on to load them again.',
        toggle('mods-all', st.modsOn, `data-tip="Switch every mod on or off at once"${dis}`),
      )
    : ''

  return `
    ${master ? `<div class="section-h">All mods</div>${master}` : ''}
    <div class="section-h">Kerosene mod menu</div>
    ${row('Kerosene', desc, `${chip}${buttons}`)}
    ${renderModsBusy()}${foreign}${latestNote}
    <div class="hstack" style="margin-top:8px">
      <button class="btn sm ghost" data-action="ks-zip" data-tip="Install Kerosene from a Kerosene-…-larp.zip you already downloaded"${dis}>${icons.folder} Install from a zip...</button>
      <button class="btn sm ghost" data-action="open-folder" data-which="mods" data-tip="Open the mods folder in Explorer">${icons.folder} Open mods folder</button>
      <button class="btn sm ghost" data-action="link" data-link="credit-kerosene" data-tip="Kerosene's website">kerosene.gg</button>
    </div>
    <div class="section-h">Your mods</div>
    <div class="dropzone${dragOver ? ' over' : ''}" data-action="mod-pick" data-tip="Choose mod files" tabindex="0">
      ${icons.download}
      <div><strong>Drop mods here</strong><span>.zip, .asi, .dll or .luau files, or click to choose them. Hotwire works out where they go.</span></div>
    </div>
    ${renderInstalled(dis)}
    ${list}
    <div class="small" style="margin-top:8px">Mods run with full access to your PC: only use ones you trust. Apart from FasterMP they're for story mode only. Everything Hotwire replaces or removes goes into the Kerosene-backup folder first.</div>`
}

export function setDragOver(over: boolean): void {
  if (dragOver === over) return
  dragOver = over
  if (S.page === 'mods') redraw()
}

/* ---------------------------------------------------------------- actions */

on.action['ks-install'] = () =>
  run('Installing Kerosene...', async () => {
    const version = await withLoaderCheck(replace => invoke<string>('kerosene_install', { config: S.config, replaceLoader: replace }))
    if (version) notice(`Kerosene ${version} is installed. Start the game and press F4.`)
  })

on.action['ks-check'] = async () => {
  await findLatest()
  if (latestError && !latest) notice(`Couldn't check for updates: ${latestError}`, true)
  else if (latest && status?.kerosene && !newer(latest.version, status.kerosene) && status.kerosene !== 'unknown') notice(`You have the newest Kerosene (${status.kerosene}).`)
}

on.action['ks-zip'] = async () => {
  const picked = await open({ multiple: false, filters: [{ name: 'Kerosene release zip', extensions: ['zip'] }] })
  if (typeof picked !== 'string') return
  await importFiles([picked])
}

on.action['ks-uninstall'] = async () => {
  if (!(await confirmDialog('Uninstall Kerosene?', 'This moves Kerosene\'s loader, script hook and its folder (with your settings) into the Kerosene-backup folder. Add-ons stay in the mods folder but won\'t load without it.', 'Uninstall'))) return
  await run('Removing Kerosene...', async () => {
    await invoke<string>('kerosene_uninstall', { config: S.config })
    notice('Kerosene is uninstalled. A copy is in the Kerosene-backup folder.')
  })
}

on.action['mod-pick'] = async () => {
  if (busy || S.process?.active) return
  const picked = await open({ multiple: true, filters: [{ name: 'Mods', extensions: ['zip', 'asi', 'dll', 'luau'] }] })
  const files = Array.isArray(picked) ? picked : typeof picked === 'string' ? [picked] : []
  if (files.length) await importFiles(files)
}

on.action['mod-remove'] = async t => {
  const name = t.dataset.name ?? ''
  if (!(await confirmDialog('Remove add-on?', `Remove ${name}? It's moved into the Kerosene-backup folder.`, 'Remove'))) return
  await run('Removing...', async () => {
    await invoke('mod_remove', { config: S.config, name })
  })
}

on.toggle['mods-all'] = async (_t, value) => {
  await run('Saving...', async () => {
    await invoke('mods_set_on', { config: S.config, on: value === '1' })
  })
}

on.toggle['mod-on'] = async (_t, value, name) => {
  await run('Saving...', async () => {
    await invoke('mod_set_enabled', { config: S.config, name, enabled: value === '1' })
  })
}

/** For the Couch layout: Kerosene, add-ons from the player's own files, and the switch for all mods. */
export function couchOwnMods(): { kerosene: { version: string, on: boolean, update: string } | null, addons: { name: string, on: boolean, size: string }[], allOn: boolean, busy: string } {
  const have = status?.kerosene
  const prog = S.runtimeProgress
  return {
    kerosene: have ? { version: have, on: !!status?.keroseneOn, update: latest && (have === 'unknown' || newer(latest.version, have)) ? latest.version : '' } : null,
    addons: (status?.addons ?? []).map(a => ({ name: a.name, on: a.enabled, size: size(a.bytes) })),
    allOn: status?.modsOn !== false,
    busy: busy && prog ? `${prog.message}${prog.total ? ` ${Math.round((prog.bytes / prog.total) * 100)}%` : ''}` : busy,
  }
}
