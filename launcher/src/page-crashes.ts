/* ============================================================================
 * Crash catcher: the "game crashed" window and the Tools page's crash reports
 * (crashes.rs).
 * ============================================================================ */
import { invoke } from '@tauri-apps/api/core'
import { S, confirmDialog, esc, notice, on, redraw, row } from './core'
import type { CrashInfo, CrashOverview } from './types'

let overview: CrashOverview | null = null

export async function loadCrashes(): Promise<void> {
  try {
    overview = await invoke<CrashOverview>('crash_overview')
  } catch {
    overview = null
  }
  if (S.page === 'tools') redraw()
}

function played(seconds: number): string {
  if (seconds < 60) return `${seconds} s`
  if (seconds < 3600) return `${Math.floor(seconds / 60)} min`
  return `${Math.floor(seconds / 3600)} h ${Math.floor(seconds / 60) % 60} min`
}

function when(unix: number): string {
  return new Date(unix * 1000).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' })
}

async function openReport(id: string): Promise<void> {
  try {
    await invoke('open_folder', { config: S.config, which: `crash:${id}` })
  } catch (error) {
    notice(error, true)
  }
}

/** The window shown when a Play run crashes. */
export function showCrash(crash: CrashInfo): void {
  void loadCrashes()
  document.querySelector('.dialog-back.crash')?.remove()
  const back = document.createElement('div')
  back.className = 'dialog-back crash'
  const steps = crash.steps.map(s => `<li>${esc(s)}</li>`).join('')
  back.innerHTML = `<div class="dialog crash-dialog" role="alertdialog" aria-modal="true" aria-labelledby="crash-h">
      <h3 id="crash-h">The game crashed</h3>
      <div class="small">After ${played(crash.playedSeconds)} of play${crash.code ? ` · crash code ${esc(crash.code)}` : ''}${crash.recent > 1 ? ` · ${crash.recent} crashes in the last hour` : ''}</div>
      <div class="crash-what"><b>What happened</b><p>${esc(crash.diagnosis)}</p></div>
      <div class="crash-what"><b>What to try</b><ol>${steps}</ol></div>
      <div class="small">A crash report is saved${crash.hasDump ? ', with a crash dump' : ''}. It holds your logs, settings and key file; your Windows user name is hidden.</div>
      <div class="hstack" style="margin-top:14px;flex-wrap:wrap">
        <button class="btn" data-r="report">Report this crash</button>
        <button class="btn" data-r="copy">Copy summary</button>
        <button class="btn" data-r="open">Open report</button>
        <span style="flex:1"></span>
        <button class="btn" data-r="close">Close</button>
        <button class="btn primary" data-r="play"${S.ready ? '' : ' disabled'}>Play again</button>
      </div>
    </div>`
  const done = () => {
    back.remove()
    document.removeEventListener('keydown', onKey, true)
  }
  const onKey = (e: KeyboardEvent) => {
    if (e.key === 'Escape') { e.preventDefault(); done() }
  }
  back.addEventListener('click', async e => {
    const b = (e.target as HTMLElement).closest<HTMLButtonElement>('button[data-r]')
    if (!b) { if (e.target === back) done(); return }
    switch (b.dataset.r) {
      case 'copy':
        try {
          await navigator.clipboard.writeText(crash.summary)
          notice('Crash summary copied.')
        } catch {
          notice('Couldn\'t copy. Open the report and use summary.txt instead.', true)
        }
        break
      case 'open': await openReport(crash.id); break
      case 'report': await reportBug(crash.id); break
      case 'play': done(); on.action.play?.(b, '', ''); break
      default: done()
    }
  })
  document.addEventListener('keydown', onKey, true)
  document.body.appendChild(back)
  back.querySelector<HTMLButtonElement>('button[data-r="play"]:not([disabled])')?.focus()
}

export function renderCrashSection(): string {
  const head = '<div class="section-h">Crash reports</div>'
  if (!overview) return `${head}<div class="card empty">Loading…</div>`
  const st = overview.stability
  const rate = st.perHour == null
    ? (st.hours > 0 ? 'Crashes per hour shows after half an hour of play.' : 'Nothing played yet.')
    : `<b>${st.perHour.toFixed(2)}</b> crashes per hour`
  const figure = row(
    `Last ${st.days} days`,
    `${st.sessions} session${st.sessions === 1 ? '' : 's'}, ${st.hours.toFixed(1)} h played, ${st.crashes} crash${st.crashes === 1 ? '' : 'es'}. PortWatch scores stability by crashes per hour.`,
    `<span class="small">${rate}</span>`,
  )
  const list = overview.reports.length
    ? overview.reports.slice(0, 5).map(r => row(
      when(r.time) + (r.code ? ` · ${r.code}` : ''),
      r.diagnosis || 'No diagnosis.',
      `<button class="btn sm" data-action="crash-open" data-id="${esc(r.id)}">Open</button>`,
    )).join('')
    : '<div class="card empty">No crashes recorded. When the game crashes, its report shows up here.</div>'
  return `${head}
    <div class="small" style="margin:-4px 0 10px">Hotwire saves a report each time the game crashes: what happened, what to try, logs, settings and a crash dump. The newest ten are kept.</div>
    ${figure}
    ${list}
    <div class="hstack" style="margin-top:10px">
      <button class="btn sm primary" data-action="report-bug">Report a bug</button>
      <button class="btn sm" data-action="open-folder" data-which="crashes">Open folder</button>
      ${overview.reports.length || st.sessions ? '<button class="btn sm ghost" data-action="crash-clear">Delete reports and history</button>' : ''}
    </div>`
}

/** Saves a report zip (or uses a crash report's), shows it in Explorer and opens GitHub's bug form, filled in. */
export async function reportBug(crash?: string): Promise<void> {
  try {
    const r = await invoke<{ zip: string, url: string, opened: boolean }>('report_bug', { config: S.config, crash: crash ?? null })
    if (r.opened) {
      notice('The bug form is open in your browser, and the report zip is selected in Explorer. Drag the zip into the form and say what happened.')
    } else {
      let copied = false
      try { await navigator.clipboard.writeText(r.url); copied = true } catch { /* clipboard blocked */ }
      notice(copied
        ? 'Your browser did not open, so the bug form link is copied. Paste it into your browser, then drag in the report zip that is selected in Explorer.'
        : `Your browser did not open. Go to ${r.url.split('?')[0]} and drag in the report zip that is selected in Explorer.`, !copied)
    }
  } catch (error) {
    notice(error, true)
  }
}

on.action['report-bug'] = () => reportBug()
on.action['crash-open'] = t => openReport(t.dataset.id ?? '')

on.action['crash-clear'] = async () => {
  if (!(await confirmDialog('Delete crash reports', 'Deletes every saved crash report and the play history, so the crashes-per-hour figure starts over.', 'Delete'))) return
  try {
    overview = await invoke<CrashOverview>('crash_clear')
    notice('Crash reports deleted.')
  } catch (error) {
    notice(error, true)
  }
  redraw()
}
