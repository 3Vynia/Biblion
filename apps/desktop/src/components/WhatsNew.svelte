<script lang="ts">
  // Shown once after Biblion is updated: what the new version brings.
  import { version } from '../../package.json'
  import logo from '../../src-tauri/icons/icon.svg'
  import { openUrl } from '@tauri-apps/plugin-opener'
  import { tr } from '../lib/i18n.svelte'
  import { ms } from '../lib/motion'
  import { nav } from '../lib/nav.svelte'
  import { whatsNew } from '../lib/whatsNew.svelte'
  import Icon from './Icon.svelte'
  import ReleaseNotes from './ReleaseNotes.svelte'
  import { fade, scale } from 'svelte/transition'

  let sheet = $state<HTMLDivElement>()
  $effect(() => {
    if (whatsNew.open) sheet?.focus()
  })

  function seeAll() {
    whatsNew.close()
    nav.go({ name: 'settings', panel: 'about' })
  }

  function follow(e: MouseEvent) {
    const a = (e.target as Element).closest('a[data-external]')
    if (!a) return
    e.preventDefault()
    void openUrl(a.getAttribute('href')!)
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.stopPropagation()
      whatsNew.close()
    }
  }
</script>

{#if whatsNew.open}
  <div class="backdrop" role="presentation" onclick={(e) => e.target === e.currentTarget && whatsNew.close()} transition:fade={{ duration: ms(160) }}>
    <div
      class="sheet"
      role="dialog"
      aria-modal="true"
      aria-labelledby="whats-new-title"
      tabindex="-1"
      bind:this={sheet}
      {onkeydown}
      transition:scale={{ start: 0.95, duration: ms(220) }}
    >
      <header>
        <img src={logo} alt="" width="52" height="52" />
        <div>
          <h2 id="whats-new-title">{tr('Biblion {version} is here', { version })}</h2>
          <p>{tr('Your library, notes and settings are as you left them. This is what is new:')}</p>
        </div>
        <button class="ghost close" onclick={() => whatsNew.close()} aria-label={tr('Close')}><Icon name="close" size={16} /></button>
      </header>
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
      <div class="body" role="document" onclick={follow}>
        {#each whatsNew.releases as r (r.version)}
          {#if whatsNew.releases.length > 1}<h3>{tr('Version {version}', { version: r.version })}</h3>{/if}
          <ReleaseNotes release={r} />
        {/each}
      </div>
      <footer>
        <button class="ghost" onclick={seeAll}>{tr('Every version')}</button>
        <button class="primary" onclick={() => whatsNew.close()}>{tr('Start reading')}</button>
      </footer>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 210;
    display: grid;
    place-items: center;
    padding: 24px;
    background: rgb(0 0 0 / 0.5);
    backdrop-filter: blur(5px);
  }

  .sheet {
    display: flex;
    flex-direction: column;
    width: min(760px, 100%);
    max-height: min(780px, 100%);
    overflow: hidden;
    border: 1px solid color-mix(in srgb, var(--accent) 30%, var(--border));
    border-radius: 22px;
    background:
      radial-gradient(120% 70% at 0% 0%, color-mix(in srgb, var(--accent) 16%, transparent), transparent 60%),
      var(--surface);
    color: var(--text);
    box-shadow: 0 30px 90px rgb(0 0 0 / 0.4);
    outline: none;
  }

  header {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 16px;
    padding: 24px 24px 14px;
  }

  h2 {
    margin: 0;
    font-family: var(--serif);
    font-size: 24px;
  }

  header p {
    margin: 4px 0 0;
    color: var(--muted);
    font-size: 13.5px;
  }

  .close {
    align-self: start;
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    padding: 0;
  }

  .body {
    overflow-y: auto;
    padding: 4px 28px 18px;
  }

  h3 {
    margin: 18px 0 2px;
    font-family: var(--serif);
    font-size: 17px;
  }

  footer {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
    padding: 14px 24px 20px;
    border-top: 1px solid var(--border);
  }
</style>
