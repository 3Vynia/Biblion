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

  {#if speaker && !narrator.active}
    {@const current = voicesOf(voiceGroup).find((x) => x.id === v.voices[voiceGroup][v.style])}
    <div class="hear" class:playing={voices.sampling}>
      <button class="hear-play" onclick={() => (voices.sampling ? voices.stopSample() : voices.sample(spoken))} aria-label={voices.sampling ? tr('Stop') : tr('Hear this voice')}>
        <Icon name={voices.sampling ? 'pause' : 'play'} size={20} filled />
      </button>
      <div class="hear-text">
        <strong>{current ? (current.woman ? tr('Voice {name}, a woman', { name: current.name }) : tr('Voice {name}, a man', { name: current.name })) : speaker.engine.name}</strong>
        <span>{tr('{model}, {style}', { model: speaker.engine.name, style: tr(STYLES[v.style].label).toLowerCase() })}</span>
      </div>
      <span class="bars" aria-hidden="true">{#each { length: 14 }, i}<i style:height="{30 + ((i * 37) % 70)}%" style:animation-delay="{i * -0.13}s"></i>{/each}</span>
    </div>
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
    <div class="voices" role="radiogroup" aria-label={tr('Voice')}>
      {#each [true, false] as woman (woman)}
        {@const list = voicesOf(voiceGroup).filter((x) => x.woman === woman)}
        {#if list.length}
          <span class="kin">{woman ? tr('Women') : tr('Men')}</span>
          <div class="chips" class:numbers={speaker.engine.id === 'supertonic'}>
            {#each list as x (x.id)}
              {@const on = v.voices[voiceGroup][v.style] === x.id}
              <button class:on role="radio" aria-checked={on} aria-label={x.woman ? tr('Voice {name}, a woman', { name: x.name }) : tr('Voice {name}, a man', { name: x.name })} onclick={() => pick(x.id)}>
                {#if on && voices.sampling}<span class="wave" aria-hidden="true"><i></i><i></i><i></i></span>{/if}{x.name}
              </button>
            {/each}
          </div>
        {/if}
      {/each}
    </div>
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
  .voices {
    display: flex;
    flex-direction: column;
    gap: 7px;
  }

  .kin {
    margin-top: 2px;
    font-size: 11.5px;
    color: var(--r-muted);
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .chips button {
    min-width: 44px;
    padding: 7px 14px;
    border-radius: 999px;
    font-size: 13.5px;
    font-variant-numeric: tabular-nums;
  }

  .chips.numbers button {
    width: 44px;
    height: 44px;
    padding: 0;
    border-radius: 50%;
    font-size: 15px;
  }

  .chips button.on {
    border-color: var(--r-link);
    background: var(--r-link);
    color: var(--r-bg);
    font-weight: 650;
  }

  .wave {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    height: 12px;
    margin-right: 6px;
  }

  .chips.numbers .wave {
    display: none;
  }

  .wave i,
  .bars i {
    width: 2.5px;
    border-radius: 2px;
    background: currentColor;
    animation: talk 0.9s ease-in-out infinite;
  }

  .wave i {
    height: 100%;
  }

  .wave i:nth-child(2) {
    animation-delay: -0.3s;
  }

  .wave i:nth-child(3) {
    animation-delay: -0.6s;
  }

  @keyframes talk {
    0%,
    100% {
      scale: 1 0.35;
    }
    50% {
      scale: 1 1;
    }
  }

  /* Hear the voice chosen, before reading with it. */
  .hear {
    container-type: inline-size;
    display: flex;
    align-items: center;
    gap: 14px;
    margin-bottom: 18px;
    padding: 14px 16px;
    border: 1px solid var(--r-border);
    border-radius: 18px;
    background:
      radial-gradient(140% 180% at 0% 0%, color-mix(in srgb, var(--r-link) 16%, transparent), transparent 60%),
      var(--r-bg);
  }

  .hear-play {
    flex: none;
    width: 52px;
    height: 52px;
    padding: 0;
    border: none;
    border-radius: 50%;
    background: var(--r-link);
    color: var(--r-bg);
    box-shadow: 0 8px 22px color-mix(in srgb, var(--r-link) 35%, transparent);
  }

  .hear-play:hover:not(:disabled) {
    filter: brightness(1.08);
  }

  .hear-text {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .hear-text strong {
    font-size: 15px;
    font-weight: 650;
  }

  .hear-text span {
    font-size: 12.5px;
    color: var(--r-muted);
  }

  .bars {
    display: flex;
    align-items: center;
    gap: 3px;
    height: 28px;
    color: color-mix(in srgb, var(--r-link) 55%, transparent);
  }

  .bars i {
    animation-play-state: paused;
  }

  .playing .bars {
    color: var(--r-link);
  }

  .playing .bars i {
    animation-play-state: running;
  }

  @container (max-width: 380px) {
    .bars {
      display: none;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .wave i,
    .bars i {
      animation: none;
    }
  }
</style>
