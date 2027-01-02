<script lang="ts">
  // How pages that are pictures are shown: comics, and scanned books (DjVu),
  // each with its own settings. Used by their reader and by Settings.
  import { msg, tr } from '../lib/i18n.svelte'
  import PageLook from './PageLook.svelte'
  import { GROUPS, pagedPatch, pagedSettings, type PagedKind, type PagedSettings } from './readerSettings'
  import Segmented from './Segmented.svelte'
  import Group from './ui/Group.svelte'
  import Toggle from './ui/Toggle.svelte'
  import { readerSettings } from './settingsStore.svelte'

  let { kind = 'comic' }: { kind?: PagedKind } = $props()

  const s = $derived(pagedSettings(readerSettings.value, kind))
  const set = (patch: Partial<PagedSettings>) => readerSettings.update(pagedPatch(kind, patch))
</script>

<div class="comic">
  <Group title={tr('How pages are shown')}>
  <Segmented label={tr('Layout')} value={s.mode} onpick={(mode) => set({ mode })} options={[['pages', msg('Pages'), 'twoPages'], ['strip', msg('Strip'), 'strip']]} />
  {#if s.mode === 'pages'}
    <Segmented label={tr('Fit')} value={s.fit} onpick={(fit) => set({ fit })} options={[['screen', msg('Screen'), 'fitScreen'], ['width', msg('Width'), 'fitWidth'], ['height', msg('Height'), 'fitHeight']]} />
    <Segmented label={tr('Spread')} value={s.spread} onpick={(spread) => set({ spread })} options={[['auto', msg('Two pages'), 'twoPages'], ['single', msg('One page'), 'onePage']]} />
  {:else}
    <Segmented label={tr('Strip width')} value={s.stripWidth} onpick={(stripWidth) => set({ stripWidth })} options={[['narrow', msg('Narrow')], ['normal', msg('Normal')], ['full', msg('Full')]]} />
    <Segmented label={tr('Between pages')} value={s.gap} onpick={(gap) => set({ gap })} options={[['none', msg('No gap')], ['small', msg('Small gap')]]} />
  {/if}
  {#if kind === 'scan'}
    <Toggle label={tr('Reading guide')} hint={tr('A band follows the pointer over the line you read, and the rest gets darker. Helps to keep your place.')} checked={readerSettings.value.guide} onchange={(guide) => readerSettings.update({ guide })} />
  {/if}
  {#if kind === 'comic'}
    <Segmented label={tr('Direction')} value={s.direction} onpick={(direction) => set({ direction })} wrap options={[['ltr', msg('Left to right'), 'arrowRight'], ['rtl', msg('Manga (right to left)'), 'arrowLeft']]} />
  {/if}
  </Group>
  <PageLook theme={s.theme} color={s.color} brightness={s.brightness} contrast={s.contrast} oncontrast={(contrast) => set({ contrast })} ontheme={(theme) => set({ theme })} oncolor={(color) => set({ color })} onbrightness={(brightness) => set({ brightness })} onreset={() => readerSettings.reset(GROUPS[kind])} />
</div>

<style>
  .comic {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .comic :global(.body > .label:first-child) {
    margin-top: 0;
  }
</style>
