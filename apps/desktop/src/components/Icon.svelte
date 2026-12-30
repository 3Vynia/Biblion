<script lang="ts" module>
  // A small set of line icons (24×24, stroke-based) drawn for Biblion.
  const PATHS = {
    home: 'M3 10.5 12 3l9 7.5M5 9v11h5v-6h4v6h5V9',
    books: 'M4 4h4v16H4zM10 4h4v16h-4zM16 5l3.6-1 2.4 15.4-3.6 1z',
    reading: 'M2 5c3-1.5 6.5-1.5 10 1 3.5-2.5 7-2.5 10-1v14c-3-1.5-6.5-1.5-10 1-3.5-2.5-7-2.5-10-1zM12 6v14',
    heart: 'M12 20s-7-4.4-9.2-9A5 5 0 0 1 12 6a5 5 0 0 1 9.2 5C19 15.6 12 20 12 20z',
    bookmark: 'M6 3h12v18l-6-4.5L6 21z',
    chevronDown: 'M6 9l6 6 6-6',
    touchpad: 'M3 5h18v14H3zM3 14.5h18M12 14.5V19',
    pin: 'M9 3h6l-1 7 4 4H6l4-4zM12 14v7',
    check: 'M4 12.5 9.5 18 20 6',
    user: 'M12 12a4.5 4.5 0 1 0 0-9 4.5 4.5 0 0 0 0 9zM3.5 21a8.5 8.5 0 0 1 17 0',
    layers: 'M12 3 2 8.5 12 14l10-5.5zM2 13l10 5.5L22 13M2 17.5 12 23l10-5.5',
    collection: 'M3 7h18v13H3zM6 4h12M8 11h8',
    file: 'M6 2h8l5 5v15H6zM14 2v5h5',
    folder: 'M3 6h6l2 2h10v12H3z',
    panels: 'M3 4h18v16H3zM3 11h10M13 4v16M13 14h8M7 15l2 3',
    search: 'M10.5 18a7.5 7.5 0 1 0 0-15 7.5 7.5 0 0 0 0 15zM16 16l5 5',
    chevronLeft: 'M15 5l-7 7 7 7',
    chevronRight: 'M9 5l7 7-7 7',
    plus: 'M12 5v14M5 12h14',
    close: 'M6 6l12 12M18 6 6 18',
    play: 'M8 5v14l11-7z',
    rewind: 'M4.5 8.5A8.5 8.5 0 1 1 3.5 12.5M4 3.5v5h5',
    forward: 'M19.5 8.5A8.5 8.5 0 1 0 20.5 12.5M20 3.5v5h-5',
    headphones: 'M4 15v-3a8 8 0 0 1 16 0v3M4 14h3v6H5a1 1 0 0 1-1-1zM20 14h-3v6h2a1 1 0 0 0 1-1z',
    chart: 'M4 20V10M10 20V4M16 20v-7M22 20H2',
    'chevron-left': 'M15 18l-6-6 6-6',
    'chevron-right': 'M9 18l6-6-6-6',
    keyboard: 'M3 6h18v12H3zM7 10h.01M11 10h.01M15 10h.01M7 14h10',
    music: 'M9 18V5l12-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM21 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0z',
    'skip-back': 'M19 20 9 12l10-8zM5 19V5',
    'skip-forward': 'M5 4l10 8-10 8zM19 5v14',
    shuffle: 'M16 3h5v5M4 20 21 3M21 16v5h-5M15 15l6 6M4 4l5 5',
    pulse: 'M3 12h4l3-8 4 16 3-8h4',
    sparkle: 'M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8zM19 16l.8 2.2L22 19l-2.2.8L19 22l-.8-2.2L16 19l2.2-.8z',
    menu: 'M4 6h16M4 12h16M4 18h16',
    panel: 'M3 4h18v16H3zM9 4v16',
    settings:
      'M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z',
    copy: 'M9 9h11v11H9zM5 15H4V4h11v1',
    tag: 'M3 12V3h9l9 9-9 9zM7.5 7.5h.01',
    clock: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 7v5l3 2',
    image: 'M3 5h18v14H3zM3 16l5-5 4 4 3-3 6 6M15 9h.01',
    text: 'M4 6h16M4 12h16M4 18h10',
    info: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 11v6M12 7.5h.01',
    trash: 'M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3',
    edit: 'M4 20h4L19 9l-4-4L4 16zM13.5 6.5l4 4',
    more: 'M5 12h.01M12 12h.01M19 12h.01',
    filter: 'M3 5h18l-7 8v6l-4 2v-8z',
    select: 'M8 3h10a3 3 0 0 1 3 3v10M6 7h9a3 3 0 0 1 3 3v8a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3v-8a3 3 0 0 1 3-3zM7 14.5l2.5 2.5 4.5-5',
    minus: 'M5 12h14',
    quote: 'M7 7h4v4c0 3-1.5 5-4 6M15 7h4v4c0 3-1.5 5-4 6',
    note: 'M5 4h14v12l-4 4H5zM15 20v-4h4M8 9h8M8 13h5',
    area: 'M4 8V5.5A1.5 1.5 0 0 1 5.5 4H8M11 4h2M16 4h2.5A1.5 1.5 0 0 1 20 5.5V8M20 11v2M4 11v2M4 16v2.5A1.5 1.5 0 0 0 5.5 20H8M11 20h2M18 14.5v7M14.5 18h7',
    bookmarkFill: 'M6 3h12v18l-6-4.5L6 21z',
    sound: 'M4 9v6h4l5 4V5L8 9zM16.5 8.5a5 5 0 0 1 0 7M19 6a8.5 8.5 0 0 1 0 12',
    pause: 'M7 5h3v14H7zM14 5h3v14h-3z',
    moon: 'M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z',
    save: 'M5 4h11l3 3v13H5zM8 4v5h7V4M8 20v-6h8v6',
    define: 'M3 5c2.3-1 4.7-1 7 0v14c-2.3-1-4.7-1-7 0zM10 5c2.3-1 4.7-1 7 0v5M17 18a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19.2 17.2 22 20',
    globe: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM3 12h18M12 3c2.5 2.7 3.8 5.7 3.8 9s-1.3 6.3-3.8 9c-2.5-2.7-3.8-5.7-3.8-9S9.5 5.7 12 3z',
    // How pages are laid out, drawn as what they look like.
    onePage: 'M7 3h10v18H7zM10 8h4M10 12h4',
    twoPages: 'M3 5h8.5v14H3zM12.5 5H21v14h-8.5z',
    strip: 'M7 1v5h10V1M7 9h10v6H7zM7 23v-5h10v5',
    scroll: 'M5 3v18M19 3v18M12 5v14M9 8l3-3 3 3M9 16l3 3 3-3',
    fitScreen: 'M3 8V4h4M17 4h4v4M21 16v4h-4M7 20H3v-4M9 9h6v6H9z',
    fitWidth: 'M3 4v16M21 4v16M6.5 12h11M9 9l-3 3 3 3M15 9l3 3-3 3',
    fitHeight: 'M4 3h16M4 21h16M12 6.5v11M9 9l3-3 3 3M9 15l3 3 3-3',
    arrowRight: 'M4 12h16M14 6l6 6-6 6',
    arrowLeft: 'M20 12H4M10 6l-6 6 6 6',
    // The sounds and the players of the ambience.
    rain: 'M7 15a4.5 4.5 0 0 1 .3-9A5.5 5.5 0 0 1 18 7.5 3.8 3.8 0 0 1 17.5 15M8 18l-1 3M12.5 17l-1 3M17 18l-1 3',
    thunder: 'M7 14.5a4.3 4.3 0 0 1 .3-8.5A5.5 5.5 0 0 1 18 7.5a3.6 3.6 0 0 1-.5 7M13 10l-3.5 5.5H14L11 21',
    wind: 'M3 9h11a3 3 0 1 0-3-3M3 13h15.5a2.8 2.8 0 1 1-2.8 2.8M3 17h7.5a2.2 2.2 0 1 1-2.2 2.2',
    waves: 'M2 8c2.5-3 4.5-3 7 0s4.5 3 7 0 4-2.5 6-1M2 13.5c2.5-3 4.5-3 7 0s4.5 3 7 0 4-2.5 6-1M2 19c2.5-3 4.5-3 7 0s4.5 3 7 0 4-2.5 6-1',
    drop: 'M12 3c3.5 4.3 5.5 7.2 5.5 10.3a5.5 5.5 0 0 1-11 0C6.5 10.2 8.5 7.3 12 3zM9.5 13.5a2.5 2.5 0 0 0 2.5 2.5',
    bird: 'M3 19c2-1 3.5-3 4-6 .4-3 1.5-6.5 5.5-6.5 2 0 3.3 1 4 2.3L21 10l-4 2c-.3 4.5-3.5 7-8 7zM13.5 10h.01M8 13c2 1.5 4 1.7 6 .5M10 19v2.5M13 18v3',
    stars: 'M17 14.5A6.5 6.5 0 0 1 9.5 6a6.5 6.5 0 1 0 7.5 8.5zM17 3.5v4M15 5.5h4M20.5 10v.01',
    chimes: 'M4 4h16M6.5 4v9M10.2 4v13M13.8 4v11M17.5 4v7M12 18v3',
    fire: 'M12 21.5c-4 0-6.5-2.7-6.5-6.3 0-4.2 4-5.7 4.5-11.7 3.5 1.7 5 4.5 5 7.5 1-.5 1.5-1.5 1.7-2.5 1.2 1.7 1.8 4 1.8 6.2 0 4-2.7 6.8-6.5 6.8z',
    cat: 'M5 4l3.5 3a8 8 0 0 1 7 0L19 4v8.5a7 7 0 0 1-14 0zM9.3 12v.5M14.7 12v.5M11 15l1 .8 1-.8M2 12.5l3 .7M22 12.5l-3 .7',
    train: 'M6 4h12a2 2 0 0 1 2 2v9a3 3 0 0 1-3 3H7a3 3 0 0 1-3-3V6a2 2 0 0 1 2-2zM4 11h16M12 4v7M8 14.5h.01M16 14.5h.01M8 18l-2 3.5M16 18l2 3.5',
    vinyl: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 14.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM6.5 12A5.5 5.5 0 0 1 12 6.5',
    noise: 'M3 10v4M6 7v10M9 4v16M12 8v8M15 5v14M18 8v8M21 10.5v3',
    guitar: 'M19.5 3l1.5 1.5M20 4l-7.5 7.5M12.5 8.5c-1.7-1.2-3.8-.8-4.7.6-.6 1-1.3 1.4-2.5 1.6-2.5.4-3.3 4-.5 7.2s6.7 2.6 7.2 0c.2-1.3.7-2 1.7-2.6 1.4-.9 1.7-3 .5-4.6M9 15.5a1.3 1.3 0 1 0 0-2.6 1.3 1.3 0 0 0 0 2.6z',
    piano: 'M3 5h18v14H3zM9 12v7M15 12v7M7.5 5v7h3V5M13.5 5v7h3V5',
    harp: 'M6 21V6c0-2 1.5-3 3-3 3 0 3.5 4 8 4 1.5 0 2.5-.8 2.5-2M6 21c7-1 12-6.5 13.5-16M9.5 6.5v13M13 8.5v9M16.2 9.5v4.5',
    cello: 'M12 2v11M9.5 3.5h5M8.5 8.5c-1.3 1.2-1 3 .2 4.2-2.2 1-3.2 2.8-3.2 4.8C5.5 20.5 8.5 22 12 22s6.5-1.5 6.5-4.5c0-2-1-3.8-3.2-4.8 1.2-1.2 1.5-3 .2-4.2-1.2-1-5.8-1-7 0zM10 18h4',
    dice: 'M4 4h16v16H4zM8.5 8.5h.01M15.5 8.5h.01M12 12h.01M8.5 15.5h.01M15.5 15.5h.01',
    sliders: 'M4 7h9M17 7h3M4 17h3M11 17h9M15 9.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM9 19.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5z',
  } as const

  export type IconName = keyof typeof PATHS
</script>

<script lang="ts">
  interface Props {
    name: IconName
    size?: number
    filled?: boolean
    strokeWidth?: number
  }

  let { name, size = 20, filled = false, strokeWidth = 1.8 }: Props = $props()
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill={filled ? 'currentColor' : 'none'}
  stroke="currentColor"
  stroke-width={strokeWidth}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  <path d={PATHS[name]} />
</svg>

<style>
  svg {
    flex-shrink: 0;
    display: block;
  }
</style>
