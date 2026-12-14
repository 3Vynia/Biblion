<script lang="ts">
  // Reading aloud: the download of the voices, and how they sound. Shown in
  // the reader and in Settings.
  import { onDestroy, onMount } from 'svelte'
  import { openUrl } from '@tauri-apps/plugin-opener'
  import { formatNumber, msg, tr } from '../lib/i18n.svelte'
  import Icon from '../components/Icon.svelte'
  import { ambience } from '../lib/ambience/store.svelte'
  import { BUILT_IN_SCENES, sceneName } from '../lib/ambience/settings'
  import { confirm } from '../lib/dialog.svelte'
  import { formatBytes, languageName } from '../lib/format'
  import { narrator } from '../lib/narrator/narrator.svelte'
  import { STYLES, VOICE_COUNT, VOICE_LANGUAGES, VOICE_PAUSE, VOICE_SPEED, isWoman, type VoiceSettings, type VoiceStyle } from '../lib/narrator/settings'
  import { voices } from '../lib/narrator/voices.svelte'
  import { rangeFill } from '../lib/rangeFill'
  import type { Book } from '../lib/types'
  import { ui } from '../lib/uiSettings.svelte'
  import Segmented from './Segmented.svelte'

  interface Props {
    /** The open book, to choose its language. */
    book?: Book
    bookLanguage?: string | null
    onstart?: () => void
  }

  let { book, bookLanguage, onstart }: Props = $props()

  const LICENCE = 'https://huggingface.co/Supertone/supertonic-3/blob/main/LICENSE'
  const SCENE = BUILT_IN_SCENES.find((s) => s.id === 'abandoned')!

  const v = $derived(ui.value.voice)
  const status = $derived(voices.status)
  const languages = $derived(VOICE_LANGUAGES.map((code) => ({ code, name: languageName(code) })).sort((a, b) => a.name.localeCompare(b.name)))

  function set(patch: Partial<VoiceSettings>) {
    ui.update({ voice: { ...v, ...patch } })
    if (narrator.active) narrator.changed()
  }

  function pick(voice: number) {
    set({ voices: { ...v.voices, [v.style]: voice } })
    if (!narrator.active) void voices.sample()
  }

  function setLanguage(code: string) {
    if (!book) return
    const { [book.id]: _, ...others } = v.languages
    ui.update({ voice: { ...v, languages: code ? { ...others, [book.id]: code } : others } })
  }

  async function remove() {
    const ok = await confirm({
      title: tr('Remove the voices?'),
      message: tr('They free {size} on this computer. To listen again, they have to be downloaded again.', { size: formatBytes(status?.size ?? 0) }),
      confirmLabel: tr('Remove voices'),
      danger: true,
    })
    if (!ok) return
    narrator.stop()
    await voices.remove()
  }

  onMount(() => void voices.load())
  onDestroy(() => voices.stopSample())
</script>

{#if !status}
  {#if voices.error}<p class="error" role="alert">{voices.error}</p>{/if}
{:else if !status.installed}
  <div class="download">
    <p>{tr('Biblion can read your books aloud with natural voices in 31 languages. The voice is made on this computer: what you read is never sent anywhere.')}</p>
    <p class="muted">{tr('The voices are downloaded once ({size}) from Hugging Face, and then work offline.', { size: formatBytes(status.size) })}</p>
    <p class="muted">
      {tr('They are Supertonic 3, by Supertone: an artificial voice, free to use as long as it is not used to deceive, harm or pass for someone.')}
      <button class="link" onclick={() => openUrl(LICENCE)}>{tr('Read the licence')}</button>
    </p>
    {#if voices.downloading}
      <div class="bar" role="progressbar" aria-label={tr('Downloading…')} aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round((status.done / status.size) * 100)}>
        <div style:width="{(status.done / status.size) * 100}%"></div>
      </div>
      <div class="row">
        <span class="muted count">{tr('{done} of {total}', { done: formatBytes(status.done), total: formatBytes(status.size) })}</span>
        <button disabled={voices.stopping} onclick={() => voices.stopDownload()}><Icon name="pause" size={14} filled /> {tr('Pause')}</button>
      </div>
    {:else if !voices.enabled}
      <button class="primary" onclick={() => voices.set(true).catch(() => (voices.error = tr('The setting could not be saved.')))}>{tr('Turn on downloads')}</button>
      <p class="muted">{tr('You can turn them off again in Settings → Privacy & online.')}</p>
    {:else}
      <button class="primary" onclick={() => voices.download()}>
        <Icon name="save" size={16} />
        {status.done ? tr('Go on downloading ({size} left)', { size: formatBytes(status.size - status.done) }) : tr('Download the voices')}
      </button>
    {/if}
    {#if voices.error}<p class="error" role="alert">{voices.error}</p>{/if}
  </div>
{:else}
  {#if onstart && !narrator.active}
    <button class="primary" onclick={onstart}><Icon name="play" size={15} filled /> {tr('Read from this page')}</button>
  {/if}

  <div class="group">
    <Segmented
      label={tr('Style')}
      value={v.style}
      options={Object.entries(STYLES).map(([id, s]) => [id as VoiceStyle, s.label] as const)}
      onpick={(style) => set({ style })}
    />
    <p class="muted">{tr(STYLES[v.style].hint)}</p>
    {#if v.style === 'mystery' && !(ambience.playing && ambience.active?.id === SCENE.id)}
      <button onclick={() => ambience.useScene(SCENE)}><Icon name="sound" size={15} /> {tr('Play the ambience “{name}”', { name: sceneName(SCENE) })}</button>
    {/if}
  </div>

  <div class="group">
    <span class="label">{tr('Voice')}</span>
    <div class="voices" role="radiogroup" aria-label={tr('Voice')}>
      {#each { length: VOICE_COUNT }, i}
        {@const on = v.voices[v.style] === i}
        <button class:on role="radio" aria-checked={on} aria-label={isWoman(i) ? tr('Voice {n}, a woman', { n: i + 1 }) : tr('Voice {n}, a man', { n: i + 1 })} onclick={() => pick(i)}>
          {i + 1}<small>{isWoman(i) ? tr('Woman') : tr('Man')}</small>
        </button>
      {/each}
    </div>
    {#if !narrator.active}
      <button onclick={() => (voices.sampling ? voices.stopSample() : voices.sample())}>
        <Icon name={voices.sampling ? 'pause' : 'play'} size={14} filled />
        {voices.sampling ? tr('Stop') : tr('Hear this voice')}
      </button>
    {/if}
    {#if voices.error}<p class="error" role="alert">{voices.error}</p>{/if}
  </div>

  <div class="group">
    <label class="label" for="voice-speed">{tr('Speed')} <output>{formatNumber(v.speed)}×</output></label>
    <input id="voice-speed" type="range" min={VOICE_SPEED.min} max={VOICE_SPEED.max} step={VOICE_SPEED.step} value={v.speed} use:rangeFill={v.speed} onchange={(e) => set({ speed: Number(e.currentTarget.value) })} />
    <label class="label" for="voice-pause">{tr('Pause between paragraphs')} <output>{tr('{n} s', { n: formatNumber(v.pause) })}</output></label>
    <input
      id="voice-pause"
      type="range"
      min={VOICE_PAUSE.min}
      max={VOICE_PAUSE.max}
      step={VOICE_PAUSE.step}
      value={v.pause}
      use:rangeFill={v.pause}
      onchange={(e) => ui.update({ voice: { ...v, pause: Number(e.currentTarget.value) } })}
    />
  </div>

  <div class="group">
    <Segmented
      label={tr('Sound quality')}
      value={v.quality}
      options={[['auto', msg('Automatic')], ['fast', msg('Quick')], ['high', msg('High')]]}
      onpick={(quality) => set({ quality })}
    />
    <p class="muted">{tr('Automatic is high, unless this computer cannot keep up.')}</p>
  </div>

  {#if book}
    <div class="group">
      <label class="label" for="voice-language">{tr('Language of this book')}</label>
      <select id="voice-language" value={v.languages[book.id] ?? ''} onchange={(e) => setLanguage(e.currentTarget.value)}>
        <option value="">{bookLanguage ? tr('Automatic ({language})', { language: languageName(bookLanguage) }) : tr('Automatic')}</option>
        {#each languages as l (l.code)}<option value={l.code}>{l.name}</option>{/each}
      </select>
    </div>
  {/if}

  <label class="switch">
    <input type="checkbox" role="switch" checked={v.duck} onchange={(e) => set({ duck: e.currentTarget.checked })} />
    {tr('Lower the ambience while the voice speaks')}
  </label>

  {#if !book}
    <div class="row foot">
      <span class="muted">{tr('Voices: Supertonic 3, by Supertone.')} <button class="link" onclick={() => openUrl(LICENCE)}>{tr('Licence')}</button></span>
      <button onclick={remove}>{tr('Remove voices…')}</button>
    </div>
  {/if}
{/if}

<style>
  p {
    margin: 0;
    line-height: 1.5;
  }

  .download,
  .group {
    display: flex;
    flex-direction: column;
    gap: 9px;
    margin-bottom: 18px;
  }

  .download {
    gap: 12px;
    margin: 0;
    max-width: 68ch;
  }

  .label {
    display: flex;
    justify-content: space-between;
    font-size: 12.5px;
    font-weight: 500;
    color: var(--r-muted);
  }

  output {
    color: var(--r-fg);
    font-variant-numeric: tabular-nums;
  }

  .muted {
    font-size: 12.5px;
    color: var(--r-muted);
  }

  .error {
    font-size: 13px;
    color: var(--danger);
  }

  button:not(.link) {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    padding: 8px 12px;
    border: 1px solid var(--r-border);
    border-radius: 10px;
    background: var(--r-bg);
    color: var(--r-fg);
    font-size: 13px;
  }

  button:not(.link):hover:not(:disabled) {
    border-color: var(--r-link);
  }

  button.primary {
    padding: 10px 14px;
    border-color: transparent;
    background: var(--r-link);
    color: var(--r-bg);
    font-weight: 600;
  }

  .group + .group,
  .primary + .group {
    margin-top: 4px;
  }

  button.primary + .group {
    margin-top: 12px;
  }

  .link {
    padding: 0;
    border: none;
    background: none;
    color: var(--r-link);
    font-size: inherit;
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .voices {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    gap: 6px;
  }

  .voices button {
    flex-direction: column;
    gap: 1px;
    padding: 8px 0 7px;
    font-size: 16px;
    font-variant-numeric: tabular-nums;
  }

  .voices small {
    font-size: 11px;
    color: var(--r-muted);
  }

  .voices button.on {
    border-color: var(--r-link);
    background: color-mix(in srgb, var(--r-link) 13%, var(--r-bg));
    color: var(--r-link);
    font-weight: 600;
  }

  .voices .on small {
    color: inherit;
  }

  .bar {
    height: 6px;
    overflow: hidden;
    border-radius: 3px;
    background: color-mix(in srgb, var(--r-fg) 12%, transparent);
  }

  .bar div {
    height: 100%;
    background: var(--r-link);
    transition: width 200ms linear;
  }

  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .foot {
    margin-top: 18px;
  }

  .count {
    font-variant-numeric: tabular-nums;
  }

  select {
    width: 100%;
    border-color: var(--r-border);
    background: var(--r-bg);
    color: var(--r-fg);
  }

  .switch {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 13.5px;
  }
</style>
