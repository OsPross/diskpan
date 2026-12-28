<script lang="ts">
  import { prefersReducedMotion } from 'svelte/motion'
  import { slide } from 'svelte/transition'
  import { defaultBaseline } from '../lib/baseline'
  import { compareScans, loadScans, type Comparison, type SavedScan } from '../lib/history'
  import { formatDelta, formatSize, settings, t } from '../lib/i18n.svelte'
  import { loadRemoved } from '../lib/projects.svelte'
  import { scan } from '../lib/scan.svelte'

  const FIRST = 50

  let scans = $state.raw<SavedScan[]>([])
  let root = $state('')
  let from = $state(0)
  let comparison = $state.raw<Comparison | null>(null)
  let status = $state<'loading' | 'ready' | 'error'>('loading')
  let showAll = $state(false)

  const roots = $derived([...new Set(scans.map((s) => s.root))])
  const ofRoot = $derived(scans.filter((s) => s.root === root))
  const largest = $derived(Math.max(1, ...(comparison?.changes ?? []).map((c) => Math.abs(c.delta))))
  const grew = $derived(comparison?.changes.filter((c) => c.delta > 0) ?? [])
  const shrank = $derived(comparison?.changes.filter((c) => c.delta < 0) ?? [])

  const removed = $derived.by(() => {
    void scan.summary
    return loadRemoved()
  })

  // Also runs when a scan finishes while this view is open.
  $effect(() => {
    void scan.summary
    loadScans().then(
      (list) => {
        scans = list
        pick(scan.summary?.root ?? list[0]?.root ?? '')
        status = 'ready'
      },
      (error) => {
        console.error(error)
        status = 'error'
      },
    )
  })

  function pick(next: string) {
    const list = scans.filter((s) => s.root === next)
    root = next
    from = list.length > 1 ? defaultBaseline(list).at : 0
    void compare()
  }

  let request = 0
  async function compare() {
    const current = ++request
    if (!from) {
      comparison = null
      return
    }
    try {
      const result = await compareScans(from, ofRoot[0].at)
      if (current === request) comparison = result
    } catch (error) {
      console.error(error)
      if (current === request) status = 'error'
    }
  }

  const date = (at: number) =>
    new Date(at).toLocaleString(settings.language, { dateStyle: 'medium', timeStyle: 'short' })
</script>

<h1>{t('history')}</h1>

{#if status === 'error'}
  <p class="lead" role="alert">{t('historyError')}</p>
{:else if status === 'ready'}
  <section>
    <h2>{t('changed')}</h2>
    {#if scans.length === 0}
      <p class="lead">{t('noScans')}</p>
    {:else}
      <div class="pickers">
        {#if roots.length > 1}
          <label>
            {t('location')}
            <select value={root} onchange={(e) => pick(e.currentTarget.value)}>
              {#each roots as option (option)}<option>{option}</option>{/each}
            </select>
          </label>
        {/if}
        {#if ofRoot.length > 1}
          <label>
            {t('since')}
            <select bind:value={from} onchange={compare}>
              {#each ofRoot.slice(1) as s (s.at)}<option value={s.at}>{date(s.at)}</option>{/each}
            </select>
          </label>
        {/if}
      </div>
      {#if ofRoot.length < 2}
        <p class="lead">{t('oneScan')} <span class="muted">{root}, {date(ofRoot[0]?.at ?? scans[0].at)}</span></p>
      {:else if comparison}
        <p class="total"><strong>{formatDelta(comparison.total)}</strong> {root}</p>
        {#if comparison.changes.length === 0}
          <p class="lead">{t('noChanges')}</p>
        {/if}
        {#each [{ title: t('grew'), list: grew }, { title: t('shrank'), list: shrank }] as group (group.title)}
          {#if group.list.length}
            <h3>{group.title}</h3>
            <ul class="stagger">
              {#each group.list as change (change.path)}
                <li class="change" transition:slide={{ duration: prefersReducedMotion.current ? 0 : 220 }}>
                  <span class="path" title={change.path}>
                    <bdi>{change.path}</bdi>{#if change.rest}{' '}<span class="muted">({t('restOfFolder')})</span>{/if}
                  </span>
                  <span class="track"><span class="fill" style:width="{(Math.abs(change.delta) / largest) * 100}%"></span></span>
                  <span class="size">{formatDelta(change.delta)}</span>
                </li>
              {/each}
            </ul>
          {/if}
        {/each}
      {/if}
    {/if}
  </section>
{/if}

<section>
  {#await removed then list}
    <h2>{t('removedTitle')} {#if list.length}<span class="muted">{formatSize(list.reduce((sum, r) => sum + r.size, 0))}</span>{/if}</h2>
    {#if list.length === 0}
      <p class="lead">{t('nothingRemoved')}</p>
    {:else}
      <ul>
        {#each showAll ? list : list.slice(0, FIRST) as entry, i (i)}
          <li class="removed">
            <span class="path" title={entry.path}>{entry.path}</span>
            <span class="muted">{date(entry.at)}</span>
            <span class="size">{formatSize(entry.size)}</span>
          </li>
        {/each}
      </ul>
      {#if list.length > FIRST && !showAll}
        <button class="secondary more" onclick={() => (showAll = true)}>{t('showAll')}: {list.length}</button>
      {/if}
    {/if}
  {:catch}
    <p class="lead" role="alert">{t('historyError')}</p>
  {/await}
</section>

<style>
  .muted { font-weight: 400; }
  section { margin-top: 32px; }
  h2 { margin-bottom: 12px; font-size: 18px; font-weight: 600; }
  h3 { margin: 24px 0 8px; font-size: 14px; font-weight: 600; }
  .lead { margin: 0; }
  .pickers { display: flex; flex-wrap: wrap; gap: 20px; }
  label { display: grid; gap: 6px; font-weight: 600; }
  select {
    min-width: 180px;
    padding: 8px 12px;
    border: 1px solid var(--line);
    border-radius: 6px;
    font: inherit;
    font-weight: 400;
    color: inherit;
    background: var(--bg);
  }
  .pickers:not(:empty) + .total, .pickers:not(:empty) + .lead { margin-top: 20px; }
  .total { color: var(--muted); font-size: 16px; }
  .total strong { margin-right: 4px; color: var(--text); font-size: 40px; font-weight: 600; font-variant-numeric: tabular-nums; }
  ul { margin: 0; padding: 0; list-style: none; border-top: 1px solid var(--line); }
  li { display: grid; align-items: center; gap: 20px; padding: 11px 4px; border-bottom: 1px solid var(--line); font-variant-numeric: tabular-nums; }
  .change { grid-template-columns: minmax(0, 1fr) 120px 80px; }
  .removed { grid-template-columns: minmax(0, 1fr) auto 80px; }
  .path { overflow-wrap: anywhere; user-select: text; }
  .track { height: 4px; border-radius: 2px; background: var(--line); }
  @keyframes grow { from { transform: scaleX(0); } }
  .fill { display: block; height: 100%; transform-origin: left; animation: grow 700ms 120ms var(--ease) backwards; border-radius: 2px; background: var(--accent); }
  .size { text-align: right; white-space: nowrap; }
  .more { margin-top: 16px; }
</style>
