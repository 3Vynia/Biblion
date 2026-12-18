<script lang="ts">
  // Copying, moving or renaming books' files. It shows what each file will be
  // called and where it goes before anything happens, and can be stopped.
  import { untrack } from 'svelte'
  import { open } from '@tauri-apps/plugin-dialog'
  import { api, errorMessage } from '../lib/api'
  import { confirm } from '../lib/dialog.svelte'
  import { formatBytes, formatCount } from '../lib/format'
  import { msg, tr, trn } from '../lib/i18n.svelte'
  import { library } from '../lib/library.svelte'
  import { notices } from '../lib/notice.svelte'
  import type { FileOrder, FilesPlan, FilesReport, FileTask } from '../lib/types'
  import Select from './Select.svelte'
  import Sheet from './Sheet.svelte'

  let { task, ids, onclose }: { task: FileTask; ids: number[]; onclose: () => void } = $props()

  const NAMES: { value: FileOrder['naming']; label: string }[] = [
    { value: 'keep', label: msg('Keep their names') },
    { value: 'title_author', label: msg('Title - Author') },
    { value: 'author_title', label: msg('Author - Title') },
    { value: 'series_title', label: msg('Series 01 - Title') },
  ]
  const LAYOUTS: { value: FileOrder['layout']; label: string }[] = [
    { value: 'none', label: msg('All together') },
    { value: 'author', label: msg('A folder for each author') },
    { value: 'author_series', label: msg('Author › Series') },
  ]

  let folder = $state<string | null>(null)
  let naming = $state<FileOrder['naming']>(untrack(() => (task === 'rename' ? 'title_author' : 'keep')))
  let layout = $state<FileOrder['layout']>('none')
  let plan = $state.raw<FilesPlan | null>(null)
  let error = $state<string | null>(null)
  let running = $state<{ done: number; total: number } | null>(null)
  let stopping = $state(false)
  let round = 0

  const order = $derived<FileOrder>({ task, books: ids, folder, naming, layout })
  const ready = $derived(task === 'rename' || !!folder)

  $effect(() => {
    const o = order
    if (!ready) return
    const mine = ++round
    plan = null
    error = null
    api
      .filesPlan(o)
      .then((p) => mine === round && (plan = p))
      .catch((e) => mine === round && (error = errorMessage(e)))
  })

  const heading = $derived(
    task === 'copy' ? trn(ids.length, 'Copy {n} book', 'Copy {n} books') : task === 'move' ? trn(ids.length, 'Move {n} book', 'Move {n} books') : trn(ids.length, 'Rename {n} file', 'Rename {n} files'),
  )
  const about = $derived(
    task === 'copy'
      ? tr('To another folder, a USB drive or a reader. Your library stays as it is.')
      : task === 'move'
        ? tr('To another folder of your library. Progress, notes and collections go with them.')
        : tr('The files get a tidy name from their details. Progress, notes and collections stay.'),
  )
  const action = $derived(!plan ? '' : task === 'copy' ? trn(plan.total, 'Copy {n} file', 'Copy {n} files') : task === 'move' ? trn(plan.total, 'Move {n} file', 'Move {n} files') : trn(plan.total, 'Rename {n} file', 'Rename {n} files'))

  const name = (p: string) => p.split(/[\\/]/).pop()!
  /** The new place, from the chosen folder on. */
  const inside = (p: string) => (folder && p.startsWith(folder) ? p.slice(folder.length + 1) : name(p))

  async function choose() {
    const picked = await open({ directory: true, multiple: false, title: task === 'copy' ? tr('Where to copy the books') : tr('Where to move the books') })
    if (typeof picked === 'string') folder = picked
  }

  async function tell(r: FilesReport, text: string, undo?: () => void) {
    notices.say(r.cancelled ? `${text}. ${tr('Stopped')}` : text, undo && r.done ? { label: tr('Undo'), run: undo } : undefined)
    if (r.failed.length)
      await confirm({
        title: trn(r.failed.length, '{n} file stayed as it was', '{n} files stayed as they were'),
        message: r.failed.slice(0, 5).map(([p, why]) => `${name(p)}: ${errorMessage(why)}`).join('\n'),
        confirmLabel: 'OK',
      })
  }

  async function undo() {
    try {
      const r = await api.filesUndo()
      library.changed()
      await tell(r, trn(r.done, '{n} file back as it was', '{n} files back as they were'))
    } catch (e) {
      notices.say(errorMessage(e))
    }
  }

  async function run() {
    if (!plan?.total) return
    running = { done: 0, total: plan.total }
    try {
      const r = await api.filesRun($state.snapshot(order) as FileOrder, (done, total) => (running = { done, total }))
      // Read before closing: the props are gone with the window.
      const copied = task === 'copy'
      const text = copied ? trn(r.done, '{n} file copied', '{n} files copied') : task === 'move' ? trn(r.done, '{n} file moved', '{n} files moved') : trn(r.done, '{n} file renamed', '{n} files renamed')
      if (!copied) library.changed()
      onclose()
      await tell(r, text, copied ? undefined : undo)
    } catch (e) {
      error = errorMessage(e)
    } finally {
      running = null
      stopping = false
    }
  }

  function stop() {
    stopping = true
    void api.filesCancel()
  }
</script>

<Sheet icon={task === 'copy' ? 'copy' : task === 'move' ? 'folder' : 'text'} title={heading} subtitle={about} onclose={() => !running && onclose()}>
  {#if task !== 'rename'}
    <div class="to">
      <span class="path" class:empty={!folder} title={folder}>{folder ?? tr('No folder chosen yet')}</span>
      <button class:primary={!folder} onclick={choose} disabled={!!running}>{folder ? tr('Change…') : tr('Choose a folder…')}</button>
    </div>
  {/if}
  <div class="choices">
    <div class="choice">
      <span>{tr('File names')}</span>
      <Select label={tr('File names')} value={naming} options={NAMES.filter((n) => task !== 'rename' || n.value !== 'keep').map((n) => ({ ...n, label: tr(n.label) }))} onchange={(v) => (naming = v)} disabled={!!running} />
    </div>
    {#if task !== 'rename'}
      <div class="choice">
        <span>{tr('Folders||made inside')}</span>
        <Select label={tr('Folders||made inside')} value={layout} options={LAYOUTS.map((l) => ({ ...l, label: tr(l.label) }))} onchange={(v) => (layout = v)} disabled={!!running} />
      </div>
    {/if}
  </div>

  {#if error}
    <p class="error" role="alert">{error}</p>
  {:else if ready && !plan}
    <p class="hint">{tr('Looking at the files…')}</p>
  {:else if plan}
    {#if plan.steps.length}
      <ul aria-label={tr('What will change')}>
        {#each plan.steps as s (s.id)}
          <li>
            <span class="old" title={s.from}>{name(s.from)}</span>
            <span class="new" title={s.to}><bdi>{inside(s.to)}</bdi></span>
          </li>
        {/each}
        {#if plan.total > plan.steps.length}<li class="rest">{trn(plan.total - plan.steps.length, 'and {n} more', 'and {n} more')}</li>{/if}
      </ul>
    {/if}
    <p class="hint">
      {[
        plan.total ? `${trn(plan.total, '{n} file', '{n} files')} · ${formatBytes(plan.bytes)}` : tr('There is nothing to change.'),
        plan.same ? trn(plan.same, '{n} is already so', '{n} are already so') : '',
        plan.missing ? trn(plan.missing, '{n} file is not there', '{n} files are not there') : '',
      ]
        .filter(Boolean)
        .join(' · ')}
    </p>
  {/if}

  {#snippet footer()}
    {#if running}
      <div class="progress" role="progressbar" aria-valuemin="0" aria-valuemax={running.total} aria-valuenow={running.done}><div style:width="{(running.done / Math.max(1, running.total)) * 100}%"></div></div>
      <span class="hint">{formatCount(running.done)} / {formatCount(running.total)}</span>
      <button onclick={stop} disabled={stopping}>{stopping ? tr('Stopping…') : tr('Stop')}</button>
    {:else}
      <button onclick={onclose}>{tr('Cancel')}</button>
      <button class="primary" disabled={!plan?.total} onclick={run}>{plan?.total ? action : tr('Nothing to do')}</button>
    {/if}
  {/snippet}
</Sheet>

<style>
  .to {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 10px 10px 14px;
    border: 1px solid var(--border);
    border-radius: 12px;
  }

  .path {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
    font-family: var(--mono, monospace);
    font-size: 12.5px;
  }

  .path.empty {
    color: var(--muted);
    font-family: inherit;
  }

  .choices {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: 14px;
  }

  .choice {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 12.5px;
    font-weight: 600;
  }

  ul {
    max-height: 260px;
    margin: 0;
    padding: 4px 14px;
    overflow-y: auto;
    border: 1px solid var(--border);
    border-radius: 12px;
    list-style: none;
  }

  li {
    display: flex;
    flex-direction: column;
    gap: 1px;
    padding: 7px 0;
    font-size: 12.5px;
  }

  li + li {
    border-top: 1px solid var(--border);
  }

  .old {
    color: var(--muted);
    overflow-wrap: anywhere;
  }

  .new {
    overflow-wrap: anywhere;
    font-weight: 600;
  }

  .rest,
  .hint {
    margin: 0;
    color: var(--muted);
    font-size: 12.5px;
  }

  .error {
    margin: 0;
  }

  .progress {
    flex: 1;
    height: 6px;
    overflow: hidden;
    border-radius: 3px;
    background: var(--surface-2);
  }

  .progress div {
    height: 100%;
    background: var(--accent);
    transition: width 200ms ease;
  }
</style>
