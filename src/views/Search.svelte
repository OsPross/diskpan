<script lang="ts">
  import { formatCount, formatSize, t } from '../lib/i18n.svelte'
  import ItemMenu from '../lib/ItemMenu.svelte'
  import { scan, type Hits } from '../lib/scan.svelte'

  let { goScan, openMap }: { goScan: () => void; openMap: () => void } = $props()

  let hits = $state.raw<Hits | null>(null)
  let failed = $state(false)
  let message = $state('')
  let menu = $state<ItemMenu>()
  let field = $state<HTMLInputElement>()

  /** Ctrl+F while this view is already open. */
  export const focus = () => field?.select()

  $effect(() => {
    const text = scan.query.trim()
    if (!scan.summary || !text) {
      hits = null
      return
    }
    let stale = false
    const timer = setTimeout(async () => {
      try {
        const found = await scan.search(text)
        if (stale) return
        hits = found
        failed = false
      } catch (error) {
        console.error(error)
        if (!stale) failed = true
      }
    }, 100)
    return () => {
      stale = true
      clearTimeout(timer)
    }
  })

  async function show(path: number[]) {
    await scan.find(path)
    openMap()
  }
</script>

<h1>{t('search')}</h1>
{#if !scan.summary}
  <p class="lead">{t('searchEmpty')}</p>
  <button class="primary" onclick={goScan}>{t('goScan')}</button>
{:else}
  <!-- svelte-ignore a11y_autofocus -->
  <input
    type="search"
    autofocus
    spellcheck="false"
    aria-label={t('search')}
    placeholder={t('searchPlaceholder')}
    bind:this={field}
    bind:value={scan.query}
  />
  <p class="muted status" role="status">
    {#if message}{message}
    {:else if failed}{t('searchError')}
    {:else if !hits}{t('searchHint')}
    {:else if hits.count === 0}{t('searchNone')}
    {:else}{t('searchFound')}: {formatCount(hits.count)}{hits.count > hits.shown.length ? `. ${t('searchFirst')}: ${hits.shown.length}` : ''}{/if}
  </p>
  {#if hits?.shown.length}
    <ul class="stagger">
      {#each hits.shown as hit (hit.path.join())}
        <li>
          <button onclick={() => show(hit.path)} oncontextmenu={(e) => menu?.open(e, hit)} title={t('showOnMap')}>
            <i style:background="var(--kind-{hit.category})"></i>
            <span class="name">{hit.name}</span>
            <span class="size">{formatSize(hit.size)}</span>
            <span class="muted folder">{hit.folder || scan.summary.root}</span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  <ItemMenu bind:this={menu} onmessage={(text) => (message = text)} />
{/if}

<style>
  input {
    width: 100%;
    margin-top: 20px;
    padding: 12px 14px;
    border: 1px solid var(--line);
    border-radius: 8px;
    color: inherit;
    background: none;
    font: inherit;
    font-size: 18px;
  }
  input:focus { border-color: var(--accent); outline: none; }
  input::placeholder { color: var(--muted); }
  .status { min-height: 21px; margin: 10px 0 14px; overflow-wrap: anywhere; }
  ul { margin: 0; padding: 0; list-style: none; border-top: 1px solid var(--line); }
  li { border-bottom: 1px solid var(--line); }
  button:not(.primary) {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 0 12px;
    width: 100%;
    padding: 9px 8px;
    text-align: left;
    transition: background 120ms;
  }
  button:not(.primary):hover { background: var(--hover); }
  i { width: 10px; height: 10px; border-radius: 3px; }
  .name { font-weight: 600; }
  .name, .folder { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .folder { grid-column: 2 / -1; font-size: 13px; }
  .size { font-variant-numeric: tabular-nums; white-space: nowrap; }
</style>
