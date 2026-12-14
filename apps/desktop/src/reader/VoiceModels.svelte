<script lang="ts">
  // The models that can read aloud, side by side: what each one is good at,
  // what it asks for, and its download.
  import { openUrl } from '@tauri-apps/plugin-opener'
  import DownloadProgress from '../components/DownloadProgress.svelte'
  import Icon from '../components/Icon.svelte'
  import { confirm } from '../lib/dialog.svelte'
  import { downloads } from '../lib/downloads.svelte'
  import { formatBytes, languageName } from '../lib/format'
  import { formatNumber, i18n, msg, tr } from '../lib/i18n.svelte'
  import { ENGINES, type Engine, type EngineId } from '../lib/narrator/catalog'
  import { narrator } from '../lib/narrator/narrator.svelte'
  import { voiceLanguage } from '../lib/narrator/settings'
  import { voices } from '../lib/narrator/voices.svelte'

  interface Props {
    chosen: EngineId
    /** The language wanted now: the book's, or the app's. */
    lang?: string
    onpick: (id: EngineId) => void
  }

  let { chosen, lang, onpick }: Props = $props()

  const wanted = $derived(lang ?? voiceLanguage(i18n.locale) ?? 'en')
  // The language to download, when each comes apart.
  let picked = $state<string | null>(null)

  const packOf = (e: Engine) => e.packs.find((p) => p.id === picked) ?? e.packs.find((p) => p.langs.includes(wanted)) ?? e.packs[0]
  const sizeOf = (pack: string) => formatBytes(voices.packs?.find((p) => p.id === pack)?.size ?? 0)
  const titleOf = (e: Engine, pack: string) => (e.packs.length > 1 ? `${e.name} (${languageName(e.packs.find((p) => p.id === pack)!.langs[0])})` : e.name)

  const METERS = [
    ['clarity', msg('Clarity')],
    ['speed', msg('Speed')],
    ['light', msg('Lightness')],
  ] as const

  const languagesOf = (e: Engine) => {
    const all = [...new Set(e.packs.flatMap((p) => p.langs))]
    return all.length > 5 ? tr('{n} languages', { n: all.length }) : all.map((l) => languageName(l)).join(', ')
  }

  async function remove(e: Engine, pack: string) {
    const ok = await confirm({
      title: tr('Remove “{name}”?', { name: titleOf(e, pack) }),
      message: tr('They free {size} on this computer. To listen again, they have to be downloaded again.', { size: sizeOf(pack) }),
      confirmLabel: tr('Remove voices'),
      danger: true,
    })
    if (!ok) return
    narrator.stop()
    await voices.remove(pack)
  }
</script>

<div class="models">
  {#each ENGINES as e (e.id)}
    {@const pack = packOf(e)}
    {@const here = voices.has(pack.id)}
    {@const ready = voices.ready(e.id)}
    {@const item = downloads.items.find((d) => d.kind === 'voice' && d.state !== 'done' && e.packs.some((p) => p.id === d.id))}
    {@const on = ready && chosen === e.id}
    <article class:on aria-label={e.name}>
      <header>
        <div>
          <h4>{e.name}</h4>
          <span class="by">{tr('by {author}', { author: e.by })}</span>
        </div>
        {#if on}
          <span class="using"><Icon name="check" size={13} strokeWidth={3} /> {tr('In use')}</span>
        {:else if ready}
          <button class="use" aria-label={tr('Use {name}', { name: e.name })} onclick={() => onpick(e.id)}>{tr('Use')}</button>
        {/if}
      </header>
      <p>{tr(e.what)}</p>
      <dl>
        {#each METERS as [key, label] (key)}
          <dt>{tr(label)}</dt>
          <dd title={key === 'speed' ? tr('{n} seconds of voice in each second', { n: formatNumber(e.times) }) : key === 'light' ? tr('{n} MB of memory while it speaks', { n: e.memory }) : undefined}>
            <span class="meter" role="img" aria-label={tr('{n} out of 5', { n: e[key] })}>{#each { length: 5 }, i}<i class:full={i < e[key]}></i>{/each}</span>
          </dd>
        {/each}
      </dl>
      <p class="facts">
        <span>{languagesOf(e)}</span>
        <span>{tr('{n} MB of memory', { n: e.memory })}</span>
        {#if voices.measured[e.id]}<span class="yours">{tr('Here: {n}× the speed of the voice', { n: formatNumber(Math.round(voices.measured[e.id]! * 10) / 10) })}</span>{/if}
      </p>

      {#if item}
        <DownloadProgress {item} />
      {:else}
        <div class="get">
          {#if e.packs.length > 1}
            <select aria-label={tr('Language')} value={pack.id} onchange={(ev) => (picked = ev.currentTarget.value)}>
              {#each e.packs as p (p.id)}<option value={p.id}>{languageName(p.langs[0])}{voices.has(p.id) ? ' ✓' : ''}</option>{/each}
            </select>
          {/if}
          {#if here}
            <button class="quiet" aria-label={tr('Remove “{name}”', { name: titleOf(e, pack.id) })} onclick={() => remove(e, pack.id)}><Icon name="trash" size={14} /> {tr('Remove ({size})', { size: sizeOf(pack.id) })}</button>
          {:else if voices.enabled}
            <button class="download" aria-label={tr('Download {name}', { name: titleOf(e, pack.id) })} onclick={() => voices.download(pack.id, titleOf(e, pack.id))}><Icon name="save" size={15} /> {tr('Download ({size})', { size: sizeOf(pack.id) })}</button>
          {/if}
          <button class="link" onclick={() => openUrl(e.licence.url)}>{e.licence.name}</button>
        </div>
      {/if}
    </article>
  {/each}
</div>
<p class="fair">{tr('These voices are artificial. They are free to use, but never to deceive, to harm or to pass for someone.')}</p>

<style>
  .models {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(230px, 1fr));
    gap: 12px;
    margin-bottom: 10px;
  }

  .fair {
    margin-bottom: 18px;
    font-size: 12px;
    color: var(--r-muted);
  }

  article {
    display: flex;
    flex-direction: column;
    gap: 11px;
    padding: 15px;
    border: 1px solid var(--r-border);
    border-radius: 14px;
    background: var(--r-bg);
    transition: border-color 180ms ease;
  }

  article.on {
    border-color: var(--r-link);
    background: color-mix(in srgb, var(--r-link) 8%, var(--r-bg));
  }

  header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 8px;
  }

  h4 {
    margin: 0;
    font-size: 16px;
    font-weight: 600;
  }

  p {
    margin: 0;
    font-size: 13px;
    line-height: 1.45;
  }

  .by,
  .facts,
  dt {
    font-size: 12px;
    color: var(--r-muted);
  }

  .using {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 4px 0;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--r-link);
    white-space: nowrap;
  }

  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    align-items: center;
    gap: 6px 12px;
    margin: 0;
  }

  dd {
    margin: 0;
  }

  .meter {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    gap: 3px;
  }

  .meter i {
    height: 5px;
    border-radius: 3px;
    background: color-mix(in srgb, var(--r-fg) 13%, transparent);
  }

  .meter .full {
    background: var(--r-link);
  }

  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 3px 12px;
    margin-bottom: auto;
  }

  .yours {
    color: var(--r-link);
  }

  .get {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 7px;
  }

  button:not(.link) {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    padding: 7px 12px;
    border: 1px solid var(--r-border);
    border-radius: 9px;
    background: transparent;
    color: var(--r-fg);
    font-size: 13px;
  }

  button:not(.link):hover {
    border-color: var(--r-link);
  }

  .get .download {
    flex: 1;
    border-color: transparent;
    background: var(--r-link);
    color: var(--r-bg);
    font-weight: 600;
    white-space: nowrap;
  }

  .get .quiet {
    border-color: transparent;
    padding-left: 0;
    color: var(--r-muted);
  }

  .link {
    margin-left: auto;
    padding: 0;
    border: none;
    background: none;
    color: var(--r-muted);
    font-size: 12px;
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  select {
    border-color: var(--r-border);
    background: var(--r-bg);
    color: var(--r-fg);
    font-size: 13px;
  }
</style>
