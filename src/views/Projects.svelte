<script lang="ts">
  import { cubicOut } from 'svelte/easing'
  import { prefersReducedMotion, Tween } from 'svelte/motion'
  import { SvelteSet } from 'svelte/reactivity'
  import { slide } from 'svelte/transition'
  import BinDialog from '../lib/BinDialog.svelte'
  import Choice from '../lib/Choice.svelte'
  import { formatAge, formatSize, t, type Key } from '../lib/i18n.svelte'
  import MovedNotice from '../lib/MovedNotice.svelte'
  import { projects, type Project, type ProjectItem } from '../lib/projects.svelte'
  import RatingBadge from '../lib/RatingBadge.svelte'
  import { scan } from '../lib/scan.svelte'

  let { goScan }: { goScan: () => void } = $props()

  let age = $state<'0' | '30' | '90' | '180'>('0')
  const selected = new SvelteSet<number>()
  let dialog: BinDialog
  let page: HTMLElement

  $effect(() => {
    if (scan.summary) void projects.load(scan.summary.id)
  })

  const old = (p: Project) => p.changed !== null && Date.now() - p.changed >= Number(age) * 86_400_000
  const shown = $derived(age === '0' ? projects.list : projects.list.filter(old))
  const free = (p: Project) => p.items.filter((i) => i.rating !== 'blocked')
  const allSelected = (p: Project) => free(p).every((i) => selected.has(i.id))
  const sum = (items: ProjectItem[]) => items.reduce((total, i) => total + i.size, 0)
  // Only visible items count, so a filter can never hide something about to be removed.
  const chosen = $derived(shown.flatMap(free).filter((i) => selected.has(i.id)))
  const safe = $derived(shown.flatMap((p) => p.items.filter((i) => i.rating === 'safe')))

  const ms = (duration: number) => (prefersReducedMotion.current ? 0 : duration)
  const total = new Tween(0, { easing: cubicOut })
  $effect(() => {
    total.set(sum(shown.flatMap(free)), { duration: ms(600) })
  })

  function toggle(items: ProjectItem[]) {
    const all = items.every((i) => selected.has(i.id))
    for (const { id } of items) {
      if (all) selected.delete(id)
      else selected.add(id)
    }
  }

  async function remove() {
    await projects.remove(chosen).catch(console.error)
    selected.clear()
    // The result is shown above the list.
    page.closest('main')?.scrollTo({ top: 0, behavior: prefersReducedMotion.current ? 'auto' : 'smooth' })
  }

  const errorKey = (error: string) => `err${error[0].toUpperCase()}${error.slice(1)}` as Key
</script>

<div bind:this={page}>
  <h1>{t('projects')}</h1>

  {#if !scan.summary}
    <p class="lead">{t('projectsEmpty')}</p>
    <button class="primary" onclick={goScan}>{t('goScan')}</button>
  {:else if projects.status === 'error'}
    <p class="lead" role="alert">{t('projectsError')}</p>
    <button class="primary" onclick={() => projects.load(scan.summary!.id)}>{t('retry')}</button>
  {:else if projects.status !== 'ready'}
    <p class="lead muted" role="status">{t('searching')}</p>
  {:else}
    {#if projects.result}
      <MovedNotice moved={projects.result.moved}>
        {#each projects.result.failed as f (f.path)}
          <p><strong>{t('notMoved')}</strong> <span class="mono">{f.path}</span>: {t(errorKey(f.error))}</p>
        {/each}
      </MovedNotice>
    {/if}

    {#if projects.list.length === 0}
      <p class="lead">{t('noProjects')}</p>
    {:else}
      <p class="total"><strong>{formatSize(total.current)}</strong> {t('recoverable')}</p>
      <div class="tools">
        <Choice
          label={t('untouched')}
          bind:value={age}
          options={[
            { value: '0', label: t('any') },
            { value: '30', label: t('days30') },
            { value: '90', label: t('days90') },
            { value: '180', label: t('days180') },
          ]}
        />
        {#if chosen.length}
          <button class="secondary" onclick={() => selected.clear()}>{t('clear')}</button>
        {:else if safe.length}
          <button class="secondary" onclick={() => safe.forEach((i) => selected.add(i.id))}>{t('selectShown')}</button>
        {/if}
      </div>

      {#if shown.length === 0}
        <p class="lead">{t('noneInFilter')}</p>
      {/if}
      <ul class="projects stagger">
        {#each shown as project (project.path)}
          <li transition:slide={{ duration: ms(260) }}>
            <label class="head">
              <input
                type="checkbox"
                disabled={!free(project).length}
                checked={free(project).length > 0 && allSelected(project)}
                indeterminate={!allSelected(project) && free(project).some((i) => selected.has(i.id))}
                onchange={() => toggle(free(project))}
              />
              <span class="title">
                <strong>{project.name}</strong>
                <span class="muted path" title={project.path}>{project.path}</span>
              </span>
              <span class="size">{formatSize(sum(project.items))}</span>
            </label>
            <p class="meta muted">
              {#if project.changed}{t('lastChange')}: {formatAge(project.changed)}{/if}{#if project.uncommitted}, {t('uncommitted')}{/if}
            </p>
            {#each project.items as item (item.id)}
              <div class="item" transition:slide={{ duration: ms(220) }}>
                <label>
                  <input
                    type="checkbox"
                    disabled={item.rating === 'blocked'}
                    checked={selected.has(item.id)}
                    onchange={() => toggle([item])}
                  />
                  <span class="mono">{item.dir}</span>
                </label>
                <RatingBadge rating={item.rating} />
                <span class="muted hint">
                  {#if item.reason}{t(item.reason)}{/if}
                  {#if item.rating !== 'blocked'}{t('restoreWith')} <span class="mono">{item.command}</span>{/if}
                </span>
                <span class="size">{formatSize(item.size)}</span>
              </div>
            {/each}
          </li>
        {/each}
      </ul>
    {/if}
  {/if}

  {#if chosen.length}
    <div class="bar" transition:slide={{ duration: ms(200) }}>
      <span>{t('selectedSize')}: <strong>{formatSize(sum(chosen))}</strong></span>
      <button class="primary" onclick={() => dialog.open()}>{t('toBin')}</button>
    </div>
  {/if}
</div>

<BinDialog bind:this={dialog} items={chosen} info={t('confirmInfo')} busy={projects.removing} onconfirm={remove} />

<style>
  .total { margin-top: 20px; color: var(--muted); font-size: 16px; }
  .total strong { margin-right: 4px; color: var(--text); font-size: 40px; font-weight: 600; font-variant-numeric: tabular-nums; }
  .tools { display: flex; flex-wrap: wrap; align-items: end; justify-content: space-between; gap: 16px; margin: 20px 0; }

  ul { margin: 0; padding: 0; list-style: none; }
  .projects { border-top: 1px solid var(--line); }
  .projects > li { padding: 16px 0; border-bottom: 1px solid var(--line); }
  .head { display: flex; align-items: center; gap: 12px; }
  .title { display: flex; flex: 1; flex-wrap: wrap; align-items: baseline; gap: 0 10px; min-width: 0; }
  .title strong { font-size: 16px; }
  .path { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
  .size { font-variant-numeric: tabular-nums; white-space: nowrap; text-align: right; }
  .head .size { font-size: 16px; font-weight: 600; }
  .meta { margin: 0 0 8px 29px; }
  .item {
    display: grid;
    grid-template-columns: minmax(120px, 160px) 104px minmax(0, 1fr) auto;
    align-items: baseline;
    gap: 12px;
    padding: 5px 0 5px 29px;
  }
  .item label { display: flex; align-items: center; gap: 10px; }
  .hint { font-size: 13px; }
  @media (max-width: 760px) {
    .item { grid-template-columns: minmax(0, 1fr) auto auto; }
    .hint { grid-column: 1 / -1; }
  }
</style>
