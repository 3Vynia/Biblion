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
    <article class:on class:ready aria-label={e.name}>
      <div class="main">
        <span class="mark" aria-hidden="true">{#if on}<Icon name="check" size={15} strokeWidth={3} />{:else}{e.name.slice(0, 1)}{/if}</span>
        <div class="text">
          <div class="title">
            <h4>{e.name}</h4>
            <span class="by">{tr('by {author}', { author: e.by })}</span>
          </div>
          <p>{tr(e.what)}</p>
          <p class="facts">
            <span>{languagesOf(e)}</span>
            <span>{tr('{n} MB of memory', { n: e.memory })}</span>
            {#if voices.measured[e.id]}<span class="yours">{tr('Here: {n}× the speed of the voice', { n: formatNumber(Math.round(voices.measured[e.id]! * 10) / 10) })}</span>{/if}
          </p>
        </div>
        <div class="side">
          {#if on}
            <span class="using">{tr('In use')}</span>
          {:else if ready}
            <button class="use" aria-label={tr('Use {name}', { name: e.name })} onclick={() => onpick(e.id)}>{tr('Use')}</button>
          {/if}
          <dl>
            {#each METERS as [key, label] (key)}
              <div title={key === 'speed' ? tr('{n} seconds of voice in each second', { n: formatNumber(e.times) }) : key === 'light' ? tr('{n} MB of memory while it speaks', { n: e.memory }) : undefined}>
                <dt>{tr(label)}</dt>
                <dd><span class="meter" role="img" aria-label={tr('{n} out of 5', { n: e[key] })}>{#each { length: 5 }, i}<i class:full={i < e[key]}></i>{/each}</span></dd>
              </div>
            {/each}
          </dl>
        </div>
      </div>

      {#if item}
        <DownloadProgress {item} />
      {:else if here || voices.enabled || e.packs.length > 1}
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
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin-bottom: 10px;
    container-type: inline-size;
  }

  .fair {
    margin-bottom: 22px;
    font-size: 12px;
    color: var(--r-muted);
  }

  article {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px 18px;
    border: 1px solid var(--r-border);
    border-radius: 16px;
    background: var(--r-bg);
    transition: border-color 180ms ease, background-color 180ms ease;
  }

  article.on {
    border-color: color-mix(in srgb, var(--r-link) 70%, transparent);
    background: color-mix(in srgb, var(--r-link) 7%, var(--r-bg));
  }

  .main {
    display: grid;
    grid-template-columns: 40px minmax(0, 1fr) 210px;
    gap: 16px;
    align-items: start;
  }

  @container (max-width: 560px) {
    .main {
      grid-template-columns: 40px minmax(0, 1fr);
    }

    .side {
      grid-column: 1 / -1;
    }
  }

  .mark {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--r-fg) 7%, transparent);
    color: var(--r-muted);
    font-family: var(--serif);
    font-size: 19px;
    font-weight: 600;
  }

  .ready .mark {
    background: color-mix(in srgb, var(--r-link) 16%, transparent);
    color: var(--r-link);
  }

  .on .mark {
    background: var(--r-link);
    color: var(--r-bg);
  }

  .text {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }

  .title {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 2px 10px;
  }

  h4 {
    margin: 0;
    font-size: 16px;
    font-weight: 650;
  }

  p {
    margin: 0;
    font-size: 13px;
    line-height: 1.5;
  }

  .by,
  .facts,
  dt {
    font-size: 12px;
    color: var(--r-muted);
  }

  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 14px;
  }

  .yours {
    color: var(--r-link);
  }

  .side {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .using {
    align-self: flex-start;
    padding: 5px 11px;
    border-radius: 999px;
    background: var(--r-link);
    color: var(--r-bg);
    font-size: 12px;
    font-weight: 650;
  }

  .use {
    align-self: flex-start;
  }

  dl {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 0;
  }

  dl div {
    display: grid;
    grid-template-columns: 74px 1fr;
    align-items: center;
    gap: 10px;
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
    height: 6px;
    border-radius: 3px;
    background: color-mix(in srgb, var(--r-fg) 12%, transparent);
  }

  .meter .full {
    background: var(--r-link);
  }

  .get {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    padding-top: 12px;
    border-top: 1px solid var(--r-border);
  }

  button:not(.link) {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    padding: 7px 14px;
    border: 1px solid var(--r-border);
    border-radius: 10px;
    background: transparent;
    color: var(--r-fg);
    font-size: 13px;
  }

  button:not(.link):hover {
    border-color: var(--r-link);
  }

  .get .download {
    border-color: transparent;
    background: var(--r-link);
    color: var(--r-bg);
    font-weight: 600;
    white-space: nowrap;
  }

  .get .quiet {
    border-color: transparent;
    padding-left: 4px;
    color: var(--r-muted);
  }

  .get .quiet:hover {
    color: var(--danger);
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
