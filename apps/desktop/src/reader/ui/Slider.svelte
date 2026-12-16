<script lang="ts">
  // A setting that is a number: its name and value above, a track with a
  // step down and up, and a way back to how it was.
  import { tr } from '../../lib/i18n.svelte'
  import { rangeFill } from '../../lib/rangeFill'

  interface Props {
    label: string
    value: number
    min: number
    max: number
    step: number
    /** What it starts at; when apart from it, it can go back. */
    initial?: number
    /** The value in words: "120%", "1.5". */
    shown?: string
    disabled?: boolean
    onchange: (value: number) => void
  }

  let { label, value, min, max, step, initial, shown, disabled = false, onchange }: Props = $props()

  const id = `s${Math.random().toString(36).slice(2, 9)}`
  const round = (n: number) => Math.round(Math.min(max, Math.max(min, n)) / step) * step
  const put = (n: number) => onchange(Math.round(round(n) * 1000) / 1000)
  const moved = $derived(initial !== undefined && Math.abs(value - initial) > step / 2)
</script>

<div class="slider" class:disabled>
  <div class="top">
    <label for={id}>{label}</label>
    {#if moved}
      <button class="back" onclick={() => put(initial!)} aria-label={tr('Put “{name}” back', { name: label })} title={tr('Put it back')} {disabled}>
        <svg viewBox="0 0 16 16" width="12" height="12" aria-hidden="true"><path d="M3 8a5 5 0 1 0 1.6-3.7M3 2.5V5h2.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" /></svg>
      </button>
    {/if}
    <output for={id} class:moved>{shown ?? value}</output>
  </div>
  <div class="track">
    <button class="step" onclick={() => put(value - step)} disabled={disabled || value <= min} aria-label={tr('Less: {name}', { name: label })}>−</button>
    <input {id} type="range" {min} {max} {step} {value} {disabled} use:rangeFill={value} oninput={(e) => put(Number(e.currentTarget.value))} />
    <button class="step" onclick={() => put(value + step)} disabled={disabled || value >= max} aria-label={tr('More: {name}', { name: label })}>+</button>
  </div>
</div>

<style>
  .slider {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .disabled {
    opacity: 0.45;
  }

  .top {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 22px;
  }

  label {
    flex: 1;
    font-size: 13px;
    color: var(--r-fg);
  }

  output {
    min-width: 46px;
    padding: 2px 8px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--r-fg) 7%, transparent);
    color: var(--r-muted);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    text-align: center;
  }

  output.moved {
    background: color-mix(in srgb, var(--r-link) 15%, transparent);
    color: var(--r-link);
    font-weight: 600;
  }

  .back {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    padding: 0;
    border: none;
    border-radius: 50%;
    background: transparent;
    color: var(--r-muted);
  }

  .back:hover:not(:disabled) {
    background: var(--r-hover);
    color: var(--r-link);
  }

  .track {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  input {
    flex: 1;
    min-width: 0;
  }

  .step {
    display: grid;
    place-items: center;
    flex: none;
    width: 26px;
    height: 26px;
    padding: 0;
    border: 1px solid transparent;
    border-radius: 8px;
    background: transparent;
    color: var(--r-muted);
    font-size: 16px;
    line-height: 1;
  }

  .step:hover:not(:disabled) {
    border-color: var(--r-border);
    background: var(--r-hover);
    color: var(--r-fg);
  }

  .step:disabled {
    opacity: 0.35;
  }
</style>
