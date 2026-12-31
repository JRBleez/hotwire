/* Hotwire: the Enhancements page: the graphics and controller files that sit next to the engine,
 * marked for this PC (enhance.rs), and the question that offers the right ones on first start. */
import { invoke } from '@tauri-apps/api/core'
import { S, ENGINE_INFO, confirmDialog, easy, engine, errorText, esc, icons, notice, on, redraw, saveConfig, toggle } from './core'
import type { Enhancement, Enhancements } from './types'

/** The page's name everywhere it's shown. */
export const ENHANCEMENTS = 'Enhancements'

let found: Enhancements | undefined
let failed = ''
let busy = ''
let othersOpen = false

const missing = (e: Enhancement): boolean => e.status === 'Missing'
const wanted = (e: Enhancement): boolean => e.level === 'needed' || e.level === 'recommended'
/** Missing, and the engine or the settings ask for it now. */
const lacking = (e: Enhancement): boolean => missing(e) && e.level !== 'unsuited' && (e.level === 'needed' || !!e.usedBy)
const mb = (bytes: number): string => `${Math.max(1, Math.round(bytes / 1e6))} MB`
const locked = (): boolean => !!busy || !!S.process?.active

/** Files the engine or the settings need and don't have, for the sidebar. */
export const enhancementsBadge = (): number => found?.items.filter(lacking).length ?? 0

/** Forget what was read (another engine folder, or an update put new files in). */
export function forgetEnhancements(): void {
  found = undefined
}

export async function refreshEnhancements(): Promise<void> {
  if (!S.config.paths.larpExe) return
  try {
    found = await invoke<Enhancements>('enhancements', { config: S.config, values: S.values })
    failed = ''
  } catch (error) {
    failed = errorText(error)
  }
  if (S.page === 'enhancements') redraw()
}

/* ---------------------------------------------------------------- render */

const LEVELS: Record<Enhancement['level'], [string, string]> = {
  needed: ['hot', 'Needed'],
  recommended: ['ok', 'Recommended'],
  optional: ['info', 'Optional'],
  unsuited: ['', 'Not for this PC'],
}

function enhancementRow(e: Enhancement): string {
  const dis = locked() ? ' disabled' : ''
  const [tone, label] = LEVELS[e.level]
  const working = busy === e.id
  const progress = working && S.runtimeProgress?.id === e.id ? S.runtimeProgress : undefined
  const state = working ? '<span class="chip">Working...</span>'
    : e.status === 'Verified' ? '<span class="chip ok"><span class="dot ok"></span>Installed</span>'
    : e.status === 'Installed' ? '<span class="chip warn" data-tip="Not the version Hotwire knows. Fine if you put it there yourself; Repair fetches the known one.">Different version</span>'
    : lacking(e) ? '<span class="chip warn">Missing</span>' : '<span class="chip">Not installed</span>'
  const get = missing(e) && e.level !== 'unsuited'
    ? `<button class="btn sm${wanted(e) || lacking(e) ? ' primary' : ''}" data-action="enh-install" data-id="${esc(e.id)}" data-tip="Download ${mb(e.download)}"${dis}>${icons.download} Install</button>` : ''
  const repair = e.status === 'Installed' ? `<button class="btn sm" data-action="enh-install" data-id="${esc(e.id)}"${dis}>${icons.refresh} Repair</button>` : ''
  const remove = !missing(e) && e.level !== 'needed'
    ? `<button class="btn sm ghost" data-action="enh-remove" data-id="${esc(e.id)}"${dis}>${icons.x} Remove</button>` : ''
  const sw = e.switch && !missing(e) && e.level !== 'unsuited' ? toggle(`enh-switch:${e.switch}`, switchedOn(e.switch), `data-tip="Use it when the game starts" aria-label="Use ${esc(e.name)}"${dis}`) : ''
  const use = e.level === 'unsuited' ? ''
    : e.usedBy ? `<span class="chip" data-tip="${esc(`Used by ${e.usedBy}`)}">In use</span>` : missing(e) ? '' : '<span class="chip" data-tip="None of your settings use it now">Not in use</span>'
  const where = !missing(e) && !e.usedBy && e.turnOn && e.level !== 'unsuited' ? ` Turn it on in ${easy() ? 'Advanced mode, ' : ''}${e.turnOn}.` : ''
  const note = lacking(e) && e.level !== 'needed' ? `<div class="small warn-text">Your settings use this (${esc(e.usedBy!)}). ${esc(e.without)}</div>` : ''
  return `<div class="row"><div class="row-info">
      <div class="row-title">${esc(e.name)}<span class="chip ${tone}">${label}</span>${use}</div>
      <div class="row-desc">${esc(e.about)}</div>
      <div class="row-desc enh-why">${esc(e.why)}${esc(where)}${missing(e) && e.level !== 'unsuited' ? ` ${mb(e.download)}.` : ''}</div>
      ${note}${progress ? `<div class="small" role="status">${esc(progress.message)}${progress.total ? ` · ${Math.round((progress.bytes / progress.total) * 100)}%` : ''}</div>` : ''}
    </div><div class="row-ctl">${sw}${state}${get}${repair}${remove}</div></div>`
}

function switchedOn(key: string): boolean {
  const value = (S.config.launch as unknown as Record<string, unknown>)[key]
  return value === true || (typeof value === 'string' && value !== 'off')
}

export function renderEnhancements(): string {
  if (!S.ready) return '<div class="card empty"><strong>Set up the engine first</strong>These files go next to the engine.</div>'
  if (!found) return `<div class="card empty">${failed ? `<strong>Couldn't check the files</strong>${esc(failed)}` : 'Checking your PC and files...'}</div>`
  const at = (level: Enhancement['level']) => found!.items.filter(e => e.level === level)
  const group = (title: string, items: Enhancement[]) => items.length ? `<div class="section-h">${esc(title)}</div>${items.map(enhancementRow).join('')}` : ''
  const todo = found.items.filter(e => missing(e) && (wanted(e) || lacking(e)))
  const others = at('unsuited')
  const gpu = found.gpu.replace(/^NVIDIA GeForce /, '')
  return `
    <div class="card">
      <div class="upd-head"><div><b>${todo.length ? `${todo.length} more for your ${esc(gpu || 'PC')}` : `Your ${esc(gpu || 'PC')} has everything it should`}</b>
        <div class="small">These files give the game a higher frame rate, cleaner ray tracing and controller support. They come from the sources Hotwire knows and are checked before they're used.</div></div>
        ${todo.length ? `<span class="chip warn">${mb(todo.reduce((n, e) => n + e.download, 0))}</span>` : '<span class="chip ok"><span class="dot ok"></span>All set</span>'}</div>
      <div class="hstack" style="margin-top:10px">
        ${todo.length ? `<button class="btn sm primary" data-action="enh-install-wanted"${locked() ? ' disabled' : ''}>${icons.download} Install ${todo.length === 1 ? 'it' : `all ${todo.length}`}</button>` : ''}
        <button class="btn sm ghost" data-action="enh-refresh"${busy ? ' disabled' : ''}>${icons.refresh} Check again</button>
      </div>
      ${S.process?.active ? '<div class="small warn-text">Close the game to install or remove files.</div>' : ''}
    </div>
    ${group('Needed', at('needed'))}
    ${group(`Recommended for your ${gpu || 'PC'}`, at('recommended'))}
    ${group('Optional', at('optional'))}
    ${others.length ? `<div class="section-h">Not for this PC</div>
    <details class="faq" data-enh-others${othersOpen ? ' open' : ''}><summary>${others.length} that ${others.length === 1 ? 'does' : 'do'} nothing on your graphics card</summary>
      <div class="enh-others">${others.map(enhancementRow).join('')}</div></details>` : ''}
    <div class="small" style="margin-top:10px">They sit next to ${esc(ENGINE_INFO[engine()].exe)}. Versions you swapped in yourself are moved to the enhancements-backup folder when you remove them.</div>`
}

document.addEventListener('toggle', e => {
  const t = e.target as HTMLElement
  if (t instanceof HTMLDetailsElement && t.dataset.enhOthers !== undefined) othersOpen = t.open
}, true)

/* ---------------------------------------------------------------- actions */

async function install(ids: string[]): Promise<void> {
  if (locked() || !ids.length) return
  let done = 0
  try {
    for (const id of ids) {
      busy = id
      S.runtimeProgress = undefined
      redraw()
      await invoke('install_runtimes', { larpExe: S.config.paths.larpExe, id })
      done++
    }
    notice(done === 1 ? `${found?.items.find(e => e.id === ids[0])?.name ?? 'File'} is installed.` : `${done} enhancements are installed.`)
  } catch (error) {
    notice(`${done ? `${done} of ${ids.length} installed, then it stopped: ` : ''}${errorText(error)}`, true)
  }
  busy = ''
  S.runtimeProgress = undefined
  await refreshEnhancements()
  redraw()
}

on.action['enh-refresh'] = () => refreshEnhancements()
on.action['enh-install'] = t => install([t.dataset.id ?? ''])
on.action['enh-install-wanted'] = () => install((found?.items ?? []).filter(e => missing(e) && (wanted(e) || lacking(e))).map(e => e.id))

on.action['enh-remove'] = async t => {
  // What the settings use may have changed since the page was drawn.
  await refreshEnhancements()
  const e = found?.items.find(x => x.id === t.dataset.id)
  if (!e || locked()) return
  const used = e.usedBy && e.level !== 'unsuited'
  const ok = used
    ? await confirmDialog(`You're using ${e.name}`, `Used now by: ${e.usedBy}.\n\nWithout it: ${e.without} You can install it again here any time (${mb(e.download)}).`, 'Remove anyway', 'Keep it')
    : await confirmDialog(`Remove ${e.name}?`, `None of your settings use it, so the game plays the same without it. You can install it again here any time (${mb(e.download)}).`, 'Remove')
  if (!ok || locked()) return
  busy = e.id
  redraw()
  try {
    await invoke('remove_runtime', { larpExe: S.config.paths.larpExe, id: e.id })
    // The engine would look for files that are gone.
    if (e.switch === 'dlssInt8' && S.config.launch.dlssInt8 !== 'off') { S.config.launch.dlssInt8 = 'off'; await saveConfig() }
    notice(`${e.name} is removed.`)
  } catch (error) {
    notice(error, true)
  }
  busy = ''
  await refreshEnhancements()
  redraw()
}

on.toggle['enh-switch'] = async (_t, value, key) => {
  const launch = S.config.launch as unknown as Record<string, unknown>
  launch[key] = key === 'dlssInt8' ? (value === '1' ? 'auto-precision' : 'off') : value === '1'
  await saveConfig()
  await refreshEnhancements()
}

/* ---------------------------------------------------------------- first start */

/** Offers what this PC should have, once per graphics card: recommended ones ticked, extras not. */
export async function offerEnhancements(show: () => Promise<void>): Promise<void> {
  if (!S.ready || S.process?.active || busy) return
  // The card is already known here after the settings check, so most starts read no files.
  const known = S.tuning?.machine.gpu
  if (known && S.config.enhancedFor === known) return
  await refreshEnhancements()
  if (!found) return
  const gpu = found.gpu || 'unknown'
  if (S.config.enhancedFor === gpu) return
  const items = found.items.filter(e => missing(e) && e.level !== 'unsuited')
  const picked = items.some(e => wanted(e) || lacking(e)) ? await askWhich(items, found.gpu) : []
  S.config.enhancedFor = gpu
  await saveConfig().catch(() => undefined)
  if (!picked.length) return
  await show()
  await install(picked)
}

function askWhich(items: Enhancement[], gpu: string): Promise<string[]> {
  return new Promise(resolve => {
    const back = document.createElement('div')
    back.className = 'dialog-back'
    const line = (e: Enhancement) => `<label class="enh-pick"><input type="checkbox" value="${esc(e.id)}"${wanted(e) || lacking(e) ? ' checked' : ''}${e.level === 'needed' ? ' disabled' : ''}>
      <span><b>${esc(e.name)}</b>${e.level === 'needed' ? ' <span class="chip hot">Needed</span>' : e.usedBy && e.level === 'optional' ? ' <span class="chip">In use</span>' : ''}<span class="small">${esc(e.about)}</span></span><span class="small">${mb(e.download)}</span></label>`
    const first = items.filter(wanted)
    const extras = items.filter(e => !wanted(e))
    back.innerHTML = `<div class="dialog dialog-notes" role="dialog" aria-modal="true" aria-label="Get the most out of your PC">
      <h3>Get the most out of your ${esc(gpu.replace(/^NVIDIA GeForce /, '') || 'PC')}</h3>
      <p>Hotwire checked your PC and ticked what it should have. You can change this any time under ${ENHANCEMENTS}.</p>
      <div class="notes-body">
        ${first.length ? `<h4>Recommended for your PC</h4>${first.map(line).join('')}` : ''}
        ${extras.length ? `<h4>Optional</h4>${extras.map(line).join('')}` : ''}
      </div>
      <div class="hstack"><button class="btn" data-r="0">Not now</button><button class="btn primary" data-r="1"></button></div>
    </div>`
    const boxes = [...back.querySelectorAll<HTMLInputElement>('input')]
    const go = back.querySelector<HTMLButtonElement>('button[data-r="1"]')!
    const chosen = () => boxes.filter(b => b.checked).map(b => b.value)
    const count = () => {
      const ids = chosen()
      go.disabled = !ids.length
      go.textContent = ids.length ? `Install ${ids.length} (${mb(items.filter(e => ids.includes(e.id)).reduce((n, e) => n + e.download, 0))})` : 'Install'
    }
    const done = (ids: string[]) => {
      back.remove()
      document.removeEventListener('keydown', onKey, true)
      resolve(ids)
    }
    const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') { e.preventDefault(); done([]) } }
    back.addEventListener('change', count)
    back.addEventListener('click', e => {
      const b = (e.target as HTMLElement).closest<HTMLButtonElement>('button[data-r]')
      if (b) done(b.dataset.r === '1' ? chosen() : [])
    })
    document.addEventListener('keydown', onKey, true)
    document.body.appendChild(back)
    count()
    go.focus()
  })
}

/* ---------------------------------------------------------------- the Couch layout (couch.ts) */

export interface CouchEnhancement { id: string, name: string, level: string, state: string, good: boolean, about: string, note: string, canInstall: boolean, canRemove: boolean, repair: boolean }

/** The files worth showing for this PC, needed ones first; `undefined` until they're read. */
export function couchEnhancements(): { gpu: string, todo: number, items: CouchEnhancement[], failed: string } | undefined {
  if (!found) return failed ? { gpu: '', todo: 0, items: [], failed } : undefined
  const order: Enhancement['level'][] = ['needed', 'recommended', 'optional']
  const items = found.items.filter(e => e.level !== 'unsuited').sort((a, b) => order.indexOf(a.level) - order.indexOf(b.level)).map(e => {
    const p = busy === e.id && S.runtimeProgress?.id === e.id ? S.runtimeProgress : undefined
    return {
      id: e.id, name: e.name, level: LEVELS[e.level][1],
      state: busy === e.id ? (p?.total ? `${Math.round((p.bytes / p.total) * 100)}%` : 'Working...') : e.status === 'Verified' ? 'Installed' : e.status === 'Installed' ? 'Different version' : lacking(e) ? 'Missing' : 'Not installed',
      good: e.status === 'Verified', about: e.about,
      note: missing(e) ? `${e.why} ${mb(e.download)} to download.` : e.usedBy ? 'In use now.' : 'None of your settings use it now.',
      canInstall: missing(e), repair: e.status === 'Installed', canRemove: !missing(e) && e.level !== 'needed',
    }
  })
  return { gpu: found.gpu.replace(/^NVIDIA GeForce /, ''), todo: found.items.filter(e => missing(e) && (wanted(e) || lacking(e))).length, items, failed }
}
export const enhancementsLocked = locked
