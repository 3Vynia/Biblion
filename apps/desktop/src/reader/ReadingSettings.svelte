<script lang="ts">
  import Select from '../components/Select.svelte'
  // Settings → Reading: one tab for each kind of book, its settings next to
  // a page that shows them as they change.
  import Icon, { type IconName } from '../components/Icon.svelte'
  import { formatNumber, msg, tr } from '../lib/i18n.svelte'
  import { player, SPEEDS } from '../lib/listen/player.svelte'
  import { ui } from '../lib/uiSettings.svelte'
  import ComicSettings from './ComicSettings.svelte'
  import PagePreview from './PagePreview.svelte'
  import PdfSettings from './PdfSettings.svelte'
  import { pagedSettings } from './readerSettings'
  import SettingsPanel from './SettingsPanel.svelte'
  import { readerSettings } from './settingsStore.svelte'
  import TextPreview from './TextPreview.svelte'
  import Group from './ui/Group.svelte'
  import Slider from './ui/Slider.svelte'

  type Kind = 'text' | 'pdf' | 'comic' | 'scan' | 'audio'
  const KINDS: [Kind, string, string, IconName][] = [
    ['text', msg('Books'), msg('EPUB, FB2, TXT, DOCX and more'), 'books'],
    ['pdf', msg('PDF'), msg('Documents and papers'), 'file'],
    ['comic', msg('Comics and manga'), msg('CBZ, CBR, CB7, CBT'), 'image'],
    ['scan', msg('Scanned books'), msg('DjVu'), 'layers'],
    ['audio', msg('Audiobooks'), msg('M4B and MP3 folders'), 'headphones'],
  ]
  let kind = $state<Kind>('text')

  const s = $derived(readerSettings.value)
  const paged = $derived(kind === 'comic' || kind === 'scan' ? pagedSettings(s, kind) : null)
</script>

<div
  class="reading-settings"
  style:--r-bg="var(--surface)"
  style:--r-fg="var(--text)"
  style:--r-link="var(--accent)"
  style:--r-border="var(--border)"
  style:--r-muted="var(--muted)"
  style:--r-hover="color-mix(in srgb, var(--text) 6%, transparent)"
>
  <div class="kinds" role="tablist" aria-label={tr('Kind of book')}>
    {#each KINDS as [id, name, formats, icon] (id)}
      <button role="tab" aria-label={tr(name)} title={tr(name)} aria-selected={kind === id} class:on={kind === id} onclick={() => (kind = id)}>
        <span class="k-icon"><Icon name={icon} size={18} /></span>
        <span class="k-text"><strong>{tr(name)}</strong><small>{tr(formats)}</small></span>
      </button>
    {/each}
  </div>

  <div class="pane" class:solo={kind === 'audio'} role="tabpanel">
    {#if kind !== 'audio'}
      <div class="look">
        {#if kind === 'text'}
          <TextPreview {s} />
        {:else if kind === 'pdf'}
          <PagePreview kind="pdf" {s} theme={s.pdfTheme} color={s.pdfColor} brightness={s.pdfBrightness} contrast={s.pdfContrast} layout={s.pdfFit === 'page' ? 'one' : 'strip'} />
        {:else if paged}
          <PagePreview
            kind={kind === 'scan' ? 'scan' : 'comic'}
            {s}
            theme={paged.theme}
            color={paged.color}
            brightness={paged.brightness}
            contrast={paged.contrast}
            layout={paged.mode === 'strip' ? 'strip' : paged.spread === 'auto' ? 'two' : 'one'}
            rtl={paged.direction === 'rtl'}
          />
        {/if}
      </div>
    {/if}
    <div class="controls">
      {#if kind === 'text'}
        <SettingsPanel wide />
      {:else if kind === 'pdf'}
        <PdfSettings />
      {:else if kind === 'comic'}
        <ComicSettings />
      {:else if kind === 'scan'}
        <ComicSettings kind="scan" />
      {:else}
        <Group title={tr('Listening')}>
          <label class="row">
            <span>{tr('Speed')}<small>{tr('How fast audiobooks are read to you.')}</small></span>
            <Select compact label={tr('Speed')} value={player.speed} options={[...new Set([...SPEEDS, player.speed])].sort((a, b) => a - b).map((speed) => ({ value: speed, label: `${formatNumber(speed)}×` }))} onchange={(v) => player.setSpeed(v)} />
          </label>
          <Slider label={tr('Going back')} value={ui.value.listenBack} min={5} max={120} step={5} initial={15} shown={tr('{n} s', { n: ui.value.listenBack })} onchange={(listenBack) => ui.update({ listenBack })} />
          <Slider label={tr('Going forward')} value={ui.value.listenForward} min={10} max={300} step={5} initial={30} shown={tr('{n} s', { n: ui.value.listenForward })} onchange={(listenForward) => ui.update({ listenForward })} />
        </Group>
      {/if}
    </div>
  </div>
</div>

<style>
  .reading-settings {
    container-type: inline-size;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .kinds {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 6px;
  }

  .kinds button {
    display: flex;
    align-items: center;
    gap: 9px;
    min-width: 0;
    padding: 9px 10px;
    border: 1px solid var(--border);
    border-radius: 14px;
    background: var(--surface);
    color: var(--text);
    text-align: left;
  }

  .kinds button:hover {
    border-color: color-mix(in srgb, var(--accent) 50%, var(--border));
  }

  .kinds button.on {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 10%, var(--surface));
  }

  .k-icon {
    display: grid;
    place-items: center;
    flex: none;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    background: var(--surface-2);
    color: var(--muted);
  }

  .on .k-icon {
    background: var(--accent);
    color: var(--accent-text);
  }

  .k-text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .k-text strong {
    overflow: hidden;
    font-size: 13px;
    font-weight: 650;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .k-text small {
    overflow: hidden;
    font-size: 11px;
    color: var(--muted);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .pane {
    display: grid;
    grid-template-columns: minmax(260px, 0.85fr) minmax(0, 1.25fr);
    gap: 18px;
    align-items: start;
  }

  .pane.solo {
    grid-template-columns: minmax(0, 560px);
  }

  .look {
    position: sticky;
    top: 12px;
    height: 440px;
  }

  .controls {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-width: 0;
  }

  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    font-size: 13px;
  }

  .row span {
    display: flex;
    flex-direction: column;
  }

  .row small {
    font-size: 11.5px;
    color: var(--muted);
  }

  @container (max-width: 900px) {
    .k-text small {
      display: none;
    }
  }

  /* Narrower still, only the picture of each kind, its name told on hover. */
  @container (max-width: 640px) {
    .k-text {
      display: none;
    }

    .kinds button {
      justify-content: center;
    }
  }

  @media (max-width: 980px) {
    .pane {
      grid-template-columns: 1fr;
    }

    .look {
      position: static;
      height: 320px;
    }
  }
</style>
