<script lang="ts">
  // How PDF files are shown. Used by their reader and by Settings.
  import { msg, tr } from '../lib/i18n.svelte'
  import PageLook from './PageLook.svelte'
  import { GROUPS, type PdfFit } from './readerSettings'
  import Segmented from './Segmented.svelte'
  import Group from './ui/Group.svelte'
  import { readerSettings } from './settingsStore.svelte'
  import Toggle from './ui/Toggle.svelte'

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
  <Group title={tr('How pages are shown')}>
  <Segmented label={tr('Fit')} value={fit ?? s.pdfFit} onpick={pickFit} options={[['width', msg('Width'), 'fitWidth'], ['page', msg('Whole page'), 'fitScreen']]} />
  <Segmented label={tr('Between pages')} value={s.pdfGap} onpick={(pdfGap) => set({ pdfGap })} options={[['none', msg('No gap')], ['small', msg('Small gap')]]} />
  <Toggle label={tr('Reading guide')} hint={tr('A band follows the pointer over the line you read, and the rest gets darker. Helps to keep your place.')} checked={s.guide} onchange={(guide) => set({ guide })} />
  </Group>
  <PageLook theme={s.pdfTheme} color={s.pdfColor} brightness={s.pdfBrightness} contrast={s.pdfContrast} oncontrast={(pdfContrast) => set({ pdfContrast })} ontheme={(pdfTheme) => set({ pdfTheme })} oncolor={(pdfColor) => set({ pdfColor })} onbrightness={(pdfBrightness) => set({ pdfBrightness })} onreset={() => (readerSettings.reset(GROUPS.pdf), onfit?.('width'))} />
</div>

<style>
  .pdf {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .pdf :global(.body > .label:first-child) {
    margin-top: 0;
  }
</style>
