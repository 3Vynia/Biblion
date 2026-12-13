<script lang="ts">
  // How PDF files are shown. Used by their reader and by Settings.
  import { msg, tr } from '../lib/i18n.svelte'
  import PageLook from './PageLook.svelte'
  import { GROUPS, type PdfFit } from './readerSettings'
  import Segmented from './Segmented.svelte'
  import { readerSettings } from './settingsStore.svelte'

  /** `fit`: what the open document uses, which a zoom by hand changes. */
  let { fit, onfit }: { fit?: PdfFit | 'custom'; onfit?: (fit: PdfFit) => void } = $props()

  const s = $derived(readerSettings.value)
  const set = readerSettings.update.bind(readerSettings)

  function pickFit(pdfFit: PdfFit | 'custom') {
    if (pdfFit === 'custom') return
    set({ pdfFit })
    onfit?.(pdfFit)
  }
</script>

<div class="pdf">
  <Segmented label={tr('Fit')} value={fit ?? s.pdfFit} onpick={pickFit} options={[['width', msg('Width'), 'fitWidth'], ['page', msg('Whole page'), 'fitScreen']]} />
  <Segmented label={tr('Between pages')} value={s.pdfGap} onpick={(pdfGap) => set({ pdfGap })} options={[['none', msg('No gap')], ['small', msg('Small gap')]]} />
  <PageLook theme={s.pdfTheme} brightness={s.pdfBrightness} ontheme={(pdfTheme) => set({ pdfTheme })} onbrightness={(pdfBrightness) => set({ pdfBrightness })} onreset={() => (readerSettings.reset(GROUPS.pdf), onfit?.('width'))} />
  <p>{tr('Night and console themes invert the page colours.')}</p>
</div>

<style>
  .pdf {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .pdf > :global(.label:first-child) {
    margin-top: 0;
  }

  p {
    margin: 6px 0 0;
    color: var(--r-muted);
    font-size: 12px;
  }
</style>
