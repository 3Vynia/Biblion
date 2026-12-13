<script lang="ts">
  // An audiobook, drawn the way chosen in Settings.
  import type { AudioArtProps, AudioLook } from '../lib/audioArt'
  import { ui } from '../lib/uiSettings.svelte'
  import BookCover from './BookCover.svelte'
  import Cassette from './Cassette.svelte'
  import CompactDisc from './CompactDisc.svelte'

  let { look, ...rest }: AudioArtProps & { look?: AudioLook } = $props()

  const chosen = $derived(look ?? ui.value.audioLook)
</script>

{#if chosen === 'classic'}
  <div class="audio-art classic" aria-hidden="true"><BookCover title={rest.title} author={rest.author} coverKey={null} src={rest.art} /></div>
{:else if chosen === 'cassette'}
  <Cassette {...rest} />
{:else}
  <CompactDisc {...rest} />
{/if}

<style>
  .classic {
    width: 100%;
    aspect-ratio: 2 / 3;
    border-radius: 3px 6px 6px 3px;
    overflow: hidden;
    box-shadow: 0 6px 16px rgb(0 0 0 / 0.38);
  }
</style>
