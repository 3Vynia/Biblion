<script lang="ts">
  // Reading aloud: the download of the voices, and how they sound. Shown in
  // the reader and in Settings.
  import { onDestroy, onMount } from 'svelte'
  import { formatNumber, i18n, msg, tr } from '../lib/i18n.svelte'
  import Icon from '../components/Icon.svelte'
  import { ambience } from '../lib/ambience/store.svelte'
  import { BUILT_IN_SCENES, sceneName } from '../lib/ambience/settings'
  import { languageName } from '../lib/format'
  import { speakerFor, voiceSet, voicesOf } from '../lib/narrator/catalog'
  import { narrator } from '../lib/narrator/narrator.svelte'
  import { STYLES, VOICE_LANGUAGES, VOICE_PAUSE, VOICE_SPEED, voiceLanguage, type VoiceSettings, type VoiceStyle } from '../lib/narrator/settings'
  import { voices } from '../lib/narrator/voices.svelte'
  import { rangeFill } from '../lib/rangeFill'
  import type { Book } from '../lib/types'
  import { ui } from '../lib/uiSettings.svelte'
  import VoiceModels from './VoiceModels.svelte'
  import Segmented from './Segmented.svelte'

  interface Props {
    /** The open book, to choose its language. */
    book?: Book
    bookLanguage?: string | null
    /** What it is read in. */
    lang?: string
    onstart?: () => void
  }

  let { book, bookLanguage, lang, onstart }: Props = $props()

  const SCENE = BUILT_IN_SCENES.find((s) => s.id === 'abandoned')!

  const v = $derived(ui.value.voice)
  /** What the book is read in; here, the language of the app. */
  const spoken = $derived(lang ?? voiceLanguage(i18n.locale) ?? 'en')
  const speaker = $derived(speakerFor(spoken, v.engine, voices.packs ?? []))
  const voiceGroup = $derived(voiceSet(speaker?.engine.id ?? v.engine, spoken))
  const languages = $derived(VOICE_LANGUAGES.map((code) => ({ code, name: languageName(code) })).sort((a, b) => a.name.localeCompare(b.name)))

  function set(patch: Partial<VoiceSettings>) {
    ui.update({ voice: { ...v, ...patch } })
    if (narrator.active) narrator.changed()
  }

  function pick(voice: string) {
    set({ voices: { ...v.voices, [voiceGroup]: { ...v.voices[voiceGroup], [v.style]: voice } } })
    if (!narrator.active) void voices.sample(spoken)
  }

  function setLanguage(code: string) {
    if (!book) return
    const { [book.id]: _, ...others } = v.languages
    ui.update({ voice: { ...v, languages: code ? { ...others, [book.id]: code } : others } })
  }

  onMount(() => void voices.load())
  onDestroy(() => voices.stopSample())
</script>

{#if !voices.packs}
  {#if voices.error}<p class="error" role="alert">{voices.error}</p>{/if}
{:else}
  {#if !voices.some}
    <p class="intro">{tr('Biblion can read your books aloud with natural voices. They are made on this computer: what you read is never sent anywhere.')}</p>
  {/if}
  {#if !voices.enabled && !voices.some}
    <div class="group">
      <button class="primary" onclick={() => voices.set(true).catch(() => (voices.error = tr('The setting could not be saved.')))}>{tr('Turn on downloads')}</button>
      <p class="muted">{tr('The voices are downloaded once from Hugging Face, and then work offline. You can turn downloads off again in Settings → Privacy & online.')}</p>
    </div>
  {/if}
  {#if voices.some && onstart && !speaker}
    <p class="warn" role="status">{tr('None of your voices speaks {language}. These do:', { language: languageName(lang ?? 'en') })}</p>
  {/if}

  {#if onstart && !narrator.active && speaker}
    <button class="primary" onclick={onstart}><Icon name="play" size={15} filled /> {tr('Read from this page')}</button>
  {/if}

  {#if book && voices.some && speaker}
    <details>
      <summary>{tr('Voice model')} <strong>{speaker.engine.name}</strong></summary>
      <VoiceModels chosen={v.engine} {lang} onpick={(engine) => set({ engine })} />
    </details>
  {:else}
    <VoiceModels chosen={v.engine} {lang} onpick={(engine) => set({ engine })} />
  {/if}
  {#if voices.some && !voices.enabled}
    <p class="muted off">{tr('To get more voices, turn on “Download voices” in Settings → Privacy & online.')}</p>
  {/if}

  {#if speaker}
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
    <div class="voices" class:numbers={speaker.engine.id === 'supertonic'} role="radiogroup" aria-label={tr('Voice')}>
      {#each voicesOf(voiceGroup) as x (x.id)}
        {@const on = v.voices[voiceGroup][v.style] === x.id}
        <button class:on role="radio" aria-checked={on} aria-label={x.woman ? tr('Voice {name}, a woman', { name: x.name }) : tr('Voice {name}, a man', { name: x.name })} onclick={() => pick(x.id)}>
          {x.name}<small>{x.woman ? tr('Woman') : tr('Man')}</small>
        </button>
      {/each}
    </div>
    {#if !narrator.active}
      <button onclick={() => (voices.sampling ? voices.stopSample() : voices.sample(spoken))}>
        <Icon name={voices.sampling ? 'pause' : 'play'} size={14} filled />
        {voices.sampling ? tr('Stop') : tr('Hear this voice')}
      </button>
    {/if}
    {#if voices.error}<p class="error" role="alert">{voices.error}</p>{/if}
  </div>

  {#if speaker.engine.id === 'kokoro' && spoken === 'es'}
    <div class="group">
      <Segmented label={tr('Accent')} value={v.accent} options={[['america', msg('Latin America')], ['spain', msg('Spain')]]} onpick={(accent) => set({ accent })} />
    </div>
  {/if}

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

  {#if speaker.engine.quality}
  <div class="group">
    <Segmented
      label={tr('Sound quality')}
      value={v.quality}
      options={[['auto', msg('Automatic')], ['fast', msg('Quick')], ['high', msg('High')]]}
      onpick={(quality) => set({ quality })}
    />
    <p class="muted">{tr('Automatic is high, unless this computer cannot keep up.')}</p>
  </div>
  {/if}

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
  {/if}
{/if}

<style>
  p {
    margin: 0;
    line-height: 1.5;
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: 9px;
    margin-bottom: 18px;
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

  button {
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

  button:hover:not(:disabled) {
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

  .voices {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(88px, 1fr));
    gap: 6px;
  }

  .voices.numbers {
    grid-template-columns: repeat(5, 1fr);
  }

  .voices:not(.numbers) button {
    font-size: 14px;
  }

  .intro,
  .warn,
  .off {
    max-width: 68ch;
    margin-bottom: 14px;
  }

  .warn {
    color: var(--r-link);
  }

  details {
    margin: 14px 0;
  }

  summary {
    padding: 4px 0 10px;
    font-size: 13px;
    cursor: pointer;
  }

  summary strong {
    margin-left: 4px;
    color: var(--r-link);
    font-weight: 600;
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
