<script lang="ts">
  // The reading ambience: what plays now on a stage of light, and below it
  // the places, the music, the sounds and the user's songs. Colours come from
  // --a-* variables so that it fits the reader's theme and the main window.
  import { onMount } from 'svelte'
  import { open } from '@tauri-apps/plugin-dialog'
  import { errorMessage } from '../lib/api'
  import { PLAYERS, type InstrumentId } from '../lib/ambience/band'
  import { sceneArt, palette } from '../lib/ambience/palette'
  import { ENSEMBLES, LAYERS, MODES, sceneName, type Ensemble, type LayerId, type Scene } from '../lib/ambience/settings'
  import { ambience } from '../lib/ambience/store.svelte'
  import { prompt } from '../lib/dialog.svelte'
  import { msg, tr, trn } from '../lib/i18n.svelte'
  import { rise } from '../lib/motion'
  import { rangeFill } from '../lib/rangeFill'
  import AmbienceOrb from './AmbienceOrb.svelte'
  import Icon, { type IconName } from './Icon.svelte'
  import Switch from './Switch.svelte'

  interface Props {
    /** For the reader's narrow side panel. */
    compact?: boolean
  }

  let { compact = false }: Props = $props()

  const TABS = [
    { id: 'scenes', label: msg('Scenes'), icon: 'image' },
    { id: 'music', label: msg('Music||ambience'), icon: 'piano' },
    { id: 'sounds', label: msg('Sounds'), icon: 'rain' },
    { id: 'songs', label: msg('My songs'), icon: 'music' },
    { id: 'more', label: msg('Timer'), icon: 'moon' },
  ] as const
  type Tab = (typeof TABS)[number]['id']
  let tab = $state<Tab>('scenes')

  const LAYER_ICONS: Record<LayerId, IconName> = {
    rain: 'rain', thunder: 'thunder', wind: 'wind', waves: 'waves', stream: 'drop', birds: 'bird', night: 'stars', chimes: 'chimes',
    fire: 'fire', cat: 'cat', train: 'train', clock: 'clock', vinyl: 'vinyl', brown: 'noise', green: 'noise', pink: 'noise', white: 'noise',
  }
  const NOISE: Partial<Record<LayerId, string>> = { brown: '#a9744f', green: '#5fa777', pink: '#d889a5', white: '#b9bcc6' }
  const ENSEMBLE_ICONS: Record<Ensemble, IconName> = { auto: 'shuffle', guitar: 'guitar', piano: 'piano', electric: 'moon', harp: 'harp', strings: 'cello', glow: 'sparkle' }
  const NAMES: Record<InstrumentId, string> = { guitar: msg('guitar'), piano: msg('piano'), electric: msg('electric guitar'), cello: msg('cello'), harp: msg('harp') }
  const GROUPS = [msg('Nature'), msg('Indoors'), msg('Noise')] as const
  const TIMERS = [0, 15, 30, 45, 60, 90, 120]

  const s = $derived(ambience.value)
  const active = $derived(ambience.active)
  const hour = new Date().getHours()
  const colors = $derived(sceneArt(active?.id, s.soundscape.mode, hour))
  const on = $derived(LAYERS.filter((l) => s.layers[l.id].on))
  const title = $derived(
    active ? sceneName(active) : s.soundscape.on ? tr('{mode} soundscape', { mode: tr(MODES.find((m) => m.id === s.soundscape.mode)!.label) }) : tr('Your mix'),
  )
  /** Who is heard now, in words. */
  const playing = $derived.by(() => {
    if (!ambience.playing) return tr('Press play, or choose a scene')
    if (s.music.on && ambience.track && (ambience.turn === 'song' || !s.soundscape.on)) return ambience.track.title
    const who = !s.soundscape.on ? [] : ambience.band ? PLAYERS[ambience.band].map((i) => tr(NAMES[i])) : [tr('Soft lights').toLowerCase()]
    const all = [...who, ...on.map((l) => tr(l.label).toLowerCase())]
    const text = all.slice(0, 4).join(', ')
    return text.charAt(0).toUpperCase() + text.slice(1)
  })

  ambience.load()

  // ── Clock ──
  let now = $state(Date.now())
  let time = $state({ at: 0, lasts: 0 })
  $effect(() => {
    if (!ambience.playing) return
    const tick = () => {
      now = Date.now()
      time = ambience.musicTime()
    }
    tick()
    const id = setInterval(tick, 1000)
    return () => clearInterval(id)
  })
  const remaining = $derived(ambience.timerEnds ? Math.max(0, Math.ceil((ambience.timerEnds - now) / 60000)) : 0)
  const clock = (n: number) => `${Math.floor(n / 60)}:${String(Math.floor(n % 60)).padStart(2, '0')}`

  function tabKey(e: KeyboardEvent) {
    const step = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0
    if (!step) return
    e.preventDefault()
    const i = (TABS.findIndex((t) => t.id === tab) + step + TABS.length) % TABS.length
    tab = TABS[i].id
    ;(e.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-tab="${tab}"]`)?.focus()
  }

  async function saveMix() {
    const name = await prompt({ title: tr('Save this mix'), label: tr('Scene name'), value: '', confirmLabel: tr('Save scene'), maxLength: 60 })
    if (name) ambience.saveScene(name)
  }

  const sceneIcons = (scene: Scene): IconName[] => {
    const layers = (Object.keys(scene.layers) as LayerId[]).map((id) => LAYER_ICONS[id])
    const band = scene.soundscape ? [ENSEMBLE_ICONS[scene.soundscape.ensemble ?? 'auto']] : []
    return [...band, ...layers].slice(0, 4)
  }

  // ── Sounds: the last one touched shows its character ──
  let touched = $state<LayerId | null>(null)
  function toggleLayer(id: LayerId) {
    const next = !s.layers[id].on
    ambience.setLayer(id, { on: next })
    touched = next ? id : touched === id ? null : touched
  }

  // ── Music folder ──
  const lib = $derived(ambience.musicLibrary)
  let musicError = $state<string | null>(null)
  onMount(() => void ambience.loadMusic())

  async function pickMusicFolder() {
    musicError = null
    const path = await open({ directory: true, multiple: false, title: tr('Choose a folder with music') })
    if (typeof path !== 'string') return
    try {
      await ambience.chooseMusicFolder(path)
    } catch (e) {
      musicError = errorMessage(e)
    }
  }
</script>

{#snippet slider(label: string, value: number, set: (v: number) => void, ends?: [string, string])}
  <label class="slider">
    <span class="name">{label}</span>
    <input type="range" min="0" max="1" step="0.01" {value} use:rangeFill={value} oninput={(e) => set(Number(e.currentTarget.value))} aria-label={label} />
    {#if ends}<span class="ends"><span>{ends[0]}</span><span>{ends[1]}</span></span>{/if}
  </label>
{/snippet}

<div class="ambience" class:compact style:--c1={colors[0]} style:--c2={colors[1]} style:--c3={colors[2]}>
  <div class="stage" class:on={ambience.playing}>
    <div class="light"><AmbienceOrb size={260} {colors} /></div>
    <div class="top">
      {#if ambience.timerEnds}
        <span class="left"><Icon name="moon" size={13} /> {tr('{n} min left', { n: remaining })}</span>
      {/if}
      <button class="glass" onclick={() => ambience.surprise()} aria-label={tr('Surprise me')} title={tr('Surprise me: a mix made at random')}><Icon name="dice" size={16} /></button>
    </div>
    <div class="now">
      <button
        class="play"
        onclick={() => ambience.toggle()}
        aria-label={ambience.playing ? tr('Pause ambience') : tr('Play ambience')}
        title={ambience.playing ? tr('Pause') : tr('Play')}
      >
        <Icon name={ambience.playing ? 'pause' : 'play'} size={24} filled />
      </button>
      <div class="words">
        <strong>{title}</strong>
        <span title={playing}>{playing}</span>
      </div>
      {#if ambience.playing && ambience.band && s.soundscape.on && ambience.turn === 'band'}
        <button class="glass" onclick={() => ambience.skipPiece()} aria-label={tr('Another piece')} title={tr('Another piece')}><Icon name="skip-forward" size={15} /></button>
      {/if}
    </div>
    <label class="master">
      <Icon name="sound" size={15} />
      <input type="range" min="0" max="1" step="0.01" value={s.master} use:rangeFill={s.master} oninput={(e) => ambience.setMaster(Number(e.currentTarget.value))} aria-label={tr('Master volume')} />
    </label>
  </div>

  <div class="tabs" role="tablist" aria-label={tr('Ambience settings')} tabindex="-1" onkeydown={tabKey}>
    {#each TABS as t (t.id)}
      {@const live = t.id === 'music' ? s.soundscape.on : t.id === 'sounds' ? on.length > 0 : t.id === 'songs' ? s.music.on && !!lib?.tracks.length : t.id === 'more' && !!ambience.timerEnds}
      <button role="tab" data-tab={t.id} aria-selected={tab === t.id} tabindex={tab === t.id ? 0 : -1} class:on={tab === t.id} onclick={() => (tab = t.id)}>
        <span class="tab-icon" class:live><Icon name={t.icon} size={18} /></span>
        {tr(t.label)}
      </button>
    {/each}
  </div>

  {#key tab}
    <div class="page" role="tabpanel" in:rise={{ y: 5, duration: 180 }}>
      {#if tab === 'scenes'}
        <div class="scenes">
          {#each ambience.scenes as scene (scene.id)}
            {@const art = sceneArt(scene.id, scene.soundscape?.mode ?? 'read', hour)}
            <span class="scene-wrap">
              <button class="scene" class:on={active?.id === scene.id} aria-pressed={active?.id === scene.id} aria-label={sceneName(scene)} style:--s1={art[0]} style:--s2={art[1]} style:--s3={art[2]} onclick={() => ambience.useScene(scene)}>
                <span class="icons">{#each sceneIcons(scene) as icon, i (i)}<Icon name={icon} size={15} />{/each}</span>
                <span class="scene-name">{sceneName(scene)}</span>
              </button>
              {#if scene.id.startsWith('user-')}
                <button class="remove" onclick={() => ambience.deleteScene(scene)} aria-label={tr('Delete scene {name}', { name: scene.name })} title={tr('Delete scene')}><Icon name="close" size={12} /></button>
              {/if}
            </span>
          {/each}
          <button class="save" onclick={saveMix} title={tr('Save the current mix as a scene')}><Icon name="plus" size={18} /> {tr('Save mix')}</button>
        </div>
      {:else if tab === 'music'}
        <div class="moods" role="radiogroup" aria-label={tr('Mode')}>
          {#each MODES as m (m.id)}
            {@const [a, b] = palette(m.id, 12)}
            {@const chosen = s.soundscape.on && s.soundscape.mode === m.id}
            <button role="radio" aria-checked={chosen} aria-label={tr(m.label)} class:on={chosen} title={tr(m.hint)} style:--s1={a} style:--s2={b} onclick={() => ambience.setSoundscape({ on: true, mode: m.id })}>
              <i></i>{tr(m.label)}
            </button>
          {/each}
        </div>
        <h4>{tr('Who plays')}</h4>
        <div class="players" role="radiogroup" aria-label={tr('Who plays')}>
          {#each ENSEMBLES as e (e.id)}
            {@const chosen = s.soundscape.on && s.soundscape.ensemble === e.id}
            <button role="radio" aria-checked={chosen} aria-label={tr(e.label)} class:on={chosen} onclick={() => ambience.setSoundscape({ on: true, ensemble: e.id })}>
              <Icon name={ENSEMBLE_ICONS[e.id]} size={22} strokeWidth={1.5} />
              <span><strong>{tr(e.label)}</strong><small>{tr(e.hint)}</small></span>
            </button>
          {/each}
        </div>
        {#if s.soundscape.on}
          <div class="sliders">
            {@render slider(tr('Volume'), s.soundscape.volume, (volume) => ambience.setSoundscape({ volume }))}
            {@render slider(tr('Energy'), s.soundscape.energy, (energy) => ambience.setSoundscape({ energy }), [tr('Sparse'), tr('Lively')])}
            {@render slider(tr('Warmth'), s.soundscape.warmth, (warmth) => ambience.setSoundscape({ warmth }), [tr('Dark'), tr('Bright')])}
            {@render slider(tr('Space'), s.space, (space) => ambience.setOptions({ space }), [tr('Small room'), tr('Great hall')])}
          </div>
          <Switch
            label={tr('Respond to my reading')}
            description={tr('A soft note when you turn a page; calmer when you pause.')}
            checked={s.soundscape.reactToReading}
            onchange={(v) => ambience.setSoundscape({ reactToReading: v })}
          />
          <Switch label={tr('Follow the time of day')} description={tr('Brighter in the morning, deeper at night.')} checked={s.soundscape.adaptToTime} onchange={(v) => ambience.setSoundscape({ adaptToTime: v })} />
          <button class="text" onclick={() => ambience.setSoundscape({ on: false })}>{tr('Turn the music off')}</button>
        {/if}
      {:else if tab === 'sounds'}
        {#each GROUPS as group (group)}
          {@const shown = LAYERS.find((l) => l.id === touched && l.group === group && l.tone && s.layers[l.id].on)}
          <h4>{tr(group)}</h4>
          <div class="tiles">
            {#each LAYERS.filter((l) => l.group === group) as layer (layer.id)}
              {@const st = s.layers[layer.id]}
              <div class="tile" class:on={st.on} style:--level={st.on ? st.volume : 0} style:--tile={NOISE[layer.id]}>
                <button role="switch" aria-checked={st.on} aria-label={tr(layer.label)} onclick={() => toggleLayer(layer.id)}>
                  <Icon name={LAYER_ICONS[layer.id]} size={22} strokeWidth={1.5} />
                  <span>{tr(layer.label)}</span>
                </button>
                {#if st.on}
                  <input
                    type="range"
                    min="0"
                    max="1"
                    step="0.01"
                    value={st.volume}
                    use:rangeFill={st.volume}
                    onpointerdown={() => (touched = layer.id)}
                    onfocus={() => (touched = layer.id)}
                    oninput={(e) => ambience.setLayer(layer.id, { volume: Number(e.currentTarget.value) })}
                    aria-label={tr('{layer} volume', { layer: tr(layer.label) })}
                  />
                {/if}
              </div>
            {/each}
          </div>
          {#if shown}
            {@const st = s.layers[shown.id]}
            <label class="character" in:rise={{ y: -4, duration: 160 }}>
              <span>{tr(shown.tone![0])}</span>
              <input type="range" min="0" max="1" step="0.01" value={st.tone} use:rangeFill={st.tone} oninput={(e) => ambience.setLayer(shown.id, { tone: Number(e.currentTarget.value) })} aria-label={tr('{layer} character', { layer: tr(shown.label) })} />
              <span>{tr(shown.tone![1])}</span>
            </label>
          {/if}
        {/each}
        <Switch label={tr('Living sounds')} description={tr('They come and go a little, as they do outside.')} checked={s.drift} onchange={(drift) => ambience.setOptions({ drift })} />
      {:else if tab === 'songs'}
        {#if !lib?.folder}
          <button class="choose" onclick={pickMusicFolder}>
            <Icon name="music" size={26} strokeWidth={1.4} />
            <strong>{tr('Choose a music folder…')}</strong>
            <small>{tr('Your own songs, mixed with the ambience. MP3, OGG, FLAC, M4A or WAV.')}</small>
          </button>
        {:else if lib.tracks.length === 0}
          <p class="empty">{tr('No music found in {folder}.', { folder: lib.folder })}</p>
        {:else}
          <Switch label={tr('Play my music')} description={trn(lib.tracks.length, '{n} track', '{n} tracks')} checked={s.music.on} onchange={(v) => ambience.setMusic({ on: v })} />
          {#if s.music.on}
            <div class="song" in:rise={{ y: 4, duration: 200 }}>
              <span class="track-title" title={ambience.track?.title}>{ambience.track?.title ?? '—'}</span>
              {#if ambience.track?.folder}<span class="track-folder">{ambience.track.folder}</span>{/if}
              <div class="bar">
                <span>{clock(time.at)}</span>
                <input type="range" min="0" max="1" step="0.001" disabled={!time.lasts} value={time.lasts ? time.at / time.lasts : 0} use:rangeFill={time} onchange={(e) => ambience.seekMusic(Number(e.currentTarget.value))} aria-label={tr('Position in the song')} />
                <span>{time.lasts ? clock(time.lasts) : '–:––'}</span>
              </div>
              <div class="transport">
                <button class:on={s.music.shuffle} onclick={() => ambience.setMusic({ shuffle: !s.music.shuffle })} aria-label={tr('Shuffle')} aria-pressed={s.music.shuffle} title={tr('Shuffle')}><Icon name="shuffle" size={16} /></button>
                <button onclick={() => ambience.prevTrack()} aria-label={tr('Previous track')} title={tr('Previous track')}><Icon name="skip-back" size={17} /></button>
                <button onclick={() => ambience.nextTrack()} aria-label={tr('Next track')} title={tr('Next track')}><Icon name="skip-forward" size={17} /></button>
              </div>
            </div>
            <div class="sliders">{@render slider(tr('Music volume'), s.music.volume, (volume) => ambience.setMusic({ volume }))}</div>
            {#if s.soundscape.on && s.soundscape.ensemble !== 'glow'}
              <Switch label={tr('Take turns with the instruments')} description={tr('A piece by the instruments, one of your songs, and so on.')} checked={s.music.turns} onchange={(turns) => ambience.setMusic({ turns })} />
            {/if}
          {/if}
        {/if}
        {#if lib?.folder}
          <div class="folder">
            <button class="text" onclick={pickMusicFolder} title={lib.folder}>{tr('Change folder')}</button>
            <button class="text quiet" onclick={() => ambience.forgetMusicFolder()}>{tr('Stop using it')}</button>
          </div>
        {/if}
        {#if musicError}<p class="error">{musicError}</p>{/if}
      {:else}
        <h4>{tr('Sleep timer')}</h4>
        <div class="timers" role="radiogroup" aria-label={tr('Sleep timer')}>
          {#each TIMERS as m (m)}
            <button class:on={s.timerMinutes === m} role="radio" aria-checked={s.timerMinutes === m} onclick={() => ambience.setTimer(m)}>{m ? tr('{m} min', { m }) : tr('Off')}</button>
          {/each}
        </div>
        <p class="hint">{tr('The sound fades out slowly at the end.')}</p>
        <h4>{tr('While you read')}</h4>
        <Switch label={tr('Start when I open a book')} checked={s.autoStart} onchange={(v) => ambience.setOptions({ autoStart: v })} />
        <Switch label={tr('Page-turn sound')} description={tr('A soft paper sound on every page.')} checked={s.pageTurn} onchange={(v) => ambience.setOptions({ pageTurn: v })} />
        {#if s.pageTurn}
          <div class="sliders">{@render slider(tr('Page sound volume'), s.pageTurnVolume, (pageTurnVolume) => ambience.setOptions({ pageTurnVolume }))}</div>
        {/if}
      {/if}
    </div>
  {/key}
</div>

<style>
  .ambience {
    --a-fg: var(--r-fg, var(--text));
    --a-muted: var(--r-muted, var(--muted));
    --a-border: var(--r-border, var(--border));
    --a-accent: var(--r-link, var(--accent));
    --a-card: var(--r-bg, var(--surface));
    --a-hover: var(--r-hover, var(--surface-2));
    color: var(--a-fg);
    container-type: inline-size;
  }

  input[type='range'] {
    min-width: 0;
    --range-accent: var(--a-accent);
    --range-track: var(--a-border);
  }

  /* ── The stage ── */

  .stage {
    position: relative;
    overflow: hidden;
    isolation: isolate;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 12px;
    min-height: 212px;
    padding: 12px 16px 14px;
    border-radius: 20px;
    color: #fff;
    background: linear-gradient(165deg, color-mix(in srgb, var(--c3) 78%, #000), color-mix(in srgb, var(--c3) 45%, #07060d));
    transition: background 900ms ease;
  }

  .light {
    position: absolute;
    z-index: -1;
    top: -92px;
    left: 50%;
    translate: -50% 0;
  }

  /* So that the words are read over any light. */
  .stage::after {
    content: '';
    position: absolute;
    z-index: -1;
    inset: 30% 0 0;
    background: linear-gradient(transparent, rgb(10 6 18 / 0.78));
  }

  .top {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    min-height: 34px;
  }

  .left {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    margin-right: auto;
    font-size: 12.5px;
  }

  .glass {
    flex: none;
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    padding: 0;
    border: 1px solid rgb(255 255 255 / 0.22);
    border-radius: 50%;
    background: rgb(255 255 255 / 0.14);
    color: #fff;
  }

  .glass:hover:not(:disabled) {
    background: rgb(255 255 255 / 0.28);
  }

  .stage button:focus-visible {
    outline: 2px solid #fff;
    outline-offset: 2px;
  }

  .now {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-top: auto;
  }

  .play {
    flex: none;
    display: grid;
    place-items: center;
    width: 56px;
    height: 56px;
    padding: 0;
    border: none;
    border-radius: 50%;
    background: #fff;
    color: color-mix(in srgb, var(--c3) 70%, #000);
    box-shadow: 0 6px 22px rgb(0 0 0 / 0.35);
    transition: transform 220ms var(--ease);
  }

  .play:hover:not(:disabled) {
    background: #fff;
    transform: scale(1.06);
  }

  .words {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .words strong {
    font-family: var(--serif);
    font-size: 22px;
    font-weight: 600;
    line-height: 1.15;
    text-wrap: balance;
  }

  .words span {
    display: -webkit-box;
    overflow: hidden;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    font-size: 12.5px;
    line-height: 1.35;
    color: rgb(255 255 255 / 0.84);
  }

  .master {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .master input {
    flex: 1;
    --range-accent: #fff;
    --range-track: rgb(255 255 255 / 0.3);
  }

  /* ── Tabs ── */

  .tabs {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 2px;
    margin: 12px 0 14px;
    border-bottom: 1px solid var(--a-border);
  }

  .tabs button {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    min-width: 0;
    padding: 7px 0 8px;
    border: none;
    border-bottom: 2px solid transparent;
    border-radius: 10px 10px 0 0;
    margin-bottom: -1px;
    background: transparent;
    color: var(--a-muted);
    font-size: 11.5px;
    white-space: nowrap;
  }

  .tabs button:hover:not(:disabled) {
    background: var(--a-hover);
    color: var(--a-fg);
  }

  .tabs button.on {
    border-bottom-color: var(--a-accent);
    color: var(--a-accent);
    font-weight: 600;
  }

  .tabs button:focus-visible,
  .page button:focus-visible {
    outline: 2px solid var(--a-accent);
    outline-offset: -2px;
  }

  .tab-icon {
    position: relative;
  }

  .tab-icon.live::after {
    content: '';
    position: absolute;
    top: -2px;
    right: -7px;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--a-accent);
  }

  h4 {
    margin: 16px 0 8px;
    font-size: 13px;
    font-weight: 600;
    color: var(--a-fg);
  }

  .page > h4:first-child {
    margin-top: 0;
  }

  /* ── Scenes ── */

  .scenes {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(132px, 45%), 1fr));
    gap: 10px;
  }

  .scene-wrap {
    position: relative;
    display: grid;
  }

  .scene {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 12px;
    min-height: 88px;
    padding: 11px 12px;
    border: none;
    border-radius: 14px;
    color: #fff;
    text-align: left;
    background:
      linear-gradient(transparent 30%, rgb(10 6 18 / 0.5)),
      radial-gradient(120% 110% at 85% 0%, var(--s1), transparent 62%),
      linear-gradient(150deg, var(--s2), var(--s3));
    transition: transform 200ms var(--ease);
  }

  .scene:hover:not(:disabled) {
    background:
      linear-gradient(transparent 30%, rgb(10 6 18 / 0.5)),
      radial-gradient(120% 110% at 85% 0%, var(--s1), transparent 72%),
      linear-gradient(150deg, var(--s2), var(--s3));
    transform: translateY(-2px);
  }

  .scene.on {
    box-shadow:
      0 0 0 2px var(--a-card),
      0 0 0 4px var(--a-accent);
  }

  .icons {
    display: flex;
    gap: 7px;
  }

  .scene-name {
    font-weight: 600;
    font-size: 13.5px;
    line-height: 1.2;
    text-shadow: 0 1px 3px rgb(0 0 0 / 0.45);
  }

  .remove {
    position: absolute;
    top: 6px;
    right: 6px;
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    padding: 0;
    border: none;
    border-radius: 50%;
    background: rgb(10 6 18 / 0.45);
    color: #fff;
  }

  .remove:hover:not(:disabled) {
    background: var(--danger);
  }

  .save {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 5px;
    min-height: 88px;
    border: 1.5px dashed var(--a-border);
    border-radius: 14px;
    background: transparent;
    color: var(--a-muted);
    font-size: 13px;
  }

  .save:hover:not(:disabled) {
    border-color: var(--a-accent);
    background: transparent;
    color: var(--a-accent);
  }

  /* ── Music ── */

  .moods {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(110px, 45%), 1fr));
    gap: 8px;
  }

  .moods button {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 9px 11px;
    border: 1px solid var(--a-border);
    border-radius: 12px;
    background: var(--a-card);
    color: var(--a-fg);
  }

  .moods i {
    flex: none;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: radial-gradient(circle at 32% 28%, var(--s1), var(--s2) 85%);
  }

  .players {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(210px, 100%), 1fr));
    gap: 4px 8px;
  }

  .players button {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 10px;
    border: 1px solid transparent;
    border-radius: 12px;
    background: transparent;
    color: var(--a-fg);
    text-align: left;
  }

  .players :global(svg) {
    color: var(--a-muted);
  }

  .players span {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .players strong {
    font-size: 13.5px;
    font-weight: 600;
  }

  .players small {
    font-size: 12px;
    color: var(--a-muted);
  }

  .moods button:hover:not(:disabled),
  .players button:hover:not(:disabled) {
    background: var(--a-hover);
  }

  .moods button.on,
  .players button.on {
    border-color: var(--a-accent);
    background: color-mix(in srgb, var(--a-accent) 10%, transparent);
  }

  .players button.on :global(svg) {
    color: var(--a-accent);
  }

  .sliders {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(240px, 100%), 1fr));
    gap: 12px 28px;
    margin: 14px 0 6px;
  }

  .slider {
    display: grid;
    grid-template-columns: minmax(64px, auto) 1fr;
    align-items: center;
    column-gap: 12px;
    font-size: 13px;
  }

  .ends {
    grid-column: 2;
    display: flex;
    justify-content: space-between;
    font-size: 11.5px;
    color: var(--a-muted);
  }

  /* ── Sounds ── */

  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(92px, 30%), 1fr));
    gap: 8px;
  }

  .tile {
    --tint: var(--tile, var(--a-accent));
    position: relative;
    isolation: isolate;
    overflow: hidden;
    display: flex;
    flex-direction: column;
    height: 96px;
    border: 1px solid var(--a-border);
    border-radius: 14px;
    background: var(--a-card);
    transition: border-color 200ms ease;
  }

  /* It fills up with its volume. */
  .tile::before {
    content: '';
    position: absolute;
    z-index: -1;
    inset: 0;
    background: color-mix(in srgb, var(--tint) 24%, transparent);
    transform-origin: bottom;
    transform: scaleY(var(--level));
    transition: transform 260ms var(--ease);
  }

  .tile.on {
    border-color: var(--tint);
  }

  .tile button {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-height: 0;
    padding: 6px 4px;
    border: none;
    border-radius: 13px;
    background: transparent;
    color: var(--a-muted);
    font-size: 12px;
    line-height: 1.15;
    text-align: center;
  }

  .tile button:hover:not(:disabled) {
    background: transparent;
    color: var(--a-fg);
  }

  .tile :global(svg) {
    color: var(--tile, currentColor);
  }

  .tile.on button {
    color: var(--a-fg);
    font-weight: 600;
  }

  .tile input {
    width: calc(100% - 20px);
    margin: 0 10px 9px;
    --range-accent: var(--tint);
  }

  .character {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 8px;
    padding: 8px 12px;
    border-radius: 12px;
    background: var(--a-hover);
    font-size: 12px;
    color: var(--a-muted);
  }

  .character input {
    flex: 1;
  }

  /* ── The user's songs ── */

  .choose {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    width: 100%;
    padding: 26px 18px;
    border: 1.5px dashed var(--a-border);
    border-radius: 16px;
    background: transparent;
    color: var(--a-fg);
    text-align: center;
  }

  .choose:hover:not(:disabled) {
    border-color: var(--a-accent);
    background: var(--a-hover);
  }

  .choose :global(svg) {
    color: var(--a-accent);
  }

  .choose small,
  .empty,
  .hint {
    font-size: 12.5px;
    color: var(--a-muted);
  }

  .empty,
  .hint {
    margin: 8px 0 0;
  }

  .song {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin: 6px 0;
    padding: 14px;
    border-radius: 16px;
    background: var(--a-hover);
  }

  .track-title,
  .track-folder {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .track-title {
    font-family: var(--serif);
    font-size: 16px;
    font-weight: 600;
  }

  .track-folder {
    font-size: 12px;
    color: var(--a-muted);
  }

  .bar {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 8px;
    font-size: 11.5px;
    font-variant-numeric: tabular-nums;
    color: var(--a-muted);
  }

  .bar input {
    flex: 1;
  }

  .transport {
    display: flex;
    justify-content: center;
    gap: 10px;
  }

  .transport button {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    padding: 0;
    border: none;
    border-radius: 50%;
    background: transparent;
    color: var(--a-fg);
  }

  .transport button:hover:not(:disabled) {
    background: var(--a-card);
  }

  .transport button.on {
    color: var(--a-accent);
  }

  .folder {
    display: flex;
    justify-content: space-between;
    margin-top: 10px;
  }

  .error {
    margin: 8px 0 0;
    font-size: 12.5px;
    color: var(--danger);
  }

  /* ── Timer ── */

  .timers {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(76px, 1fr));
    gap: 8px;
  }

  .timers button {
    padding: 9px 4px;
    border: 1px solid var(--a-border);
    border-radius: 12px;
    background: var(--a-card);
    color: var(--a-fg);
    font-size: 13px;
  }

  .timers button:hover:not(:disabled) {
    background: var(--a-hover);
  }

  .timers button.on {
    border-color: var(--a-accent);
    background: color-mix(in srgb, var(--a-accent) 10%, transparent);
    color: var(--a-accent);
    font-weight: 600;
  }

  .text {
    padding: 6px 4px;
    border: none;
    background: transparent;
    color: var(--a-accent);
    font-size: 12.5px;
  }

  .text.quiet {
    color: var(--a-muted);
  }

  .text:hover:not(:disabled) {
    background: transparent;
    text-decoration: underline;
  }

  .ambience :global(.row) {
    color: var(--a-fg);
  }

  .ambience :global(.description) {
    color: var(--a-muted);
  }
</style>
