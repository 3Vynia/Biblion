<script lang="ts">
  // A setting that is on or off, said in words, with the switch on the right.
  interface Props {
    label: string
    hint?: string
    checked: boolean
    disabled?: boolean
    onchange: (on: boolean) => void
  }

  let { label, hint, checked, disabled = false, onchange }: Props = $props()
</script>

<label class="toggle" class:disabled>
  <span class="words">
    <span class="name">{label}</span>
    {#if hint}<span class="hint">{hint}</span>{/if}
  </span>
  <input type="checkbox" role="switch" {checked} {disabled} onchange={(e) => onchange(e.currentTarget.checked)} />
  <span class="switch" aria-hidden="true"><span></span></span>
</label>

<style>
  .toggle {
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 4px 0;
    cursor: pointer;
  }

  .disabled {
    opacity: 0.45;
    cursor: default;
  }

  .words {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .name {
    font-size: 13px;
    color: var(--r-fg);
  }

  .hint {
    font-size: 11.5px;
    line-height: 1.4;
    color: var(--r-muted);
  }

  /* The real box lies over the whole row, unseen, so a click anywhere hits it. */
  input {
    position: absolute;
    inset: 0;
    z-index: 1;
    width: 100%;
    height: 100%;
    margin: 0;
    opacity: 0;
    cursor: inherit;
  }

  .switch {
    position: relative;
    flex: none;
    width: 36px;
    height: 21px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--r-fg) 18%, transparent);
    transition: background 0.18s ease;
  }

  .switch span {
    position: absolute;
    top: 2.5px;
    left: 2.5px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--r-bg);
    box-shadow: 0 1px 3px rgb(0 0 0 / 0.3);
    transition: translate 0.18s ease;
  }

  input:checked + .switch {
    background: var(--r-link);
  }

  input:checked + .switch span {
    translate: 15px 0;
  }

  input:focus-visible + .switch {
    outline: 2px solid var(--r-link);
    outline-offset: 2px;
  }

  @media (prefers-reduced-motion: reduce) {
    .switch,
    .switch span {
      transition: none;
    }
  }
</style>
