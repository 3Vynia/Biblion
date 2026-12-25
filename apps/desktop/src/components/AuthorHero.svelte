<script lang="ts">
  // Who the author is, above their books: a photo and a short biography from
  // Wikipedia, when the user allows it. Kept on disk after the first time.
  import { openUrl } from '@tauri-apps/plugin-opener'
  import Icon from './Icon.svelte'
  import { api } from '../lib/api'
  import { confirm } from '../lib/dialog.svelte'
  import { i18n, tr } from '../lib/i18n.svelte'
  import { onlineAuthors } from '../lib/onlineMetadata.svelte'
  import { placeholderHue } from '../lib/format'
  import type { AuthorInfo } from '../lib/types'

  let { name }: { name: string } = $props()

  let info = $state<AuthorInfo | null>(null)
  let photo = $state<string | null>(null)
  let loading = $state(false)
  let open = $state(false)
  let loaded = $state(false)
  let refused = $state(false)
  /** Asks again after a refusal. */
  let round = $state(0)

  onlineAuthors.load().then(() => (loaded = true))

  $effect(() => {
    if (!onlineAuthors.enabled) return
    const lang = i18n.language
    void round
    let gone = false
    let url: string | null = null
    loading = true
    info = null
    api
      .authorInfo(name, lang)
      .then(async ({ found, refused: no }) => {
        if (gone) return
        info = found
        refused = no
        if (found?.photo) {
          const bytes = await api.authorPhoto(name, lang)
          if (!gone && bytes.byteLength) photo = url = URL.createObjectURL(new Blob([bytes]))
        }
      })
      .catch(() => {})
      .finally(() => !gone && (loading = false))
    return () => {
      gone = true
      if (url) URL.revokeObjectURL(url)
      photo = null
    }
  })

  const initials = $derived(
    name
      .split(/\s+/)
      .filter(Boolean)
      .slice(0, 2)
      .map((w) => w[0]?.toUpperCase())
      .join(''),
  )
  const yearText = (y: number) => (y < 0 ? tr('{year} BC', { year: -y }) : String(y))
  const life = $derived.by(() => {
    if (!info) return ''
    const years = info.born && info.died ? `${yearText(info.born)} – ${yearText(info.died)}` : info.born ? tr('Born in {year}', { year: yearText(info.born) }) : ''
    const place = [info.birthplace, info.country].filter((p, i, all) => p && all.indexOf(p) === i).join(', ')
    return [years, place].filter(Boolean).join('  ·  ')
  })

  async function turnOn() {
    const ok = await confirm({
      title: tr('Show who the author is?'),
      message: tr('Biblion asks Wikipedia for a photo and a short biography of each author you open. Only the author’s name is sent. You can turn it off in Settings, Online services.'),
      confirmLabel: tr('Show'),
    })
    if (ok) await onlineAuthors.set(true).catch(() => {})
  }

  async function notThis() {
    const ok = await confirm({
      title: tr('Not this author?'),
      message: tr('Biblion stops showing {who} for “{name}”, and your books stay as they are.', { who: info?.name ?? '', name }),
      confirmLabel: tr('Not this author'),
      danger: true,
    })
    if (!ok) return
    await api.authorNotThis(name, i18n.language).catch(() => {})
    info = null
    photo = null
    refused = true
  }

  async function searchAgain() {
    await api.authorForget(name, i18n.language).catch(() => {})
    refused = false
    round++
  }
</script>

{#if loaded && !onlineAuthors.enabled}
  <button class="invite" onclick={turnOn}>
    <Icon name="globe" size={15} />
    {tr('Show photo and biography')}
  </button>
{:else if refused && !loading}
  <button class="invite" onclick={searchAgain}>
    <Icon name="search" size={15} />
    {tr('Search again for a photo and biography')}
  </button>
{:else if loading}
  <div class="hero ghost" aria-hidden="true"><span class="portrait skeleton"></span><span class="lines"><span class="bar skeleton"></span><span class="bar short skeleton"></span></span></div>
{:else if info}
  <section class="hero" aria-label={tr('About {name}', { name: info.name })}>
    {#if photo}<div class="glow" style:background-image="url({photo})"></div>{/if}
    <figure class="portrait" style:--hue={placeholderHue(name)}>
      {#if photo}<img src={photo} alt={info.name} />{:else}<span>{initials}</span>{/if}
    </figure>
    <div class="text">
      {#if info.tagline}<p class="tagline">{info.tagline}</p>{/if}
      {#if life}<p class="life">{life}</p>{/if}
      {#if info.summary}
        <p class="summary" class:open>{info.summary}</p>
      {/if}
      <div class="actions">
        {#if info.summary && info.summary.length > 320}
          <button class="ghost" onclick={() => (open = !open)}>{open ? tr('Show less') : tr('Read more')}</button>
        {/if}
        {#if info.article}
          <button class="ghost" onclick={() => openUrl(info!.article!)}><Icon name="globe" size={14} /> {info.source === 'anilist' ? 'AniList' : 'Wikipedia'}</button>
        {/if}
        <button class="ghost quiet" onclick={notThis}>{tr('Not this author')}</button>
      </div>
      <p class="credit">
        {info.source === 'anilist' ? tr('From AniList.') : tr('Text from Wikipedia, CC BY-SA 4.0.')}
        {#if photo && info.source !== 'anilist' && info.photo_page}
          <button class="link" onclick={() => openUrl(info!.photo_page!)}
            >{tr('Photo: {author}, {licence}', { author: info.photo_author ?? 'Wikimedia Commons', licence: info.photo_licence ?? '' })}</button
          >
        {/if}
      </p>
    </div>
  </section>
{/if}

<style>
  .invite {
    align-self: flex-start;
    margin: 4px 28px 8px;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    border-radius: 999px;
    border: 1px dashed var(--border);
    background: transparent;
    color: var(--muted);
    font-size: 13px;
  }

  .invite:hover {
    color: var(--text);
    border-color: var(--accent);
  }

  .hero {
    position: relative;
    display: grid;
    grid-template-columns: clamp(120px, 14vw, 200px) minmax(0, 1fr);
    gap: clamp(18px, 3vw, 40px);
    align-items: center;
    margin: 6px 20px 14px;
    padding: clamp(18px, 2.4vw, 32px);
    border-radius: 18px;
    overflow: hidden;
    background: var(--surface);
    isolation: isolate;
  }

  .glow {
    position: absolute;
    inset: -40px;
    z-index: -1;
    background-size: cover;
    background-position: center 30%;
    filter: blur(48px) saturate(1.3);
    opacity: 0.35;
  }

  .portrait {
    margin: 0;
    aspect-ratio: 1;
    border-radius: 50%;
    overflow: hidden;
    display: grid;
    place-items: center;
    box-shadow: 0 12px 40px rgb(0 0 0 / 0.35);
    background: linear-gradient(140deg, hsl(var(--hue, 30) 40% 50%), hsl(var(--hue, 30) 45% 30%));
    color: hsl(var(--hue, 30) 40% 95%);
    font: 700 clamp(28px, 4vw, 52px) var(--serif);
  }

  .portrait img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: center 20%;
  }

  .text {
    min-width: 0;
    max-width: 82ch;
  }

  .tagline {
    margin: 0 0 4px;
    font: 600 clamp(17px, 1.6vw, 21px) var(--serif);
  }

  .life {
    margin: 0 0 12px;
    color: var(--muted);
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }

  .summary {
    margin: 0;
    line-height: 1.6;
    white-space: pre-line;
    display: -webkit-box;
    -webkit-line-clamp: 4;
    line-clamp: 4;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .summary.open {
    display: block;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 12px;
  }

  .actions button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .quiet {
    color: var(--muted);
  }

  .credit {
    margin: 10px 0 0;
    font-size: 11px;
    color: var(--muted);
  }

  .link {
    border: none;
    background: none;
    padding: 0;
    color: inherit;
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
  }

  .ghost.hero {
    pointer-events: none;
  }

  .lines {
    display: grid;
    gap: 10px;
  }

  .bar {
    height: 14px;
    width: 60%;
    border-radius: 7px;
  }

  .bar.short {
    width: 35%;
  }

  .skeleton {
    background: var(--surface-2);
    animation: pulse 1.2s ease-in-out infinite;
  }

  @keyframes pulse {
    50% {
      opacity: 0.5;
    }
  }

  @media (max-width: 640px) {
    .hero {
      grid-template-columns: 1fr;
      justify-items: center;
      text-align: center;
    }

    .portrait {
      width: 120px;
    }

    .actions {
      justify-content: center;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .skeleton {
      animation: none;
    }
  }
</style>
