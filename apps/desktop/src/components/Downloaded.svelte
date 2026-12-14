<script lang="ts">
  // What was downloaded from the internet and is kept on this computer, with
  // the way to take it away.
  import { api, errorMessage } from '../lib/api'
  import { confirm } from '../lib/dialog.svelte'
  import { dictionaries } from '../lib/dictionaries.svelte'
  import { formatBytes, languageName } from '../lib/format'
  import { tr, trn } from '../lib/i18n.svelte'
  import { ENGINES } from '../lib/narrator/catalog'
  import { voices } from '../lib/narrator/voices.svelte'
  import Icon, { type IconName } from './Icon.svelte'

  let { onstore }: { onstore: (section: 'voice' | 'dictionaries') => void } = $props()

  interface Thing {
    key: string
    icon: IconName
    name: string
    facts: string
    remove: () => Promise<unknown>
  }

  let error = $state<string | null>(null)

  const things = $derived<Thing[]>([
    ...ENGINES.flatMap((e) =>
      e.packs.filter((p) => voices.has(p.id)).map((p) => ({
        key: p.id,
        icon: 'headphones' as const,
        name: e.packs.length > 1 ? `${e.name} (${languageName(p.langs[0])})` : e.name,
        facts: tr('Voices, {size}', { size: formatBytes(voices.packs?.find((x) => x.id === p.id)?.size ?? 0) }),
        remove: () => voices.remove(p.id),
      })),
    ),
    ...dictionaries.installed.map((d) => ({
      key: d.id,
      icon: 'define' as const,
      name: d.name,
      facts: trn(d.word_count, 'Dictionary of {n} word', 'Dictionary of {n} words'),
      remove: async () => (dictionaries.installed = await api.removeDictionary(d.id)),
    })),
  ])

  async function remove(t: Thing) {
    const ok = await confirm({
      title: tr('Remove “{name}”?', { name: t.name }),
      message: tr('Its files are deleted from this computer. You can download it again whenever you want.'),
      confirmLabel: tr('Remove'),
      danger: true,
    })
    if (!ok) return
    error = null
    await t.remove().catch((e) => (error = errorMessage(e)))
  }
</script>

{#each things as t (t.key)}
  <div class="thing">
    <span class="sign" aria-hidden="true"><Icon name={t.icon} size={16} /></span>
    <div class="name"><strong>{t.name}</strong><span>{t.facts}</span></div>
    <button class="ghost" aria-label={tr('Remove “{name}”', { name: t.name })} title={tr('Remove')} onclick={() => remove(t)}><Icon name="trash" size={16} /></button>
  </div>
{:else}
  <p>{tr('Nothing has been downloaded. Voices and dictionaries show up here, to remove them when you like.')}</p>
{/each}
{#if error}<p class="error" role="alert">{error}</p>{/if}
<div class="more">
  <button class="ghost" onclick={() => onstore('voice')}>{tr('Get voices')}</button>
  <button class="ghost" onclick={() => onstore('dictionaries')}>{tr('Get dictionaries')}</button>
</div>

<style>
  .thing {
    display: flex;
    align-items: center;
    gap: 13px;
    padding: 9px 0;
  }

  .sign {
    display: grid;
    flex-shrink: 0;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    background: var(--accent-soft);
    color: var(--accent);
  }

  .name {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .name strong {
    overflow: hidden;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .name span,
  p {
    margin: 0;
    font-size: 12.5px;
    color: var(--muted);
  }

  p {
    padding: 10px 0;
    line-height: 1.5;
  }

  .error {
    color: var(--danger);
  }

  .more {
    display: flex;
    gap: 8px;
    padding: 8px 0 4px;
  }
</style>
