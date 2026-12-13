<script lang="ts">
  // An audiobook is a cassette tape, with its cover printed on the label. The
  // tape goes from the left reel to the right one as the book is heard, and
  // the reels turn while it plays.
  import type { AudioArtProps } from '../lib/audioArt'
  import { placeholderHue } from '../lib/format'

  let { title, author, art = null, progress = 0, playing = false }: AudioArtProps = $props()

  const LEFT = 57.5
  const RIGHT = 142.5
  /** The middle of the picture, below the strip with the title. */
  const AXIS = 65.5
  const EMPTY = 19
  const FULL = 57

  // The area of tape is what moves from one reel to the other, not the radius.
  const radius = (share: number) => Math.sqrt(EMPTY ** 2 + Math.min(1, Math.max(0, share)) * (FULL ** 2 - EMPTY ** 2))
  const id = $props.id()

  let broken = $state<string | null>(null)
  const picture = $derived(art && broken !== art ? art : null)
</script>

<div class="audio-art cassette" class:playing style:--hue={placeholderHue(title)} aria-hidden="true">
  <svg viewBox="0 0 200 128">
    <defs>
      <linearGradient id="{id}-shell" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" stop-color="#4a4846" />
        <stop offset="0.08" stop-color="#34322f" />
        <stop offset="0.75" stop-color="#262422" />
        <stop offset="1" stop-color="#191816" />
      </linearGradient>
      <linearGradient id="{id}-foot" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" stop-color="#474542" />
        <stop offset="0.12" stop-color="#35332f" />
        <stop offset="1" stop-color="#22201e" />
      </linearGradient>
      <linearGradient id="{id}-glass" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0" stop-color="#fff" stop-opacity="0.34" />
        <stop offset="0.45" stop-color="#fff" stop-opacity="0.05" />
        <stop offset="1" stop-color="#fff" stop-opacity="0" />
      </linearGradient>
      <clipPath id="{id}-label"><rect x="14" y="9" width="172" height="88" rx="5" /></clipPath>
      <clipPath id="{id}-window"><rect x="78" y={AXIS - 13} width="44" height="26" rx="3" /></clipPath>
    </defs>

    <!-- The shell, with the notches of its edges -->
    <path class="shell" fill="url(#{id}-shell)" d="M9 1H191a8 8 0 0 1 8 8V52h-2v24h2v43a8 8 0 0 1-8 8H9a8 8 0 0 1-8-8V76h2V52H1V9a8 8 0 0 1 8-8Z" />
    <path class="shine" d="M9 2.2H191" />

    <!-- The label -->
    <g clip-path="url(#{id}-label)">
      <rect class="paper" x="14" y="9" width="172" height="88" />
      {#if picture}
        <image href={picture} x="14" y="34" width="172" height="63" preserveAspectRatio="xMidYMid slice" onerror={() => (broken = picture)} />
      {:else}
        <rect class="one" x="14" y="34" width="172" height="63" />
        <rect class="two" x="14" y="85" width="172" height="4" />
        <rect class="three" x="14" y="90" width="172" height="2.5" />
      {/if}
    </g>
    <rect class="rim" x="14" y="9" width="172" height="88" rx="5" />

    <!-- The tape, seen through the window between the two reels -->
    <rect class="dark" x="78" y={AXIS - 13} width="44" height="26" rx="3" />
    <g clip-path="url(#{id}-window)">
      <circle class="tape" cx={LEFT} cy={AXIS} r={radius(1 - progress)} />
      <circle class="tape" cx={RIGHT} cy={AXIS} r={radius(progress)} />
    </g>
    <rect class="glass" fill="url(#{id}-glass)" x="78" y={AXIS - 13} width="44" height="26" rx="3" />

    {#each [LEFT, RIGHT] as x (x)}
      <circle class="socket" cx={x} cy={AXIS} r="16" />
      <g class="hub" style:transform-origin="{x}px {AXIS}px">
        <circle class="ring" cx={x} cy={AXIS} r="11" />
        {#each [0, 60, 120, 180, 240, 300] as turn (turn)}
          <rect class="tooth" x={x - 1.6} y={AXIS - 10.5} width="3.2" height="5.5" rx="0.8" transform="rotate({turn} {x} {AXIS})" />
        {/each}
      </g>
    {/each}

    <!-- The raised part where the heads of the player go in -->
    <path class="foot" fill="url(#{id}-foot)" d="M41 127 46 103H154L159 127Z" />
    <circle class="hole" cx="62" cy="117" r="4.2" />
    <circle class="hole" cx="138" cy="117" r="4.2" />
    <rect class="hole" x="79" y="114" width="6" height="6" rx="1" />
    <rect class="hole" x="115" y="114" width="6" height="6" rx="1" />
    {#each [[7.5, 8], [192.5, 8], [7.5, 120], [192.5, 120], [100, 110]] as [x, y] (`${x} ${y}`)}
      <circle class="screw" cx={x} cy={y} r="2.8" />
      <path class="slot" d="M{x - 1.6} {y - 1.6}l3.2 3.2m0-3.2l-3.2 3.2" />
    {/each}
  </svg>
  <div class="writing">
    <span class="side">A</span>
    <span class="names"><span class="title">{title}</span>{#if author}<span class="author">{author}</span>{/if}</span>
  </div>
</div>

<style>
  .cassette {
    position: relative;
    container-type: inline-size;
    width: 100%;
    aspect-ratio: 200 / 128;
    border-radius: 4.5%/7%;
    box-shadow: 0 6px 16px rgb(0 0 0 / 0.38);
  }

  svg {
    display: block;
    width: 100%;
    height: 100%;
  }

  .shell {
    stroke: #0c0b0a;
    stroke-width: 1;
  }

  .shine {
    stroke: rgb(255 255 255 / 0.3);
    stroke-width: 0.8;
  }

  .paper {
    fill: #f4ecd9;
  }

  .rim {
    fill: none;
    stroke: rgb(0 0 0 / 0.5);
    stroke-width: 0.8;
  }

  .one {
    fill: hsl(var(--hue) 48% 42%);
  }

  .two {
    fill: hsl(calc(var(--hue) + 30) 70% 64%);
  }

  .three {
    fill: hsl(calc(var(--hue) + 60) 70% 72%);
  }

  .dark {
    fill: #0f0d0c;
    stroke: #050404;
    stroke-width: 2;
  }

  .tape {
    fill: #57392a;
    stroke: #7d5843;
    stroke-width: 0.7;
  }

  .glass {
    stroke: rgb(255 255 255 / 0.25);
    stroke-width: 0.5;
  }

  .socket {
    fill: #1b1917;
    stroke: rgb(255 255 255 / 0.2);
    stroke-width: 0.8;
  }

  .ring {
    fill: #0c0b0a;
    stroke: #f2eee5;
    stroke-width: 3.4;
  }

  .tooth {
    fill: #f2eee5;
  }

  .playing .hub {
    animation: turn 4s linear infinite;
  }

  @keyframes turn {
    to {
      transform: rotate(-360deg);
    }
  }

  .foot {
    stroke: rgb(0 0 0 / 0.55);
    stroke-width: 0.8;
  }

  .hole {
    fill: #080706;
  }

  .screw {
    fill: #8b8782;
    stroke: rgb(0 0 0 / 0.6);
    stroke-width: 0.6;
  }

  .slot {
    stroke: rgb(0 0 0 / 0.65);
    stroke-width: 0.8;
  }

  /* Written on the label, in proportion to the cassette. */
  .writing {
    position: absolute;
    top: 7%;
    left: 9.5%;
    right: 9.5%;
    height: 19.5%;
    display: flex;
    align-items: center;
    gap: 3cqw;
    color: #33261a;
    line-height: 1.15;
    text-align: left;
  }

  .side {
    padding-right: 3cqw;
    border-right: 1px solid rgb(51 38 26 / 0.35);
    font-size: 8cqw;
    font-weight: 800;
  }

  .names {
    flex: 1;
    min-width: 0;
    font-family: var(--serif);
  }

  .title,
  .author {
    display: block;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .title {
    font-size: 6cqw;
    font-weight: 700;
  }

  .author {
    font-size: 4.2cqw;
    opacity: 0.75;
  }

  /* Too small to read: only the drawing. */
  @container (max-width: 110px) {
    .side,
    .names {
      display: none;
    }
  }
</style>
