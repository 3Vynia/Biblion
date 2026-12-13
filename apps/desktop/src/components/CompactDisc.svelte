<script lang="ts">
  // An audiobook as a CD in its case, with its cover printed on the disc. The
  // disc turns while it plays and the light on it stays still; the ring around
  // the centre fills up as the book is heard.
  import type { AudioArtProps } from '../lib/audioArt'

  let { title, author, art = null, progress = 0, playing = false }: AudioArtProps = $props()

  const id = $props.id()
  const RING = 2 * Math.PI * 25.5

  let broken = $state<string | null>(null)
  const picture = $derived(art && broken !== art ? art : null)
</script>

<div class="audio-art case" class:playing aria-hidden="true">
  <svg class="plastic" viewBox="0 0 232 200">
    <defs>
      <linearGradient id="{id}-spine" x1="0" x2="1">
        <stop offset="0" stop-color="#3b3c3e" />
        <stop offset="0.25" stop-color="#151516" />
        <stop offset="0.8" stop-color="#1d1e1f" />
        <stop offset="1" stop-color="#4a4b4e" />
      </linearGradient>
      <radialGradient id="{id}-well">
        <stop offset="0.55" stop-color="#0c0c0d" />
        <stop offset="0.85" stop-color="#2c2d2f" />
        <stop offset="1" stop-color="#0c0c0d" />
      </radialGradient>
    </defs>
    <rect x="0.5" y="0.5" width="231" height="199" rx="4" fill="#111213" stroke="#77797d" />
    <rect class="edge" x="3.5" y="3.5" width="225" height="193" rx="2.5" />
    <!-- The hinge -->
    <rect x="4" y="4" width="17" height="192" fill="url(#{id}-spine)" />
    <path class="edge" d="M21.5 4V196M4 26H21M4 174H21M8 30V170M17 30V170" />
    <!-- Where the fingers go to take the disc out -->
    {#each [[42, 21], [210, 21], [42, 179], [210, 179]] as [x, y] (`${x} ${y}`)}
      <circle class="well" cx={x} cy={y} r="15" fill="url(#{id}-well)" />
    {/each}
    <path class="clip" d="M66 3.5h12v4H66zM172 3.5h12v4h-12zM66 192.5h12v4H66zM172 192.5h12v4h-12zM224.5 60h4v14h-4zM224.5 126h4v14h-4z" />
    <circle cx="126" cy="100" r="96" fill="#080809" stroke="#3a3b3e" />
  </svg>

  <div class="disc">
    <div class="face" class:foil={!picture}>
      {#if picture}
        <img src={picture} alt="" draggable="false" onerror={() => (broken = picture)} />
      {:else}
        <div class="writing">
          <span class="title">{title}</span>
          {#if author}<span class="author">{author}</span>{/if}
        </div>
      {/if}
    </div>
    <div class="light"></div>
    <svg viewBox="0 0 200 200">
      <circle class="rim" cx="100" cy="100" r="98.5" />
      <circle class="band" cx="100" cy="100" r="25.5" />
      {#if progress > 0}
        <circle class="heard" cx="100" cy="100" r="25.5" stroke-dasharray="{Math.min(1, progress) * RING} {RING}" transform="rotate(-90 100 100)" />
      {/if}
      <circle class="clear" cx="100" cy="100" r="21" />
      <circle class="hub" cx="100" cy="100" r="13" />
      <g class="teeth">
        {#each [0, 45, 90, 135, 180, 225, 270, 315] as turn (turn)}<path d="M100 89V95" transform="rotate({turn} 100 100)" />{/each}
        <circle cx="100" cy="100" r="5" />
      </g>
    </svg>
  </div>
  <div class="gloss"></div>
</div>

<style>
  .case {
    position: relative;
    container-type: inline-size;
    width: 100%;
    aspect-ratio: 232 / 200;
    border-radius: 2%;
    overflow: hidden;
    box-shadow: 0 6px 18px rgb(0 0 0 / 0.4);
  }

  .plastic {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }

  .edge {
    fill: none;
    stroke: rgb(255 255 255 / 0.17);
    stroke-width: 0.8;
  }

  .well {
    stroke: rgb(255 255 255 / 0.2);
    stroke-width: 0.8;
  }

  .clip {
    fill: rgb(255 255 255 / 0.22);
  }

  .disc {
    position: absolute;
    left: 13.8%;
    top: 4%;
    width: 81%;
    aspect-ratio: 1;
    border-radius: 50%;
    overflow: hidden;
  }

  .disc > * {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }

  .face {
    border-radius: 50%;
    overflow: hidden;
  }

  .playing .face {
    animation: turn 6s linear infinite;
  }

  @keyframes turn {
    to {
      transform: rotate(360deg);
    }
  }

  img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  /* The shiny side, when there is no cover to print. */
  .foil {
    background: radial-gradient(circle, #8f7a52, #b59d6c 55%, #93825f);
  }

  /* Light on the disc: white blades with a rainbow edge. */
  .light {
    border-radius: 50%;
    background: conic-gradient(
      from -58deg,
      transparent 0deg,
      rgb(255 170 120 / 0.3) 8deg,
      rgb(255 255 255 / 0.62) 18deg,
      rgb(255 250 200 / 0.45) 26deg,
      rgb(190 160 255 / 0.22) 36deg,
      transparent 52deg,
      rgb(0 0 0 / 0.14) 100deg,
      transparent 150deg,
      rgb(255 190 90 / 0.24) 172deg,
      rgb(255 255 255 / 0.5) 192deg,
      rgb(255 240 120 / 0.4) 203deg,
      rgb(130 220 255 / 0.22) 216deg,
      transparent 234deg,
      rgb(0 0 0 / 0.14) 290deg,
      transparent 360deg
    );
  }

  .rim {
    fill: none;
    stroke: rgb(255 255 255 / 0.4);
    stroke-width: 1.5;
  }

  .band {
    fill: none;
    stroke: rgb(20 20 21 / 0.82);
    stroke-width: 6;
  }

  .heard {
    fill: none;
    stroke: var(--accent);
    stroke-width: 4;
  }

  .clear {
    fill: #17181a;
    stroke: rgb(255 255 255 / 0.5);
    stroke-width: 1;
  }

  .hub {
    fill: #0b0b0c;
    stroke: #55575b;
    stroke-width: 1.5;
  }

  .teeth {
    fill: #2b2c2f;
    stroke: #85878c;
    stroke-width: 1.5;
    stroke-linecap: round;
  }

  /* The lid of the case. */
  .gloss {
    position: absolute;
    inset: 0;
    border-radius: 2%;
    background: linear-gradient(118deg, rgb(255 255 255 / 0.16), rgb(255 255 255 / 0.03) 26%, transparent 27% 70%, rgb(255 255 255 / 0.05) 71%, transparent 84%);
    box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.14);
  }

  .writing {
    position: absolute;
    top: 12%;
    left: 20%;
    right: 20%;
    color: #2a2012;
    font-family: var(--serif);
    line-height: 1.15;
    text-align: center;
  }

  .title {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    font-size: 5.5cqw;
    font-weight: 700;
  }

  .author {
    display: block;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    font-size: 4cqw;
  }

  @container (max-width: 110px) {
    .writing {
      display: none;
    }
  }
</style>
