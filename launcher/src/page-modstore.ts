/* Hotwire: the mod browser, packs and the list of installed mods (tabs of the Mods page).
 * The list is aVIary's signed one; modstore.rs checks it and does the installing. */
import { invoke } from '@tauri-apps/api/core'
import { S, confirmDialog, esc, icons, notesDialog, notice, on, redraw, row, seg, select, toggle } from './core'
import { errorText, keroseneInstalled, modsLocked, renderModsBusy, run, size } from './page-mods'
import type { InstalledMod, ModCard, ModOutcome, ModPack, ModPlan, ModTally } from './types'

type Tab = 'mine' | 'browse' | 'packs'
type Sort = 'popular' | 'works' | 'new' | 'name'

let tab: Tab = 'mine'
let cards: ModCard[] | undefined
let listError = ''
let listAsked = false
let mine: InstalledMod[] = []
let packs: ModPack[] = []
let shared: ModPack | undefined
let sharedOthers = 0
let search = ''
let category = ''
let sort: Sort = 'popular'
let shown = 24

const PAGE = 24
/** Keys Hotwire's own panels use. */
const OUR_KEYS = ['F9', 'F10']
/** FasterMP's id in the list: the one mod that plays online (fastermp.rs). */
const FASTERMP = 'sixm'
const CATEGORIES: [string, string][] = [
  ['', 'Everything'],
  ['gameplay', 'Gameplay'],
  ['vehicles', 'Vehicles'],
  ['characters', 'Characters'],
  ['weapons', 'Weapons'],
  ['camera', 'Camera'],
  ['music', 'Music and radio'],
  ['menus', 'Menus'],
  ['tools', 'Tools'],
  ['coop', 'Multiplayer'],
]

export const modsTab = (): Tab => tab
export const installed = (): InstalledMod[] => mine

function count(n: number): string {
  return n >= 1e6 ? `${(n / 1e6).toFixed(1)}M` : n >= 1000 ? `${Math.round(n / 1000)}k` : String(n)
}

type Verdict = 'works' | 'broken' | 'mixed' | 'elsewhere' | 'broken-elsewhere' | ''

const agree = (t: ModTally): Verdict => (t.works * 4 >= t.of * 3 ? 'works' : t.works * 4 <= t.of ? 'broken' : 'mixed')

/** What's known: players on an engine like Hotwire's first, then the list's own check, then other engines. */
function verdict(c: ModCard): Verdict {
  if (c.report?.near.of) return agree(c.report.near)
  if (c.status === 'works' || c.status === 'broken') return c.status
  if (!c.report) return ''
  const v = agree(c.report.all)
  return v === 'works' ? 'elsewhere' : v === 'broken' ? 'broken-elsewhere' : 'mixed'
}

function reportText(c: ModCard): string {
  const said = (t: ModTally) => `${t.works} of ${t.of} ${t.of === 1 ? 'tester says' : 'testers say'} it works`
  if (!c.report) return c.status === 'works' ? "aVIary's volunteers saw it work on an engine like Hotwire's." : c.status === 'broken' ? "aVIary's volunteers saw it fail on an engine like Hotwire's." : 'Nobody has reported on it yet.'
  const near = c.report.near.of ? `On engines like Hotwire's, ${said(c.report.near)}. ` : "Nobody has reported on an engine like Hotwire's yet. "
  return `${near}On all engines, ${said(c.report.all)} (PortWatch).`
}

function verdictChip(c: ModCard): string {
  const v = verdict(c)
  if (!v) return ''
  const t = c.report?.near.of ? c.report.near : c.report?.all
  const n = t ? ` ${t.works}/${t.of}` : ''
  const [kind, label] = v === 'works' ? ['ok', 'Works'] : v === 'broken' ? ['bad', 'Reported broken'] : v === 'mixed' ? ['warn', 'Mixed reports'] : v === 'elsewhere' ? ['info', 'Works on other engines'] : ['warn', 'Broken on other engines']
  return `<span class="chip ${kind}" data-tip="${esc(reportText(c))}">${label}${n}</span>`
}

const nameOf = (id: string): string => cards?.find(c => c.id === id)?.name ?? id
const have = (id: string): boolean => (id === 'kerosene' ? keroseneInstalled() : mine.some(m => m.id === id))

export async function refreshInstalled(): Promise<void> {
  try {
    mine = await invoke<InstalledMod[]>('store_installed', { config: S.config })
  } catch (error) {
    mine = []
    notice(`Could not read your installed mods: ${errorText(error)}`, true)
  }
}

async function loadList(fresh = false): Promise<void> {
  listAsked = true
  listError = ''
  if (fresh) cards = undefined
  redraw()
  try {
    cards = await invoke<ModCard[]>('store_list', { fresh })
  } catch (error) {
    listError = errorText(error)
  }
  if (S.page === 'mods') redraw()
}

/* ---------------------------------------------------------------- install */

/** Shows what an install does, and does it once the player agrees. */
async function install(ids: string[], title: string): Promise<void> {
  if (modsLocked() || !ids.length) return
  let plan: ModPlan | undefined
  await run('Checking what it needs...', async () => {
    plan = await invoke<ModPlan>('store_plan', { config: S.config, ids })
  })
  if (!plan) return
  const p = plan
  if (!p.names.length) {
    notice(p.skipped.map(s => `${s.name}: ${s.why}.`).join(' ') || 'There is nothing to install.', true)
    return
  }
  const picked = p.names.filter(n => ids.includes(n.id))
  const helpers = p.names.filter(n => !ids.includes(n.id))
  const parts = [`${picked.length === 1 ? picked[0].name : `${picked.length} mods: ${picked.map(n => n.name).join(', ')}`}. ${size(p.bytes)} to download.`]
  if (helpers.length) parts.push(`Also installs what ${picked.length === 1 ? 'it needs' : 'they need'}: ${helpers.map(n => n.name).join(', ')}.`)
  if (p.switchOff.length) parts.push(`Switches off ${p.switchOff.map(n => n.name).join(', ')}, because they can't run together.`)
  if (p.skipped.length) parts.push(`Stays out: ${p.skipped.map(s => `${s.name} (${s.why})`).join('; ')}.`)
  const broken = picked.filter(n => { const c = cards?.find(m => m.id === n.id); return !!c && verdict(c).startsWith('broken') })
  if (broken.length) parts.push(`Players report problems with ${broken.map(n => n.name).join(', ')}.`)
  const controls = picked.filter(n => cards?.find(c => c.id === n.id)?.controls)
  if (controls.length) parts.push(`${controls.map(n => n.name).join(', ')} brings its own controls, which can clash with yours. Your key settings in Hotwire aren't changed.`)
  for (const n of picked) {
    const clash = cards?.find(c => c.id === n.id)?.hotkeys.filter(k => OUR_KEYS.includes(k.toUpperCase())) ?? []
    if (clash.length) parts.push(`${n.name} uses ${clash.join(' and ')}, and so does Hotwire.${n.id === FASTERMP ? ' To pick another key for FasterMP, type /rebinds in its chat.' : ' Change it in one of them.'}`)
  }
  const online = picked.some(n => n.id === FASTERMP)
  if (online) parts.push('FasterMP plays online. Servers are run by other players: they see your internet address and send scripts to your game, so join ones you trust. Back up your story saves first.')
  parts.push(`Mods run with full access to your PC.${online ? '' : ' Story mode only.'}`)
  if (!(await confirmDialog(title, parts.join('\n\n'), 'Install'))) return
  await run('Installing...', async () => {
    const done = await invoke<ModOutcome>('store_install', { config: S.config, ids: p.names.filter(n => ids.includes(n.id)).map(n => n.id) })
    const failed = done.failed.map(f => `${f.name}: ${f.why}`).join('. ')
    if (failed) notice(`${done.installed.length ? `Installed ${done.installed.join(', ')}. ` : ''}Not installed: ${failed}.`, true)
    else notice(`Installed ${done.installed.join(', ')}. Start the game to use ${done.installed.length === 1 ? 'it' : 'them'}.`)
  })
}

/** Offers the helpers that mods from the player's own files need. */
export async function fetchHelpers(ids: string[]): Promise<void> {
  if (!cards) await loadList()
  await install(ids, `Get what ${ids.length === 1 ? 'the mod needs' : 'the mods need'}?`)
}

/* ---------------------------------------------------------------- render */

export function renderModsTabs(): string {
  const updates = mine.filter(m => m.update).length
  return `<div class="mod-tabs">${seg('mods-tab', tab, [['mine', updates ? `My mods (${updates} to update)` : 'My mods'], ['browse', 'Browse'], ['packs', 'Packs']])}</div>`
}

/** The mods the browser or a picked file installed (My mods). */
export function renderInstalled(dis: string): string {
  if (!mine.length) return ''
  const updates = mine.filter(m => m.update)
  const rows = [...mine]
    .sort((a, b) => Number(a.helper) - Number(b.helper) || a.name.localeCompare(b.name))
    .map(m => {
      const about = [
        m.helper ? 'Helper other mods run on' : '',
        m.id === FASTERMP ? 'Online play. In game, F8 opens the servers' : m.author ? `by ${m.author}` : '',
        m.ownFile ? 'from your own file' : m.version,
        m.waiting ? 'VISE runs its own copy' : m.enabled ? '' : 'switched off',
      ].filter(Boolean).join(' · ')
      const missing = m.enabled && m.missing.length
        ? `<button class="chip warn chip-btn" data-action="store-helpers" data-ids="${esc(m.missing.map(n => n.id).join(','))}" data-tip="Install or switch on what it needs"${dis}>Needs ${esc(m.missing.map(n => n.name).join(', '))}</button>`
        : ''
      return row(
        m.name,
        about,
        `${m.update ? `<button class="btn sm primary" data-action="store-install" data-id="${esc(m.id)}" data-tip="Update to ${esc(m.update)}; your settings stay"${dis}>${icons.download} Update</button>` : ''}
        ${m.waiting ? '' : toggle(`store-on:${m.id}`, m.enabled, `aria-label="${esc(m.name)}" data-tip="Switch this mod on or off"${dis}`)}
        <button class="icon-btn" data-action="store-remove" data-id="${esc(m.id)}" aria-label="Remove ${esc(m.name)}" data-tip="Remove"${dis}>${icons.x}</button>`,
        missing,
      )
    })
    .join('')
  const tools = `<div class="hstack" style="margin:0 0 10px">
    ${updates.length ? `<button class="btn sm primary" data-action="store-update-all"${dis}>${icons.download} Update ${updates.length === 1 ? '1 mod' : `all ${updates.length} mods`}</button>` : ''}
    <button class="btn sm ghost" data-action="store-share" data-tip="Copies a code friends can paste under Packs">${icons.save} Copy my mods as a pack</button></div>`
  return tools + rows
}

function matches(text = search, category_ = category, order: Sort = sort): ModCard[] {
  const words = text.toLowerCase().split(/\s+/).filter(Boolean)
  const list = (cards ?? []).filter(c => {
    if (category_ && !c.category.includes(category_)) return false
    if (!words.length) return true
    const all = `${c.name} ${c.author} ${c.summary} ${c.category.join(' ')}`.toLowerCase()
    return words.every(w => all.includes(w))
  })
  const rank = (c: ModCard) => ['works', 'elsewhere', '', 'mixed', 'broken-elsewhere', 'broken'].indexOf(verdict(c))
  if (order === 'works') list.sort((a, b) => rank(a) - rank(b) || (b.report?.near.of ?? 0) - (a.report?.near.of ?? 0) || b.downloads - a.downloads)
  else if (order === 'name') list.sort((a, b) => a.name.localeCompare(b.name))
  else if (order === 'new') list.sort((a, b) => b.released.localeCompare(a.released) || b.downloads - a.downloads)
  else list.sort((a, b) => b.downloads - a.downloads)
  return list
}

function card(c: ModCard, dis: string): string {
  const got = mine.find(m => m.id === c.id)
  const chips = [
    verdictChip(c),
    c.helper ? '<span class="chip info">Helper</span>' : '',
    c.controls ? '<span class="chip warn" data-tip="It brings its own keyboard and mouse controls">Changes controls</span>' : '',
  ].join('')
  const button = c.byHand
    ? `<button class="btn sm" data-action="store-page" data-id="${esc(c.id)}" data-tip="${esc(c.byHand)}">Open its page</button>`
    : have(c.id) && !got?.update
      ? '<span class="chip ok">Installed</span>'
      : `<button class="btn sm primary" data-action="store-install" data-id="${esc(c.id)}"${dis}>${icons.download} ${got ? 'Update' : 'Install'}</button>`
  return `<article class="mod-card">
    <div class="mod-pic">${icons.puzzle}${c.image ? `<img src="${esc(c.image)}" alt="" loading="lazy" decoding="async" referrerpolicy="no-referrer">` : ''}</div>
    <div class="mod-body">
      <h3>${esc(c.name)}</h3>
      <div class="small">${esc([`by ${c.author}`, c.downloads ? `${count(c.downloads)} downloads` : '', c.byHand ? '' : size(c.bytes)].filter(Boolean).join(' · '))}</div>
      <p>${esc(c.summary)}</p>
      ${chips ? `<div class="mod-chips">${chips}</div>` : ''}
      <div class="hstack">${button}<button class="btn sm ghost" data-action="store-details" data-id="${esc(c.id)}">Details</button></div>
    </div></article>`
}

function renderBrowse(dis: string): string {
  if (!cards) {
    if (!listAsked) void Promise.resolve().then(() => loadList())
    return listError
      ? `<div class="card empty"><strong>Couldn't get the mod list</strong>${esc(listError)}<div class="hstack" style="justify-content:center;margin-top:12px"><button class="btn sm" data-action="store-refresh">${icons.refresh} Try again</button></div></div>`
      : '<div class="card empty">Getting the mod list...</div>'
  }
  const list = matches()
  return `
    <div class="mod-tools">
      <input class="text" id="mod-search" type="search" placeholder="Search ${cards.length} mods" aria-label="Search mods" data-input="store-search" value="${esc(search)}" autocomplete="off" spellcheck="false">
      ${select('store-category', category, CATEGORIES)}
      ${select('store-sort', sort, [['popular', 'Most downloaded'], ['works', 'Best reports'], ['new', 'Newest'], ['name', 'Name']])}
      <button class="icon-btn" data-action="store-refresh" aria-label="Get the newest list" data-tip="Get the newest list">${icons.refresh}</button>
    </div>
    ${list.length ? `<div class="mod-grid">${list.slice(0, shown).map(c => card(c, dis)).join('')}</div>` : '<div class="card empty"><strong>No mods found</strong>Try another word or category.</div>'}
    ${list.length > shown ? `<div class="hstack" style="justify-content:center;margin-top:14px"><button class="btn sm" data-action="store-more">Show more (${list.length - shown} left)</button></div>` : ''}
    <div class="small" style="margin-top:12px">The list is made by aVIary's volunteers. Hotwire checks its signature, and every download against the fingerprint in the list. The works and broken marks come from players on PortWatch and aVIary, not from tests on Hotwire itself.</div>`
}

function packCard(p: ModPack, which: string, dis: string, extra = ''): string {
  const missing = p.mods.filter(id => !have(id))
  const off = mine.filter(m => p.mods.includes(m.id) && !m.enabled).length
  const button = missing.length || off
    ? `<button class="btn sm primary" data-action="store-pack" data-which="${esc(which)}"${dis}>${icons.download} ${missing.length === p.mods.length ? 'Install' : missing.length ? `Install the other ${missing.length}` : 'Switch on'}</button>`
    : '<span class="chip ok">Installed</span>'
  return `<div class="card mod-pack"><div class="upd-head"><div><b>${esc(p.name)}</b><div class="small">${esc(p.about)}</div></div>${button}</div>
    <ul class="mod-pack-list">${p.mods.map(id => `<li>${have(id) ? '✓ ' : ''}${esc(nameOf(id))}</li>`).join('')}</ul>${extra}</div>`
}

function renderPacks(dis: string): string {
  if (!cards && !listAsked) void Promise.resolve().then(() => loadList())
  if (!packs.length) void invoke<ModPack[]>('store_packs').then(p => { packs = p; if (S.page === 'mods' && p.length) redraw() })
  const others = sharedOthers ? `<div class="small warn-text">${sharedOthers === 1 ? '1 mod in this pack comes' : `${sharedOthers} mods in this pack come`} from somewhere else and can't be installed here.</div>` : ''
  return `
    <div class="section-h">Starter packs</div>
    <div class="small" style="margin:-4px 0 10px">Mods that go well together, with everything they need. Hotwire shows the list before it installs anything.</div>
    ${packs.map((p, i) => packCard(p, String(i), dis)).join('')}
    <div class="section-h" style="margin-top:18px">A pack from a friend</div>
    <div class="card">
      <div class="small">Paste a pack code or an aVIary list link.</div>
      <div class="mod-tools" style="margin:10px 0 0"><input class="text" id="mod-code" type="text" placeholder="AVIARY-LIST:..." aria-label="Pack code" autocomplete="off" spellcheck="false"><button class="btn sm" data-action="store-code">Open</button></div>
    </div>
    ${shared ? packCard(shared, 'shared', dis, others) : ''}`
}

export function renderModsTab(): string {
  const dis = modsLocked() ? ' disabled' : ''
  return `${renderModsBusy()}${tab === 'packs' ? renderPacks(dis) : renderBrowse(dis)}`
}

/** A picture that can't be loaded: leave the plain card. */
document.addEventListener('error', event => {
  const t = event.target
  if (t instanceof HTMLImageElement && t.closest('.mod-pic')) t.remove()
}, true)

/* ---------------------------------------------------------------- actions */

on.seg['mods-tab'] = (_t, value) => {
  tab = value as Tab
  redraw()
  document.getElementById('page')?.scrollTo(0, 0)
}

on.input['store-search'] = (_t, value) => {
  search = value
  shown = PAGE
  redraw()
  requestAnimationFrame(() => {
    const box = document.getElementById('mod-search') as HTMLInputElement | null
    if (box) { box.focus(); box.setSelectionRange(box.value.length, box.value.length) }
  })
}
on.select['store-category'] = (_t, value) => { category = value; shown = PAGE; redraw() }
on.select['store-sort'] = (_t, value) => { sort = value as Sort; shown = PAGE; redraw() }
on.action['store-more'] = () => { shown += PAGE; redraw() }
on.action['store-refresh'] = () => loadList(true)

on.action['store-install'] = t => {
  const id = t.dataset.id ?? ''
  const got = mine.find(m => m.id === id)
  return install([id], got ? `Update ${got.name}?` : `Install ${nameOf(id)}?`)
}
on.action['store-update-all'] = () => install(mine.filter(m => m.update).map(m => m.id), 'Update your mods?')

on.action['store-helpers'] = async t => {
  const ids = (t.dataset.ids ?? '').split(',').filter(Boolean)
  const off = ids.filter(have)
  if (off.length) {
    await run('Switching on...', async () => {
      for (const id of off) {
        if (id === 'kerosene') continue
        await invoke('store_set_enabled', { config: S.config, id, enabled: true })
      }
    })
  }
  const missing = ids.filter(id => !have(id))
  if (missing.length) await fetchHelpers(missing)
}

on.action['store-page'] = async t => {
  try {
    await invoke('store_open_page', { id: t.dataset.id })
  } catch (error) {
    notice(error, true)
  }
}

on.action['store-details'] = async t => {
  const c = cards?.find(m => m.id === t.dataset.id)
  if (!c) return
  const clash = c.hotkeys.filter(k => OUR_KEYS.includes(k.toUpperCase()))
  const lines = [
    `<p>${esc(c.description || c.summary)}</p>`,
    `<h4>Does it work?</h4><p>${esc(reportText(c))}</p>`,
    c.howTo ? `<h4>How to use it</h4><p>${esc(c.howTo)}</p>` : '',
    c.hotkeys.length ? `<h4>Keys</h4><p>${esc(c.hotkeys.join(', '))}${clash.length ? `. Hotwire uses ${esc(clash.join(' and '))} for its own panels, so change it in one of them.` : ''}</p>` : '',
    c.needs.length ? `<h4>Needs</h4><p>${esc(c.needs.map(nameOf).join(', '))}</p>` : '',
    c.byHand ? `<h4>Installing</h4><p>${esc(c.byHand)}, so it's installed from its own page.</p>` : '',
    `<p class="small">${esc([`Version ${c.version}`, c.released, c.license ? `License: ${c.license}` : 'No license given'].filter(Boolean).join(' · '))}</p>`,
    `<button class="btn sm" data-action="store-page" data-id="${esc(c.id)}">Open its page</button>`,
  ]
  const closed = notesDialog(c.name, lines.join(''), '', 'Close')
  // Dialogs sit outside the page, where data-action isn't wired.
  const link = document.querySelector<HTMLElement>('.dialog-notes [data-action="store-page"]')
  link?.addEventListener('click', () => void on.action['store-page'](link, '', ''))
  await closed
}

on.toggle['store-on'] = async (_t, value, id) => {
  await run('Saving...', async () => {
    await invoke('store_set_enabled', { config: S.config, id, enabled: value === '1' })
  })
}

on.action['store-remove'] = async t => {
  const m = mine.find(x => x.id === t.dataset.id)
  if (!m || modsLocked()) return
  const kept = m.id === FASTERMP ? 'Your FasterMP name and settings stay on this PC.' : 'Settings you changed are kept in the Kerosene-backup folder.'
  if (!(await confirmDialog('Remove this mod?', `Remove ${m.name}? ${kept}`, 'Remove'))) return
  await run('Removing...', async () => {
    await invoke('store_remove', { config: S.config, id: m.id })
    notice(`${m.name} is removed.`)
  })
}

on.action['store-pack'] = async t => {
  const pack = t.dataset.which === 'shared' ? shared : packs[Number(t.dataset.which)]
  if (!pack || modsLocked()) return
  const off = mine.filter(m => pack.mods.includes(m.id) && !m.enabled).map(m => m.id)
  if (off.length) {
    await run('Switching on...', async () => {
      for (const id of off) await invoke('store_set_enabled', { config: S.config, id, enabled: true })
    })
  }
  const missing = pack.mods.filter(id => !have(id))
  if (missing.length) await install(missing, `Install ${pack.name}?`)
}

on.action['store-code'] = async () => {
  const code = (document.getElementById('mod-code') as HTMLInputElement | null)?.value ?? ''
  if (!code.trim()) return
  try {
    const [pack, others] = await invoke<[ModPack, number]>('store_read_code', { code })
    shared = pack
    sharedOthers = others
    redraw()
  } catch (error) {
    notice(error, true)
  }
}

on.action['store-share'] = async () => {
  try {
    await navigator.clipboard.writeText(await invoke<string>('store_share_code', { config: S.config, name: 'My mods' }))
    notice('Pack code copied. Friends can paste it under Packs in Hotwire, or in aVIary.')
  } catch (error) {
    notice(error, true)
  }
}

/* ---------------------------------------------------------------- the Couch layout (couch.ts) */

export interface CouchMod {
  id: string
  name: string
  by: string
  about: string
  image: string
  /** Short state under the picture, and whether it's a good one. */
  state: string
  good: boolean
  report: string
  installed: boolean
  enabled: boolean
  update: boolean
  byHand: boolean
}

export const modListState = (): { ready: boolean, error: string, total: number } => ({ ready: !!cards, error: listError, total: cards?.length ?? 0 })
export const askModList = (): void => { if (!cards && !listAsked) void loadList() }

function couchMod(c: ModCard): CouchMod {
  const got = mine.find(m => m.id === c.id)
  const inst = have(c.id)
  const v = verdict(c)
  return {
    id: c.id, name: c.name,
    by: [`by ${c.author}`, c.byHand ? '' : size(c.bytes), c.downloads ? `${count(c.downloads)} downloads` : ''].filter(Boolean).join(', '),
    about: c.summary, image: c.image ?? '',
    state: got?.update ? 'Update' : inst ? 'Installed' : v === 'works' ? 'Works' : v.startsWith('broken') ? 'Problems' : c.downloads ? `${count(c.downloads)} downloads` : '',
    good: inst || v === 'works', report: reportText(c), installed: inst, enabled: got?.enabled ?? inst, update: !!got?.update, byHand: !!c.byHand,
  }
}

/** The browser's list for some words, in the order asked for. */
export const couchBrowse = (words: string, order: 'works' | 'popular' | 'new' | 'name'): CouchMod[] => matches(words, '', order).map(couchMod)

/** What the browser or a picked file installed. */
export function couchMine(): CouchMod[] {
  return [...mine]
    .sort((a, b) => Number(a.helper) - Number(b.helper) || a.name.localeCompare(b.name))
    .map(m => {
      const c = cards?.find(x => x.id === m.id)
      return {
        id: m.id, name: m.name,
        by: [m.author ? `by ${m.author}` : '', m.ownFile ? 'from your own file' : m.version].filter(Boolean).join(', '),
        about: m.id === FASTERMP ? 'Online play. In game, F8 opens the servers.' : c?.summary ?? (m.helper ? 'A helper other mods run on.' : ''),
        image: c?.image ?? '',
        state: m.update ? 'Update' : m.waiting ? 'In VISE' : m.enabled ? 'On' : 'Off', good: m.enabled && !m.update,
        report: m.enabled && m.missing.length ? `Needs ${m.missing.map(n => n.name).join(', ')}.` : m.update ? `Version ${m.update} is out.` : '',
        installed: true, enabled: m.enabled, update: !!m.update, byHand: m.waiting,
      }
    })
}

export const modImage = (id: string): string => cards?.find(c => c.id === id)?.image ?? ''

/** The starter packs, with what's in them. */
export function couchPacks(): { which: string, name: string, about: string, mods: string[], image: string, state: 'install' | 'more' | 'off' | 'done' }[] {
  if (!packs.length) void invoke<ModPack[]>('store_packs').then(p => { packs = p; if (S.page === 'mods' && p.length) redraw() }).catch(() => undefined)
  return packs.map((p, i) => {
    const missing = p.mods.filter(id => !have(id)).length
    const off = mine.some(m => p.mods.includes(m.id) && !m.enabled)
    return { which: String(i), name: p.name, about: p.about, mods: p.mods.map(nameOf), image: p.mods.map(modImage).find(Boolean) ?? '', state: missing === p.mods.length ? 'install' : missing ? 'more' : off ? 'off' : 'done' }
  })
}
