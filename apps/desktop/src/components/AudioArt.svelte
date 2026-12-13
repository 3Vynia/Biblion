<script lang="ts">
  // An audiobook, drawn the way chosen in Settings.
  import type { AudioArtProps, AudioLook } from '../lib/audioArt'
  import { ui } from '../lib/uiSettings.svelte'
  import Cassette from './Cassette.svelte'
  import CompactDisc from './CompactDisc.svelte'

  let { look, ...rest }: AudioArtProps & { look?: AudioLook } = $props()

  const Art = $derived((look ?? ui.value.audioLook) === 'cassette' ? Cassette : CompactDisc)
</script>

<Art {...rest} />
