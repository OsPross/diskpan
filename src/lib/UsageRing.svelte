<script lang="ts">
  import { cubicOut } from 'svelte/easing'
  import { prefersReducedMotion, Tween } from 'svelte/motion'
  import { t } from './i18n.svelte'

  interface Props {
    ratio: number
    /** Share of the drive already scanned; null when there is nothing to compare with. */
    scanned?: number | null
    busy?: boolean
  }
  let { ratio, scanned = null, busy = false }: Props = $props()

  const shown = new Tween(0, { easing: cubicOut })
  $effect(() => {
    const target = busy ? (scanned ?? 0) : ratio
    shown.set(target, { duration: prefersReducedMotion.current ? 0 : busy ? 200 : 700 })
  })
</script>

<div class={['ring', busy && 'busy']} role="img" aria-label="{Math.round(ratio * 100)}% {t('used')}">
  <svg viewBox="0 0 200 200" aria-hidden="true">
    <circle cx="100" cy="100" r="90" />
    <circle class="value" cx="100" cy="100" r="90" pathLength="1" stroke-dasharray="{shown.current} 1" />
    {#if busy}<circle class="sweep" cx="100" cy="100" r="90" pathLength="1" stroke-dasharray="0.08 0.92" />{/if}
  </svg>
  <div class="label" aria-hidden="true">
    {#if !busy || scanned !== null}<strong>{Math.round(shown.current * 100)}%</strong>{/if}
    <span>{t(busy ? 'scannedShare' : 'used')}</span>
  </div>
</div>

<style>
  .ring { position: relative; width: 208px; aspect-ratio: 1; flex: none; }
  svg { width: 100%; transform: rotate(-90deg); }
  circle { fill: none; stroke: var(--line); stroke-width: 10; }
  .value { stroke: var(--accent); }
  .sweep { stroke: var(--text); stroke-linecap: round; opacity: 0.55; transform-origin: center; animation: sweep 1.4s linear infinite; }
  .label span { transition: opacity 160ms; }
  @keyframes sweep { to { transform: rotate(360deg); } }
  .label { position: absolute; inset: 0; display: grid; place-content: center; text-align: center; color: var(--muted); }
  strong {
    font: 600 44px/1.1 'Segoe UI Variable Display', 'Segoe UI', system-ui, sans-serif;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
</style>
