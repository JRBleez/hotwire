/* Hotwire: Kerosene one-click install, installed mods and files you pick (part of the Mods page).
 * The mod browser and packs are in page-modstore.ts. */
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import { S, confirmDialog, engine, esc, icons, notice, on, redraw, toggle, ENGINE_INFO } from './core'
import { askModList, fetchHelpers, inModList, installed, loadList, modImage, modListState, ownAddons, refreshInstalled, waitingUpdates } from './page-modstore'
import type { CheckedMod, KeroseneRelease, ModImport, ModsStatus } from './types'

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

/** The newer Kerosene, if there is one. */
export function keroseneUpdate(): string {
  const have = status?.kerosene
  return have && latest && (have === 'unknown' || newer(latest.version, have)) ? latest.version : ''
}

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

const VERDICT: Record<CheckedMod['verdict'], [string, string]> = { fits: ['ok', 'Compatible'], unsure: ['warn', 'Might not work'], no: ['bad', 'Not compatible'] }

const TONES = ['bad', 'warn', 'good', 'note']

/** Shows what the check found; the files to add, or none. */
function checkedDialog(found: CheckedMod[]): Promise<CheckedMod[]> {
  const good = found.filter(f => f.verdict !== 'no')
  const pick = good.length > 1
  const line = (f: CheckedMod, i: number) => {
    const [kind, label] = VERDICT[f.verdict]
    const title = `<b>${esc(f.name)}</b>${f.version ? ` <span class="small">${esc(f.version)}</span>` : ''} <span class="chip ${kind}">${label}</span>`
    const why = [
      ...[...f.why].sort((a, b) => TONES.indexOf(a.tone) - TONES.indexOf(b.tone)).map(w => `<li class="${w.tone}">${esc(w.text)}</li>`),
      f.verdict !== 'no' && f.needs.length ? `<li class="note">${esc(`It also needs ${f.needs.map(n => n.name).join(' and ')}. Hotwire offers to get that next.`)}</li>` : '',
      f.verdict !== 'no' && f.replaces ? '<li class="note">You have this mod already. This one takes its place; its settings stay.</li>' : '',
    ].join('')
    return `<label class="chk${pick ? '' : ' plain'}">
      ${pick ? `<input type="checkbox" data-i="${i}"${f.verdict === 'no' ? ' disabled' : ' checked'}>` : ''}
      <div><div class="chk-title">${title}</div>${f.about ? `<div class="small">${esc(f.about)}</div>` : ''}<div class="small file">${esc(f.file)}</div><ul>${why}</ul></div></label>`
  }
  return new Promise(resolve => {
    const back = document.createElement('div')
    back.className = 'dialog-back'
    const title = !good.length ? (found.length === 1 ? "This can't be added" : "These can't be added") : found.length === 1 ? 'Add this mod?' : `Add ${good.length === found.length ? 'these' : `${good.length} of these ${found.length}`} mods?`
    back.innerHTML = `<div class="dialog dialog-notes" role="dialog" aria-modal="true" aria-label="${esc(title)}">
      <h3>${esc(title)}</h3><div class="notes-body">${found.map(line).join('')}</div>
      ${good.length ? '<div class="small chk-foot">Compatible means it was made for what Hotwire\'s engine runs. It doesn\'t mean anyone has tested it, or that it\'s safe: mods run with full access to your PC, so only add ones from people you trust.</div>' : ''}
      <div class="hstack">${good.length ? '<button class="btn" data-r="0">Cancel</button><button class="btn primary" data-r="1">Add</button>' : '<button class="btn primary" data-r="0">Close</button>'}</div>
    </div>`
    const picked = () => (pick ? [...back.querySelectorAll<HTMLInputElement>('input:checked')].map(i => found[Number(i.dataset.i)]) : good)
    const done = (add: boolean) => {
      const out = add ? picked() : []
      back.remove()
      document.removeEventListener('keydown', onKey, true)
      resolve(out)
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') { e.preventDefault(); done(false) }
      if (e.key === 'Enter') { e.preventDefault(); done((document.activeElement as HTMLElement | null)?.dataset.r !== '0') }
    }
    back.addEventListener('change', () => {
      const add = back.querySelector<HTMLButtonElement>('button[data-r="1"]')
      if (add) add.disabled = !picked().length
    })
    back.addEventListener('click', e => {
      const b = (e.target as HTMLElement).closest<HTMLButtonElement>('button[data-r]')
      if (b) done(b.dataset.r === '1')
      else if (e.target === back) done(false)
    })
    document.addEventListener('keydown', onKey, true)
    document.body.appendChild(back)
    back.querySelector<HTMLButtonElement>('.btn.primary')?.focus()
  })
}

/** Files that were dropped or picked: looked at first, then added if they fit and the player agrees. */
export async function importFiles(files: string[]): Promise<void> {
  if (!files.length) return
  if (modsLocked()) {
    notice(S.process?.active ? 'Close the game to add mods.' : 'Wait until the other install is done.', true)
    return
  }
  let found: CheckedMod[] = []
  await run(files.length === 1 ? 'Checking the mod...' : `Checking ${files.length} files...`, async () => {
    found = await invoke<CheckedMod[]>('mods_check', { config: S.config, files })
  })
  if (!found.length) return
  const picked = await checkedDialog(found)
  if (!picked.length) return
  let missing: string[] = []
  await run('Adding mods...', async () => {
    const done = await withLoaderCheck(replace => invoke<ModImport>('mods_import', { config: S.config, files: picked.map(f => f.path), replaceLoader: replace }))
    if (!done) return
    missing = done.missing
    if (done.added.length) notice(`Added ${done.added.join(', ')}.`)
  })
  if (missing.length) await fetchHelpers(missing)
}

/* ---------------------------------------------------------------- render */

/** One installed mod, wherever it came from. */
interface Line {
  /** Its id in the mod list, for its picture and details. */
  id: string
  name: string
  about: string
  version: string
  /** Under the version: whether it's the newest, and how that's known. */
  state: string
  update: string
  /** The switch's name; none when something else decides. */
  toggle: string
  on: boolean
  remove: string
  tags: string
  helper: boolean
}

function lines(dis: string): Line[] {
  const st = status
  const known = modListState().ready
  const out: Line[] = []
  if (st?.kerosene) {
    const update = keroseneUpdate()
    out.push({
      id: 'kerosene', name: 'Kerosene', about: 'Mod menu: spawner, outfits, teleports, freecam and more. Press F4 in game.',
      version: st.kerosene === 'unknown' ? '' : st.kerosene, state: latest && !update ? 'Up to date' : '', update,
      toggle: 'mod-on:Kerosene.asi', on: st.keroseneOn, remove: 'data-action="ks-uninstall"', tags: '', helper: false,
    })
  }
  for (const m of installed()) {
    if (m.id === 'kerosene') continue
    out.push({
      id: m.id, name: m.name, about: m.about || (m.helper ? 'A helper other mods run on.' : m.author ? `By ${m.author}.` : 'Added from your own file.'),
      version: m.version, state: m.ownFile ? 'Your own file' : m.update || !m.version || !known || !inModList(m.id) ? '' : 'Up to date', update: m.update ?? '',
      toggle: m.waiting ? '' : `store-on:${m.id}`, on: m.enabled && !m.waiting, remove: `data-action="store-remove" data-id="${esc(m.id)}"`,
      tags: m.waiting
        ? '<span class="chip" data-tip="VISE brings its own copy, so this one waits">VISE runs its own</span>'
        : m.enabled && m.missing.length
          ? `<button class="chip warn chip-btn" data-action="store-helpers" data-ids="${esc(m.missing.map(n => n.id).join(','))}" data-tip="Install or switch on what it needs"${dis}>Needs ${esc(m.missing.map(n => n.name).join(', '))}</button>`
          : '',
      helper: m.helper,
    })
  }
  for (const a of ownAddons()) {
    out.push({
      id: a.id ?? '', name: a.name, about: a.about || `${a.file}, put in the mods folder by hand.`, version: a.version, state: a.version && !a.update ? 'Up to date' : a.update ? '' : 'Your own file',
      update: a.update ?? '', toggle: `mod-on:${a.file}`, on: a.enabled, remove: `data-action="mod-remove" data-name="${esc(a.file)}"`, tags: '', helper: false,
    })
  }
  return out.sort((a, b) => Number(a.helper) - Number(b.helper) || a.name.localeCompare(b.name))
}

function renderLine(l: Line, allOn: boolean, dis: string): string {
  const image = l.id ? modImage(l.id) : ''
  const name = l.id && inModList(l.id)
    ? `<button class="mod-name" data-action="store-details" data-id="${esc(l.id)}" data-tip="What it does, its keys and its page">${esc(l.name)}</button>`
    : `<span class="mod-name">${esc(l.name)}</span>`
  return `<div class="mod-line${l.on && allOn ? '' : ' off'}">
    <div class="mod-pic">${icons.puzzle}${image ? `<img src="${esc(image)}" alt="" loading="lazy" decoding="async" referrerpolicy="no-referrer">` : ''}</div>
    <div class="mod-what"><div class="mod-head">${name}${l.tags}</div><p>${esc(l.about)}</p></div>
    <div class="mod-ver"><b>${esc(l.version || (l.state === 'Your own file' ? 'No version' : 'Version unknown'))}</b><span${l.update ? ' class="warn"' : ''}>${esc(l.update ? `${l.update} is out` : l.state)}</span></div>
    <div class="mod-ctl">
      ${l.update ? `<button class="btn sm primary" data-action="${l.id === 'kerosene' ? 'ks-install' : 'store-install'}" data-id="${esc(l.id)}" data-tip="Update to ${esc(l.update)}; your settings stay"${dis}>Update</button>` : ''}
      ${l.toggle ? toggle(l.toggle, l.on, `aria-label="${esc(l.name)}" data-tip="${l.on ? 'On' : 'Off'}"${dis}`) : ''}
      <button class="icon-btn" ${l.remove} aria-label="Remove ${esc(l.name)}" data-tip="Remove"${dis}>${icons.x}</button>
    </div></div>`
}

export function renderModsSection(): string {
  const st = status
  const dis = modsLocked() ? ' disabled' : ''
  askModList()
  const list = lines(dis)
  const allOn = st?.modsOn !== false
  const updates = waitingUpdates().length
  const on = allOn ? list.filter(l => l.on).length : 0
  const head = list.length
    ? `<div class="mod-bar"><div><b>${list.length} ${list.length === 1 ? 'mod' : 'mods'} installed</b><span class="small">${on} on</span></div>
      <div class="hstack">
        ${updates > 1 ? `<button class="btn sm primary" data-action="store-update-all"${dis}>${icons.download} Update all ${updates}</button>` : ''}
        <button class="btn sm" data-action="mods-check-updates"${dis}>${icons.refresh} Check for updates</button>
        <label class="mod-all" data-tip="Play without any mods; nothing is removed">All mods ${toggle('mods-all', allOn, `aria-label="All mods"${dis}`)}</label>
      </div></div>`
    : ''
  const body = !st
    ? '<div class="card empty">Looking for your mods...</div>'
    : list.length
      ? `${allOn ? '' : '<div class="small warn-text mod-note">All mods are switched off, so the game starts without them. Nothing was removed.</div>'}
        <div class="mod-list">${list.map(l => renderLine(l, allOn, dis)).join('')}</div>`
      : `<div class="card empty"><strong>No mods yet</strong>Find some under Browse, or drop your own below.
        <div class="hstack" style="justify-content:center;margin-top:12px"><button class="btn sm primary" data-action="mods-browse">Browse mods</button><button class="btn sm" data-action="ks-install" data-tip="The story-mode mod menu, from its official page"${dis}>Install the Kerosene menu</button></div></div>`
  return `${head}${renderModsBusy()}
    ${st?.foreignLoader ? '<div class="small warn-text mod-note">There\'s a mod loader next to the engine that Hotwire doesn\'t know (xinput1_4.dll). Hotwire asks before it replaces it.</div>' : ''}
    ${body}
    <div class="dropzone${dragOver ? ' over' : ''}" data-action="mod-pick" role="button" tabindex="0">
      ${icons.download}
      <div><strong>${dragOver ? 'Drop to check them' : 'Drop mods here to add them'}</strong><span>Or click to choose files: .zip, .asi, .dll or .luau. Hotwire checks that they work with its engine before it adds anything.</span></div>
    </div>
    <div class="mod-foot small"><span>Apart from FasterMP, mods are for story mode only. What Hotwire replaces or removes is kept in the Kerosene-backup folder.</span>
      <button class="btn sm ghost" data-action="open-folder" data-which="mods">${icons.folder} Open mods folder</button></div>`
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

on.action['mods-check-updates'] = async () => {
  await run('Checking for updates...', async () => {
    await Promise.all([loadList(true), findLatest()])
  })
  const n = waitingUpdates().length
  const failed = [modListState().error && 'the mod list', status?.kerosene && !latest && 'Kerosene'].filter(Boolean)
  if (failed.length) notice(`Couldn't check ${failed.join(' and ')}. ${modListState().error || latestError}`, true)
  else notice(n ? `${n} ${n === 1 ? 'mod has' : 'mods have'} an update.` : 'Your mods are up to date.')
}

on.action['mods-browse'] = () => on.seg['mods-tab'](document.body, 'browse', '')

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
    kerosene: have ? { version: have, on: !!status?.keroseneOn, update: keroseneUpdate() } : null,
    addons: (status?.addons ?? []).map(a => ({ name: a.name, on: a.enabled, size: size(a.bytes) })),
    allOn: status?.modsOn !== false,
    busy: busy && prog ? `${prog.message}${prog.total ? ` ${Math.round((prog.bytes / prog.total) * 100)}%` : ''}` : busy,
  }
}
