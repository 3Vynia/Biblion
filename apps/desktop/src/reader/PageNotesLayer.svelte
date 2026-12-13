<script lang="ts">
  // What floats over the pages: the menu for what was just chosen, and the
  // card of a highlight.
  import { DEFAULT_HIGHLIGHT } from '../lib/highlights'
  import AnnotationCard from './AnnotationCard.svelte'
  import type { PageNotes } from './pageNotes.svelte'
  import SelectionMenu from './SelectionMenu.svelte'

  interface Props {
    notes: PageNotes
    oncopy?: () => void
    ondefine?: () => void
  }

  let { notes, oncopy, ondefine }: Props = $props()
</script>

{#if notes.chosen}
  <SelectionMenu
    x={notes.chosen.x}
    y={notes.chosen.y}
    onhighlight={(color) => notes.highlight(color)}
    onnote={() => notes.highlight(DEFAULT_HIGHLIGHT, true)}
    oncopy={notes.chosen.text ? oncopy : undefined}
    {ondefine}
  />
{/if}

{#if notes.card}
  {#key notes.card.annotation.id}
    <AnnotationCard
      annotation={notes.card.annotation}
      x={notes.card.x}
      y={notes.card.y}
      editing={notes.card.editing}
      onrecolor={(color) => notes.card && notes.recolor(notes.card.annotation, color)}
      onsavenote={(note) => (notes.card ? notes.saveNote(notes.card.annotation, note) : undefined)}
      ondelete={() => notes.card && notes.remove(notes.card.annotation)}
      onclose={() => (notes.card = null)}
    />
  {/key}
{/if}
