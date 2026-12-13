<script lang="ts">
  // A cassette tape, for audiobooks. Its tape goes from the left reel to the
  // right one as the book is heard, and the reels turn while it plays.
  import { placeholderHue } from '../lib/format'

  interface Props {
    title: string
    author?: string
    /** How much has been heard, 0 to 1. */
    progress?: number
    playing?: boolean
  }

  let { title, author, progress = 0, playing = false }: Props = $props()

  const HUB = 13
  const FULL = 33

  // The area of tape is what moves from one reel to the other, not the radius.
  const radius = (share: number) => Math.sqrt(HUB ** 2 + Math.min(1, Math.max(0, share)) * (FULL ** 2 - HUB ** 2))
  const reels = $derived([
    { x: 66, r: radius(1 - progress) },
    { x: 134, r: radius(progress) },
  ])
  const id = $props.id()
</script>

<div class="cassette" class:playing style:--hue={placeholderHue(title)} aria-hidden="true">
  <svg viewBox="0 0 200 128">
    <defs>
      <clipPath id="{id}-window"><rect x="38" y="52" width="124" height="34" rx="17" /></clipPath>
    </defs>
    <rect class="shell" x="1" y="1" width="198" height="126" rx="9" />
    <path class="edge" d="M10 2.5H190" />
    {#each [[9, 9], [191, 9], [9, 119], [191, 119]] as [x, y] (`${x} ${y}`)}
      <circle class="screw" cx={x} cy={y} r="3" />
      <path class="slot" d="M{x - 1.8} {y - 1.8}l3.6 3.6" />
    {/each}
    <rect class="label" x="16" y="10" width="168" height="84" rx="5" />
    <path class="rule" d="M24 40.500H176" />
    <path class="stripe one" d="M16 48H184V94H16Z" />
    <path class="stripe two" d="M16 86H184V90H16Z" />
    <rect class="window" x="38" y="52" width="124" height="34" rx="17" />
    <g clip-path="url(#{id}-window)">
      {#each reels as reel (reel.x)}<circle class="tape" cx={reel.x} cy="69" r={reel.r} />{/each}
    </g>
    {#each reels as reel (reel.x)}
      <g class="hub">
        <circle cx={reel.x} cy="69" r={HUB} />
        {#each [0, 60, 120, 180, 240, 300] as turn (turn)}
          <rect x={reel.x - 1.5} y="58.5" width="3" height="5" rx="1" transform="rotate({turn} {reel.x} 69)" />
        {/each}
      </g>
    {/each}
    <path class="foot" d="M44 127 50 102H150L156 127Z" />
    <circle class="hole" cx="64" cy="116" r="4" />
    <circle class="hole" cx="136" cy="116" r="4" />
    <rect class="hole" x="92" y="111" width="16" height="8" rx="2" />
  </svg>
  <div class="writing">
    <span class="title">{title}</span>
    {#if author}<span class="author">{author}</span>{/if}
  </div>
</div>

<style>
  .cassette {
    position: relative;
    container-type: inline-size;
    width: 100%;
    aspect-ratio: 200 / 128;
    filter: drop-shadow(0 3px 6px rgb(0 0 0 / 0.45));
  }

  svg {
    display: block;
    width: 100%;
    height: 100%;
  }

  .shell {
    fill: hsl(var(--hue) 14% 19%);
    stroke: hsl(var(--hue) 14% 9%);
    stroke-width: 1.5;
  }

  .edge {
    stroke: rgb(255 255 255 / 0.22);
    stroke-width: 1;
  }

  .screw {
    fill: hsl(var(--hue) 8% 48%);
  }

  .slot {
    stroke: rgb(0 0 0 / 0.6);
    stroke-width: 1;
  }

  .label {
    fill: #f3ead6;
  }

  .rule {
    stroke: rgb(60 40 20 / 0.28);
    stroke-width: 0.8;
  }

  .one {
    fill: hsl(var(--hue) 52% 44%);
  }

  .two {
    fill: hsl(calc(var(--hue) + 35) 65% 66%);
  }

  .window {
    fill: #191716;
    stroke: rgb(0 0 0 / 0.45);
    stroke-width: 1.5;
  }

  .tape {
    fill: #4d3527;
    stroke: #6b4b37;
    stroke-width: 0.8;
  }

  .hub circle {
    fill: #f5f1e8;
  }

  .hub rect {
    fill: #55504a;
  }

  .hub {
    transform-box: fill-box;
    transform-origin: center;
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
    fill: hsl(var(--hue) 14% 25%);
    stroke: rgb(0 0 0 / 0.35);
  }

  .hole {
    fill: rgb(0 0 0 / 0.6);
  }

  /* Written on the label, in proportion to the cassette. */
  .writing {
    position: absolute;
    top: 8.5%;
    left: 12%;
    right: 12%;
    height: 22%;
    display: flex;
    flex-direction: column;
    justify-content: center;
    color: #33261a;
    font-family: var(--serif);
    line-height: 1.2;
    text-align: center;
  }

  .writing span {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .title {
    font-size: 6.800cqw;
    font-weight: 600;
  }

  .author {
    font-size: 4.600cqw;
    opacity: 0.75;
  }

  /* Too small to read: only the drawing. */
  @container (max-width: 90px) {
    .writing span {
      display: none;
    }
  }
</style>
