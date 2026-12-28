<script lang="ts">
  import type { Snippet } from 'svelte'
  import { cubicOut } from 'svelte/easing'
  import { prefersReducedMotion, Tween } from 'svelte/motion'
  import { slide } from 'svelte/transition'
  import { formatSize, t } from './i18n.svelte'

  let { moved, children }: { moved: number; children?: Snippet } = $props()

  const shown = new Tween(0, { easing: cubicOut })
  $effect(() => {
    shown.set(moved, { duration: prefersReducedMotion.current ? 0 : 900 })
  })
</script>

<div class="result" role="status" transition:slide={{ duration: prefersReducedMotion.current ? 0 : 220 }}>
  {#if moved}
    <div class="moved">
      <svg viewBox="0 0 40 40" width="40" height="40" aria-hidden="true">
        <circle cx="20" cy="20" r="17" pathLength="1" />
        <path d="m12.5 20.5 5 5 10-11" pathLength="1" />
      </svg>
      <p>
        <strong aria-hidden="true">{t('moved')}: {formatSize(shown.current)}</strong>
        <span class="spoken">{t('moved')}: {formatSize(moved)}.</span>
        {t('movedInfo')}
      </p>
    </div>
  {/if}
  {@render children?.()}
</div>

<style>
  .result { display: grid; gap: 10px; margin-top: 20px; padding: 16px 0; border-block: 1px solid var(--line); overflow-wrap: anywhere; }
  .moved { display: flex; align-items: center; gap: 14px; }
  strong { display: block; font-size: 18px; font-variant-numeric: tabular-nums; }
  .spoken { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  svg { flex: none; fill: none; stroke: var(--safe); stroke-width: 2.5; stroke-linecap: round; stroke-linejoin: round; }
  circle, path { stroke-dasharray: 1; }
  circle { transform: rotate(-90deg); transform-origin: center; animation: trace 520ms var(--ease) backwards; }
  path { animation: trace 320ms 380ms ease-out backwards; }
  @keyframes trace { from { stroke-dashoffset: 1; } }
</style>
