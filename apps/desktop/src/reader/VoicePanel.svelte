<script lang="ts">
  // Reading aloud: the download of the voices, and how they sound. In the
  // reader it comes in tabs; in Settings, side by side.
  import { onDestroy, onMount } from 'svelte'
  import { formatNumber, i18n, msg, tr } from '../lib/i18n.svelte'
  import Icon, { type IconName } from '../components/Icon.svelte'
  import { ambience } from '../lib/ambience/store.svelte'
  import { BUILT_IN_SCENES, sceneName } from '../lib/ambience/settings'
  import { languageName } from '../lib/format'
  import { speakerFor, voiceSet, voicesOf } from '../lib/narrator/catalog'
  import { narrator } from '../lib/narrator/narrator.svelte'
  import { DEFAULT_VOICE, STYLES, VOICE_LANGUAGES, VOICE_PAUSE, VOICE_SPEED, VOICE_VOLUME, voiceLanguage, type VoiceSettings, type VoiceStyle } from '../lib/narrator/settings'
  import { voices } from '../lib/narrator/voices.svelte'
  import type { Book } from '../lib/types'
  import { ui } from '../lib/uiSettings.svelte'
  import VoiceModels from './VoiceModels.svelte'
  import Segmented from './Segmented.svelte'
  import Group from './ui/Group.svelte'
  import Slider from './ui/Slider.svelte'
  import Toggle from './ui/Toggle.svelte'

  interface Props {
    /** The open book, to choose its language. */
    book?: Book
    bookLanguage?: string | null
    /** What it is read in. */
    lang?: string
    onstart?: () => void
    /** Everything at once, side by side, as in Settings. */
    wide?: boolean
  }

  let { book, bookLanguage, lang, onstart, wide = false }: Props = $props()

  const SCENE = BUILT_IN_SCENES.find((s) => s.id === 'abandoned')!
  const d = DEFAULT_VOICE

  const v = $derived(ui.value.voice)
  /** What the book is read in; here, the language of the app. */
  const spoken = $derived(lang ?? voiceLanguage(i18n.locale) ?? 'en')
  const speaker = $derived(speakerFor(spoken, v.engine, voices.packs ?? []))
  const voiceGroup = $derived(voiceSet(speaker?.engine.id ?? v.engine, spoken))
  const languages = $derived(VOICE_LANGUAGES.map((code) => ({ code, name: languageName(code) })).sort((a, b) => a.name.localeCompare(b.name)))
  const current = $derived(voicesOf(voiceGroup).find((x) => x.id === v.voices[voiceGroup][v.style]))

  type Tab = 'voice' | 'sound' | 'models'
  const TABS: [Tab, string, IconName][] = [
    ['voice', msg('Voice'), 'headphones'],
    ['sound', msg('Sound'), 'sound'],
    ['models', msg('Models'), 'layers'],
  ]
  let tab = $state<Tab>('voice')

  function set(patch: Partial<VoiceSettings>) {
    ui.update({ voice: { ...v, ...patch } })
    if (narrator.active) narrator.changed()
  }

  // Sliders move in many small steps: the voice starts the sentence again
  // only once they stop.
  let again: ReturnType<typeof setTimeout> | undefined
  function setSoon(patch: Partial<VoiceSettings>) {
    ui.update({ voice: { ...v, ...patch } })
    clearTimeout(again)
    if (narrator.active) again = setTimeout(() => narrator.changed(), 400)
  }

  function setVolume(volume: number) {
    ui.update({ voice: { ...v, volume } })
    narrator.louder()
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

  /** A colour of its own for each voice, the same every time. */
  const TINTS = ['#c0843c', '#9a6b4f', '#6f8a5b', '#5b7a94', '#8a5f86', '#b0645a', '#4f8a83', '#a3803a']
  const tint = (name: string) => TINTS[[...name].reduce((n, c) => n + c.charCodeAt(0), 0) % TINTS.length]
  const initial = (name: string) => (name.match(/\d+/)?.[0] ?? name[0]).toUpperCase()
  const who = (x: { name: string; woman: boolean }) => (x.woman ? tr('Voice {name}, a woman', { name: x.name }) : tr('Voice {name}, a man', { name: x.name }))

  onMount(() => void voices.load())
  onDestroy(() => {
    clearTimeout(again)
    voices.stopSample()
  })
</script>

{#snippet hero()}
  {#if speaker}
    <div class="hero" class:playing={voices.sampling || narrator.status === 'playing'} style:--tint={current ? tint(current.name) : 'var(--r-link)'}>
      <div class="portrait" aria-hidden="true">
        <span class="ring"></span><span class="ring two"></span>
        <span class="face">{current ? initial(current.name) : '·'}</span>
      </div>
      <div class="who">
        <strong title={current ? who(current) : undefined}>{current?.name ?? speaker.engine.name}</strong>
        <span class="tags">
          {#if current}<span>{current.woman ? tr('Woman||voice') : tr('Man||voice')}</span>{/if}
          <span>{speaker.engine.name}</span>
          <span>{tr(STYLES[v.style].label)}</span>
          <span>{languageName(spoken)}</span>
        </span>
      </div>
      {#if !narrator.active}
        <button class="hear" onclick={() => (voices.sampling ? voices.stopSample() : voices.sample(spoken))} aria-label={voices.sampling ? tr('Stop') : tr('Hear this voice')} title={voices.sampling ? tr('Stop') : tr('Hear this voice')}>
          <Icon name={voices.sampling ? 'pause' : 'play'} size={18} filled />
        </button>
      {/if}
    </div>
    {#if onstart && !narrator.active}
      <button class="start" onclick={onstart}><Icon name="play" size={15} filled /> {tr('Read from this page')}</button>
    {/if}
  {/if}
{/snippet}

{#snippet voicePick()}
  {#if speaker}
    <Group title={tr('Character')}>
      <Segmented label={tr('Style')} hideLabel value={v.style} options={Object.entries(STYLES).map(([id, s]) => [id as VoiceStyle, s.label] as const)} onpick={(style) => set({ style })} />
      <p class="note">{tr(STYLES[v.style].hint)}</p>
      {#if v.style === 'mystery' && !(ambience.playing && ambience.active?.id === SCENE.id)}
        <button class="soft" onclick={() => ambience.useScene(SCENE)}><Icon name="sound" size={15} /> {tr('Play the ambience “{name}”', { name: sceneName(SCENE) })}</button>
      {/if}
    </Group>

    <Group title={tr('Voice')}>
      <div class="voices" role="radiogroup" aria-label={tr('Voice')}>
        {#each [true, false] as woman (woman)}
          {@const list = voicesOf(voiceGroup).filter((x) => x.woman === woman)}
          {#if list.length}
            <span class="kin">{woman ? tr('Women') : tr('Men')}</span>
            <div class="tiles">
              {#each list as x (x.id)}
                {@const on = v.voices[voiceGroup][v.style] === x.id}
                <button class="tile" class:on role="radio" aria-checked={on} aria-label={who(x)} style:--tint={tint(x.name)} onclick={() => pick(x.id)}>
                  <span class="dot" aria-hidden="true">
                    {#if on && voices.sampling}<span class="wave"><i></i><i></i><i></i></span>{:else}{initial(x.name)}{/if}
                  </span>
                  <span class="tname">{x.name}</span>
                </button>
              {/each}
            </div>
          {/if}
        {/each}
      </div>
      {#if voices.error}<p class="error" role="alert">{voices.error}</p>{/if}
    </Group>

    {#if book}
      <Group title={tr('This book')}>
        <label class="field">
          <span>{tr('Language of this book')}</span>
          <select value={v.languages[book.id] ?? ''} onchange={(e) => setLanguage(e.currentTarget.value)}>
            <option value="">{bookLanguage ? tr('Automatic ({language})', { language: languageName(bookLanguage) }) : tr('Automatic')}</option>
            {#each languages as l (l.code)}<option value={l.code}>{l.name}</option>{/each}
          </select>
        </label>
      </Group>
    {/if}
  {/if}
{/snippet}

{#snippet sound()}
  {#if speaker}
    {@const moved = v.speed !== d.speed || v.pause !== d.pause || v.volume !== d.volume}
    <Group title={tr('How it sounds')} onreset={moved ? () => set({ speed: d.speed, pause: d.pause, volume: d.volume }) : undefined}>
      <Slider label={tr('Speed')} value={v.speed} {...VOICE_SPEED} initial={d.speed} shown="{formatNumber(v.speed)}×" onchange={(speed) => setSoon({ speed })} />
      <Slider label={tr('Pause between paragraphs')} value={v.pause} {...VOICE_PAUSE} initial={d.pause} shown={tr('{n} s', { n: formatNumber(v.pause) })} onchange={(pause) => ui.update({ voice: { ...v, pause } })} />
      <Slider label={tr('Volume')} value={v.volume} {...VOICE_VOLUME} initial={d.volume} shown="{Math.round(v.volume * 100)}%" onchange={setVolume} />
      {#if speaker.engine.id === 'kokoro' && spoken === 'es'}
        <Segmented label={tr('Accent')} value={v.accent} options={[['america', msg('Latin America')], ['spain', msg('Spain')]]} onpick={(accent) => set({ accent })} />
      {/if}
      {#if speaker.engine.quality}
        <Segmented label={tr('Sound quality')} value={v.quality} options={[['auto', msg('Automatic')], ['fast', msg('Quick')], ['high', msg('High')]]} onpick={(quality) => set({ quality })} />
        <p class="note">{tr('Automatic is high, unless this computer cannot keep up.')}</p>
      {/if}
    </Group>
    <Group title={tr('With the ambience')}>
      <Toggle label={tr('Lower the ambience while the voice speaks')} checked={v.duck} onchange={(duck) => set({ duck })} />
    </Group>
  {/if}
{/snippet}

{#snippet models()}
  <VoiceModels chosen={v.engine} {lang} onpick={(engine) => set({ engine })} />
  {#if voices.some && !voices.enabled}
    <p class="note off">{tr('To get more voices, turn on “Download voices” in Settings → Privacy & online.')}</p>
  {/if}
{/snippet}

<div class="voice-panel" class:wide>
  {#if !voices.packs}
    {#if voices.error}<p class="error" role="alert">{voices.error}</p>{/if}
  {:else}
    {#if !voices.some}
      <p class="intro">{tr('Biblion can read your books aloud with natural voices. They are made on this computer: what you read is never sent anywhere.')}</p>
    {/if}
    {#if !voices.enabled && !voices.some}
      <div class="enable">
        <button class="start" onclick={() => voices.set(true).catch(() => (voices.error = tr('The setting could not be saved.')))}>{tr('Turn on downloads')}</button>
        <p class="note">{tr('The voices are downloaded once from Hugging Face, and then work offline. You can turn downloads off again in Settings → Privacy & online.')}</p>
      </div>
    {/if}
    {#if voices.some && onstart && !speaker}
      <p class="warn" role="status">{tr('None of your voices speaks {language}. These do:', { language: languageName(lang ?? 'en') })}</p>
    {/if}

    {#if !speaker}
      {@render models()}
    {:else if wide}
      {@render hero()}
      <div class="columns">
        <div class="column">{@render voicePick()}</div>
        <div class="column">{@render sound()}</div>
      </div>
      <h4 class="models-title">{tr('Voice models')}</h4>
      {@render models()}
    {:else}
      {@render hero()}
      <div class="tabs" role="tablist" aria-label={tr('Read aloud')}>
        {#each TABS as [id, name, icon] (id)}
          <button role="tab" aria-selected={tab === id} class:on={tab === id} onclick={() => (tab = id)}><Icon name={icon} size={15} /> {tr(name)}</button>
        {/each}
      </div>
      <div class="tab-body" role="tabpanel">
        {#if tab === 'voice'}{@render voicePick()}{:else if tab === 'sound'}{@render sound()}{:else}{@render models()}{/if}
      </div>
    {/if}
  {/if}
</div>

<style>
  .voice-panel {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  p {
    margin: 0;
    line-height: 1.5;
  }

  .note {
    font-size: 12px;
    color: var(--r-muted);
  }

  .error {
    font-size: 13px;
    color: var(--danger);
  }

  .intro,
  .warn {
    max-width: 68ch;
    font-size: 13.5px;
  }

  .warn {
    color: var(--r-link);
  }

  .enable {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
  }

  /* The voice that is speaking: a face, its name, and the button to hear it. */
  .hero {
    position: relative;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 16px;
    overflow: hidden;
    border-radius: 18px;
    background:
      radial-gradient(120% 140% at 0% 0%, color-mix(in srgb, var(--tint) 26%, transparent), transparent 60%),
      color-mix(in srgb, var(--r-fg) 4%, transparent);
    border: 1px solid color-mix(in srgb, var(--tint) 30%, var(--r-border));
  }

  .portrait {
    position: relative;
    display: grid;
    place-items: center;
    flex: none;
    width: 58px;
    height: 58px;
  }

  .face {
    position: relative;
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    border-radius: 50%;
    background: linear-gradient(145deg, color-mix(in srgb, var(--tint) 80%, #fff), var(--tint));
    color: #fff;
    font-family: var(--serif);
    font-size: 26px;
    text-shadow: 0 1px 2px rgb(0 0 0 / 0.25);
    box-shadow: 0 6px 16px color-mix(in srgb, var(--tint) 45%, transparent);
  }

  .ring {
    position: absolute;
    inset: 0;
    border-radius: 50%;
    border: 2px solid var(--tint);
    opacity: 0;
  }

  .playing .ring {
    animation: ring 1.8s ease-out infinite;
  }

  .playing .ring.two {
    animation-delay: 0.9s;
  }

  @keyframes ring {
    from {
      opacity: 0.7;
      scale: 1;
    }
    to {
      opacity: 0;
      scale: 1.6;
    }
  }

  .who {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }

  .who strong {
    overflow: hidden;
    font-family: var(--serif);
    font-size: 21px;
    font-weight: 600;
    line-height: 1.15;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }

  .tags span {
    padding: 2px 8px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--r-fg) 8%, transparent);
    color: var(--r-muted);
    font-size: 11px;
  }

  .hear {
    display: grid;
    place-items: center;
    flex: none;
    width: 44px;
    height: 44px;
    padding: 0;
    border: none;
    border-radius: 50%;
    background: var(--r-link);
    color: var(--r-bg);
    box-shadow: 0 4px 12px color-mix(in srgb, var(--r-link) 40%, transparent);
  }

  .hear:hover {
    filter: brightness(1.08);
  }

  .start {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    padding: 10px 16px;
    border: none;
    border-radius: 12px;
    background: var(--r-link);
    color: var(--r-bg);
    font-size: 13.5px;
    font-weight: 600;
  }

  .soft {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    align-self: flex-start;
    padding: 7px 12px;
    border: 1px solid var(--r-border);
    border-radius: 10px;
    background: transparent;
    color: var(--r-fg);
    font-size: 12.5px;
  }

  .soft:hover {
    border-color: var(--r-link);
  }

  .tabs {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 2px;
    padding: 3px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--r-fg) 7%, transparent);
  }

  .tabs button {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-width: 0;
    padding: 8px 4px;
    border: none;
    border-radius: 9px;
    background: transparent;
    color: color-mix(in srgb, var(--r-fg) 70%, transparent);
    font-size: 12.5px;
  }

  .tabs button.on {
    background: var(--r-bg);
    color: var(--r-link);
    font-weight: 600;
    box-shadow: 0 1px 3px rgb(0 0 0 / 0.18);
  }

  .tab-body,
  .column {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .columns {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(300px, 100%), 1fr));
    gap: 14px;
    align-items: start;
  }

  .models-title {
    margin: 8px 0 0;
    font-size: 13px;
    font-weight: 650;
    color: var(--r-muted);
  }

  /* The voices, each with a face of its own colour. */
  .voices {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .kin {
    font-size: 11.5px;
    color: var(--r-muted);
  }

  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(84px, 1fr));
    gap: 6px;
  }

  .tile {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 5px;
    min-width: 0;
    padding: 9px 4px 8px;
    border: 1px solid transparent;
    border-radius: 12px;
    background: color-mix(in srgb, var(--r-fg) 4%, transparent);
    color: var(--r-fg);
  }

  .tile:hover {
    border-color: color-mix(in srgb, var(--tint) 50%, transparent);
  }

  .tile.on {
    border-color: var(--tint);
    background: color-mix(in srgb, var(--tint) 16%, transparent);
  }

  .dot {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 50%;
    background: color-mix(in srgb, var(--tint) 30%, transparent);
    color: var(--tint);
    font-family: var(--serif);
    font-size: 15px;
    font-weight: 600;
  }

  .on .dot {
    background: var(--tint);
    color: #fff;
  }

  .tname {
    overflow: hidden;
    max-width: 100%;
    font-size: 12px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .wave {
    display: flex;
    align-items: center;
    gap: 2px;
    height: 14px;
  }

  .wave i {
    width: 3px;
    height: 100%;
    border-radius: 2px;
    background: currentColor;
    animation: wave 0.9s ease-in-out infinite;
  }

  .wave i:nth-child(2) {
    animation-delay: -0.3s;
  }

  .wave i:nth-child(3) {
    animation-delay: -0.6s;
  }

  @keyframes wave {
    0%,
    100% {
      scale: 1 0.35;
    }
    50% {
      scale: 1 1;
    }
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 12.5px;
    color: var(--r-muted);
  }

  select {
    width: 100%;
    border-color: var(--r-border);
    background: var(--r-bg);
    color: var(--r-fg);
  }

  .off {
    margin-top: 4px;
  }

  @media (prefers-reduced-motion: reduce) {
    .playing .ring,
    .wave i {
      animation: none;
    }
  }
</style>
