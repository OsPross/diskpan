<script lang="ts">
  import { t } from './i18n.svelte'
  import type { Rating } from './projects.svelte'

  let { rating }: { rating: Rating } = $props()
  const paths = { safe: 'm3 8.5 3.2 3.2L13 5', check: 'M8 3v6M8 12v.5', blocked: 'm4 4 8 8M12 4l-8 8' }
</script>

<span style:color="var(--{rating})">
  <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"><path d={paths[rating]} /></svg>
  {t(rating)}
</span>

<style>
  span { display: inline-flex; align-items: center; gap: 5px; }
  path { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
</style>
