<script lang="ts">
  import Select from './Select.svelte'
  // Free dictionaries to download from Wiktionary and FreeDict, by language.
  import { i18n, msg, tr, trn } from '../lib/i18n.svelte'
  import { openUrl } from '@tauri-apps/plugin-opener'
  import { confirm } from '../lib/dialog.svelte'
  import { dictionaries as store, offerState } from '../lib/dictionaries.svelte'
  import { formatBytes, languageName } from '../lib/format'
  import type { DictionaryOffer } from '../lib/types'
  import { downloads } from '../lib/downloads.svelte'
  import DownloadProgress from './DownloadProgress.svelte'
  import Icon from './Icon.svelte'

  // Some old languages and dialects have no name here: their source's will do.
  const named = $derived(new Map(store.offers.filter((o) => o.name).map((o) => [o.from, o.name!])))
  const nameOf = (code: string) => {
    if (code === 'simple') return tr('Simple English')
    const name = languageName(code)
    return name.toLowerCase() === code ? (named.get(code) ?? code) : name
  }
  const byName = (codes: string[]) =>
    [...new Set(codes)].map((code) => ({ code, name: nameOf(code) })).sort((a, b) => a.name.localeCompare(b.name))

  // Each list only has languages that go with the other choice.
  const froms = $derived(byName(store.offers.filter((o) => !store.to || o.to === store.to || o.from === store.from).map((o) => o.from)))
  const tos = $derived(byName(store.offers.filter((o) => !store.from || o.from === store.from || o.to === store.to).map((o) => o.to)))

  const shown = $derived(
    store.offers
      .filter((o) => (!store.from || o.from === store.from) && (!store.to || o.to === store.to))
      .map((o) => ({ ...o, fromName: nameOf(o.from), toName: nameOf(o.to), state: offerState(o, store.installed) }))
      .sort((a, b) => rank(a) - rank(b) || a.fromName.localeCompare(b.fromName) || a.toName.localeCompare(b.toName) || b.words - a.words),
  )

  /** The reader's language first, then what is explained in it, then each in its own. */
  const rank = (o: DictionaryOffer) => (o.to === i18n.language ? (o.from === o.to ? 0 : 1) : o.from === o.to ? 2 : 3)

  // Hundreds of rows at once are slow to draw: more come when asked for.
  const STEP = 60
  let limit = $state(STEP)
  $effect(() => {
    void [store.from, store.to]
    limit = STEP
  })

  let turnError = $state(false)

  async function turnOn() {
    turnError = false
    try {
      await store.set(true)
      await store.see()
    } catch {
      turnError = true
    }
  }

  async function update(o: DictionaryOffer & { fromName: string; toName: string }, name: string) {
    const ok = await confirm({
      title: tr('Update {from} → {to}?', { from: o.fromName, to: o.toName }),
      message: tr('The new edition ({edition}) is downloaded and takes the place of the one you have.', { edition: o.edition }),
      confirmLabel: tr('Update'),
    })
    if (ok) void store.get(o, name)
  }

  const TERMS: Record<string, { url: string; title: string }> = {
    'CC BY-SA': { url: 'https://creativecommons.org/licenses/by-sa/4.0/', title: msg('Free to use and share, with credit') },
    'GNU GPL': { url: 'https://www.gnu.org/licenses/gpl-3.0.html', title: msg('Free to use, change and share') },
    'GNU FDL': { url: 'https://www.gnu.org/licenses/fdl-1.3.html', title: msg('Free to use, change and share') },
  }
</script>

{#if !store.enabled}
  <div class="off">
    <span class="sign" aria-hidden="true"><Icon name="define" size={22} /></span>
    <div>
      <p>{tr('Choose a language and Biblion installs the dictionary for you. After that, it works offline.')}</p>
      <p class="muted">{tr('They are made from Wiktionary (by the project wiktionary_stardict, kept on GitHub and Hugging Face) and by FreeDict. These sites only see which dictionary you download, and nothing about you or your books.')}</p>
      <button class="primary" onclick={turnOn}>{tr('Turn on downloads')}</button>
      {#if turnError}<p class="error">{tr('The setting could not be saved.')}</p>{/if}
    </div>
  </div>
{:else if !store.offers.length}
  <div class="start">
    <p>{tr('More than a thousand dictionaries: Spanish explained in Spanish, English in English, and between hundreds of languages.')}</p>
    <button class="primary" onclick={() => store.see()} disabled={store.loading}>
      {#if store.loading}<span class="spinner"></span>{/if}
      {store.loading ? tr('Getting the list…') : tr('See the dictionaries')}
    </button>
  </div>
{:else}
  <div class="filters">
    <div class="pick">
      <span>{tr('Words in')}</span>
      <Select label={tr('Words in')} value={store.from} options={[{ value: '', label: tr('Any language') }, ...froms.map((l) => ({ value: l.code, label: l.name }))]} onchange={(v) => (store.from = v)} />
    </div>
    <span class="arrow" aria-hidden="true"><Icon name="arrowRight" size={16} /></span>
    <div class="pick">
      <span>{tr('Explained in')}</span>
      <Select label={tr('Explained in')} value={store.to} options={[{ value: '', label: tr('Any language') }, ...tos.map((l) => ({ value: l.code, label: l.name }))]} onchange={(v) => (store.to = v)} />
    </div>
    <span class="count">{trn(shown.length, '{n} dictionary', '{n} dictionaries')}</span>
  </div>
  <ul>
    {#each shown.slice(0, limit) as o (o.id)}
      {@const active = downloads.items.find((d) => d.kind === 'dictionary' && d.id === o.id && d.state !== 'done')}
      {@const name = o.from === o.to ? o.fromName : `${o.fromName} → ${o.toName}`}
      <li>
        <div class="what">
          <strong>{name}</strong>
          <span class="facts">
            <span>{o.source}</span>
            <span>{trn(o.words, '{n} word', '{n} words')}</span>
            <span>{formatBytes(o.size)}</span>
            {#if o.licence && TERMS[o.licence]}
              <button class="link" title={tr(TERMS[o.licence].title)} onclick={() => openUrl(TERMS[o.licence!].url)}>{o.licence}</button>
            {/if}
          </span>
          {#if active}
            <DownloadProgress item={active} />
          {/if}
        </div>
        {#if active}
          <!-- Its buttons go with the progress. -->
        {:else if o.state === 'installed'}
          <span class="done"><Icon name="check" size={15} strokeWidth={2.5} /> {tr('Installed')}</span>
        {:else if o.state === 'older'}
          <button onclick={() => update(o, name)}>{tr('Update')}</button>
        {:else}
          <button aria-label={tr('Download {from} → {to}', { from: o.fromName, to: o.toName })} onclick={() => store.get(o, name)}>{tr('Download')}</button>
        {/if}
      </li>
    {:else}
      <li class="muted">{tr('There is no dictionary between these two languages.')}</li>
    {/each}
  </ul>
  {#if shown.length > limit}
    <button class="more" onclick={() => (limit += STEP)}>{tr('Show more')}</button>
  {/if}
{/if}
{#if store.error}<p class="error" role="alert">{store.error}</p>{/if}

<style>
  p {
    max-width: 70ch;
    margin: 0 0 8px;
    line-height: 1.5;
  }

  .off {
    display: flex;
    gap: 16px;
    padding: 18px 0;
  }

  .off .muted {
    margin-bottom: 14px;
    font-size: 13px;
  }

  .sign {
    display: grid;
    place-items: center;
    flex-shrink: 0;
    width: 46px;
    height: 46px;
    border-radius: 13px;
    color: var(--accent);
    background: var(--accent-soft);
  }

  .start {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 14px 0;
  }

  .start p {
    margin: 0;
  }

  button {
    border-radius: 9px;
    white-space: nowrap;
  }

  .start button {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }

  .spinner {
    width: 13px;
    height: 13px;
    border: 2px solid currentColor;
    border-top-color: transparent;
    border-radius: 50%;
    animation: spin 800ms linear infinite;
  }

  @keyframes spin {
    to {
      rotate: 1turn;
    }
  }

  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 12px;
    padding: 16px 0 14px;
  }

  .pick {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 12.5px;
    color: var(--muted);
  }

  .pick :global(.select) {
    width: 200px;
  }

  .arrow {
    padding-bottom: 8px;
    color: var(--muted);
    line-height: 0;
  }

  .count {
    margin-left: auto;
    padding-bottom: 8px;
    font-size: 12.5px;
    color: var(--muted);
  }

  ul {
    max-height: 420px;
    margin: 0 -20px;
    padding: 0 20px;
    overflow-y: auto;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 11px 0;
    border-top: 1px solid var(--border);
  }

  .what {
    flex: 1;
    min-width: 0;
  }

  .what strong {
    font-weight: 600;
  }

  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 14px;
    margin-top: 2px;
    font-size: 12.5px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }

  .link {
    padding: 0;
    border: none;
    background: none;
    color: inherit;
    font-size: inherit;
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .link:hover:not(:disabled) {
    background: none;
    color: var(--accent);
  }

  .done {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 4px;
    font-size: 13px;
    font-weight: 600;
    color: var(--accent);
  }

  .more {
    display: block;
    margin: 12px auto 0;
  }
</style>
