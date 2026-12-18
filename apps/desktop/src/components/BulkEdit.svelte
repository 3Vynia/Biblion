<script lang="ts">
  // The same details for many books at once. What is left empty stays as each
  // book has it, so nothing changes by accident.
  import { api, errorMessage } from '../lib/api'
  import { confirm } from '../lib/dialog.svelte'
  import { formatList, tr, trn } from '../lib/i18n.svelte'
  import { library } from '../lib/library.svelte'
  import { notices } from '../lib/notice.svelte'
  import type { BulkEdit } from '../lib/types'
  import ChipInput from './ChipInput.svelte'
  import Sheet from './Sheet.svelte'

  let { ids, onclose }: { ids: number[]; onclose: () => void } = $props()

  let authors = $state<string[]>([])
  let series = $state('')
  let noSeries = $state(false)
  let from = $state('')
  let language = $state('')
  let publisher = $state('')
  let add = $state<string[]>([])
  let remove = $state<string[]>([])
  let saving = $state(false)
  let error = $state<string | null>(null)

  const first = $derived(from.trim() === '' ? null : Number(from.replace(',', '.')))
  const numberOk = $derived(first === null || (Number.isFinite(first) && first >= 0))
  const changes = $derived(
    [
      authors.length > 0 && tr('authors'),
      (noSeries || series.trim() || first !== null) && tr('series||one'),
      language.trim() && tr('language'),
      publisher.trim() && tr('publisher'),
      (add.length > 0 || remove.length > 0) && tr('subjects'),
    ].filter((x): x is string => !!x),
  )

  async function save() {
    if (!changes.length || !numberOk || saving) return
    const ok = await confirm({
      title: trn(ids.length, 'Change {n} book?', 'Change {n} books?'),
      message: tr('Their {list} will change in Biblion. The files stay as they are, and the changes are kept after a rescan and in backups.', { list: formatList(changes) }),
      confirmLabel: tr('Save changes'),
    })
    if (!ok) return
    const edit: BulkEdit = { add_tags: add, remove_tags: remove }
    if (authors.length) edit.authors = authors
    if (noSeries) edit.series = ''
    else {
      if (series.trim()) edit.series = series.trim()
      if (first !== null) edit.number_from = first
    }
    if (language.trim()) edit.language = language.trim()
    if (publisher.trim()) edit.publisher = publisher.trim()
    saving = true
    error = null
    try {
      const changed = await api.editBooks(ids, edit)
      library.changed()
      notices.say(trn(changed, '{n} book changed', '{n} books changed'))
      onclose()
    } catch (e) {
      error = errorMessage(e)
    } finally {
      saving = false
    }
  }

  async function close() {
    if (saving) return
    if (changes.length && !(await confirm({ title: tr('Discard your changes?'), message: tr('The books keep the details they had.'), confirmLabel: tr('Discard'), danger: true }))) return
    onclose()
  }
</script>

<Sheet icon="edit" title={trn(ids.length, 'Edit {n} book', 'Edit {n} books')} subtitle={tr('What you leave empty stays as each book has it.')} onclose={close}>
  <div class="grid">
    <div class="wide field">
      <span>{tr('Authors')} <small>{tr('Replace the ones they have')}</small></span>
      <ChipInput label={tr('Authors')} values={authors} commaAdds={false} placeholder={tr('Add an author')} onchange={(v) => (authors = v)} />
    </div>
    <label>
      <span>{tr('Series||one')}</span>
      <input bind:value={series} disabled={noSeries} spellcheck="false" />
    </label>
    <label class:invalid={!numberOk}>
      <span>{tr('Number them from')}</span>
      <input bind:value={from} disabled={noSeries} inputmode="decimal" placeholder="1" />
    </label>
    <p class="wide hint">{tr('They are numbered in the order you selected them.')}</p>
    <label class="wide check">
      <input type="checkbox" bind:checked={noSeries} />
      {tr('Take them out of their series')}
    </label>
    <div class="wide field">
      <span>{tr('Add subjects')}</span>
      <ChipInput label={tr('Add subjects')} values={add} placeholder={tr('Horror, Manhwa, Fantasy…')} onchange={(v) => (add = v)} />
    </div>
    <div class="wide field">
      <span>{tr('Remove subjects')}</span>
      <ChipInput label={tr('Remove subjects')} values={remove} onchange={(v) => (remove = v)} />
    </div>
    <label>
      <span>{tr('Language')}</span>
      <input bind:value={language} placeholder={tr('en, es, ja…')} spellcheck="false" />
    </label>
    <label>
      <span>{tr('Publisher')}</span>
      <input bind:value={publisher} spellcheck="false" />
    </label>
  </div>
  {#if error}<p class="error">{error}</p>{/if}

  {#snippet footer()}
    <button onclick={close}>{tr('Cancel')}</button>
    <button class="primary" disabled={!changes.length || !numberOk || saving} onclick={save}>{saving ? tr('Saving…') : tr('Save changes…')}</button>
  {/snippet}
</Sheet>

<style>
  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 13px 14px;
  }

  .wide {
    grid-column: 1 / -1;
  }

  label,
  .field {
    display: flex;
    flex-direction: column;
    gap: 5px;
    min-width: 0;
    font-size: 12.5px;
    font-weight: 600;
  }

  small {
    color: var(--muted);
    font-weight: 400;
  }

  input:not([type='checkbox']) {
    min-width: 0;
    padding: 9px 11px;
    border: 1px solid var(--border);
    border-radius: 9px;
    background: var(--surface);
    color: var(--text);
    font-weight: 400;
  }

  .field :global(input),
  .field :global(.chip) {
    font-weight: 400;
  }

  .invalid input {
    border-color: var(--danger);
  }

  .hint {
    margin: -6px 0 0;
    color: var(--muted);
    font-size: 12px;
  }

  .check {
    flex-direction: row;
    align-items: center;
    gap: 9px;
    font-weight: 400;
  }

  .check input {
    accent-color: var(--accent);
  }

  .error {
    margin: 0;
  }
</style>
