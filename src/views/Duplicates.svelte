<script lang="ts">
  import { cubicOut } from 'svelte/easing'
  import { prefersReducedMotion, Tween } from 'svelte/motion'
  import { SvelteSet } from 'svelte/reactivity'
  import { slide } from 'svelte/transition'
  import BinDialog from '../lib/BinDialog.svelte'
  import { duplicates, type DuplicateGroup } from '../lib/duplicates.svelte'
  import { formatAge, formatCount, formatSize, t, type Key } from '../lib/i18n.svelte'
  import MovedNotice from '../lib/MovedNotice.svelte'
  import { scan } from '../lib/scan.svelte'

  let { goScan }: { goScan: () => void } = $props()

  const PAGE = 50
  const selected = new SvelteSet<number>()
  let limit = $state(PAGE)
  let revealFailed = $state(false)
  let dialog: BinDialog
  let page: HTMLElement

  const chosen = $derived(
    duplicates.groups.flatMap((g) => g.files.filter((f) => selected.has(f.id)).map((f) => ({ ...f, size: g.size }))),
  )
  const chosenSize = $derived(chosen.reduce((sum, f) => sum + f.size, 0))
  const done = $derived(duplicates.progress.total ? duplicates.progress.read / duplicates.progress.total : null)

  const ms = (duration: number) => (prefersReducedMotion.current ? 0 : duration)
  const total = new Tween(0, { easing: cubicOut })
  $effect(() => {
    const extra = duplicates.groups.reduce((sum, g) => sum + g.size * (g.files.length - 1), 0)
    total.set(extra, { duration: ms(700) })
  })

  const name = (path: string) => path.slice(Math.max(path.lastIndexOf('\\'), path.lastIndexOf('/')) + 1)
  /** The last unselected file of a group cannot be selected. */
  const isLast = (g: DuplicateGroup, id: number) => g.files.every((f) => f.id === id || selected.has(f.id))

  function selectCopies() {
    for (const g of duplicates.groups) {
      selected.delete(g.files[0].id)
      for (const f of g.files.slice(1)) selected.add(f.id)
    }
  }

  function toggle(id: number) {
    if (!selected.delete(id)) selected.add(id)
  }

  function search() {
    selected.clear()
    limit = PAGE
    void duplicates.search()
  }

  async function reveal(id: number) {
    revealFailed = false
    try {
      await duplicates.reveal(id)
    } catch (error) {
      console.error(error)
      revealFailed = true
    }
  }

  async function remove() {
    await duplicates.remove(chosen.map((f) => f.id)).catch(console.error)
    selected.clear()
    // The result is shown above the list.
    page.closest('main')?.scrollTo({ top: 0, behavior: prefersReducedMotion.current ? 'auto' : 'smooth' })
  }

  const errorKey = (error: string) => `dup${error[0].toUpperCase()}${error.slice(1)}` as Key
</script>

<div bind:this={page}>
  <h1>{t('duplicates')}</h1>

  {#if duplicates.status === 'searching'}
    <section class="search">
      <div class="row">
        <p role="status">{done === null ? t('dupComparing') : t('dupReading')}</p>
        <button class="secondary" onclick={() => duplicates.cancel()}>{t('cancel')}</button>
      </div>
      <div class={['track', done === null && 'unknown']}><span style:transform={done === null ? undefined : `scaleX(${done})`}></span></div>
      {#if done !== null}
        <p class="muted numbers">{formatSize(duplicates.progress.read)} / {formatSize(duplicates.progress.total)}</p>
      {/if}
    </section>
  {:else if duplicates.status !== 'ready'}
    <p class="lead">{duplicates.status === 'error' ? t('dupError') : scan.summary ? t('dupIntro') : t('dupEmpty')}</p>
    {#if scan.summary}
      <button class="primary" onclick={search}>{t('dupSearch')} {scan.summary.root}</button>
    {:else}
      <button class="primary" onclick={goScan}>{t('goScan')}</button>
    {/if}
  {:else}
    {#if duplicates.result}
      <MovedNotice moved={duplicates.result.moved}>
        {#each duplicates.result.failed as f (f.path)}
          <p><strong>{t('notMoved')}</strong> <span class="mono">{f.path}</span>: {t(errorKey(f.error))}</p>
        {/each}
      </MovedNotice>
    {/if}

    <div class="tools">
      {#if duplicates.groups.length}
        <p class="total"><strong>{formatSize(total.current)}</strong> {t('dupExtra')}</p>
      {:else}
        <p class="lead none">{t('noDuplicates')} {duplicates.root}</p>
      {/if}
      <div class="buttons">
        {#if scan.summary}<button class="secondary" onclick={search}>{t('dupAgain')}</button>{/if}
        {#if chosen.length}
          <button class="secondary" onclick={() => selected.clear()}>{t('clear')}</button>
        {:else if duplicates.groups.length}
          <button class="secondary" onclick={selectCopies}>{t('selectCopies')}</button>
        {/if}
      </div>
    </div>
    <p class="muted">{t('dupSkips')}</p>
    {#if revealFailed}<p role="alert">{t('revealError')}</p>{/if}

    <ul class="groups stagger">
      {#each duplicates.groups.slice(0, limit) as group (group.files[0].id)}
        <li transition:slide={{ duration: ms(260) }}>
          <div class="head">
            <strong>{name(group.files[0].path)}</strong>
            <span class="size">{group.files.length} × {formatSize(group.size)}</span>
          </div>
          {#each group.files as file, i (file.id)}
            <div class={['file', selected.has(file.id) && 'chosen']} transition:slide={{ duration: ms(200) }}>
              <label>
                <input
                  type="checkbox"
                  checked={selected.has(file.id)}
                  disabled={!selected.has(file.id) && isLast(group, file.id)}
                  onchange={() => toggle(file.id)}
                />
                <span class="mono path">{file.path}</span>
              </label>
              {#if i === 0 && !selected.has(file.id)}<span class="keep">{t('dupKeep')}</span>{/if}
              <span class="muted date">{formatAge(file.modified)}</span>
              <button class="link" onclick={() => reveal(file.id)} aria-label="{t('reveal')}: {file.path}">{t('show')}</button>
            </div>
          {/each}
        </li>
      {/each}
    </ul>
    {#if duplicates.groups.length > limit}
      <button class="secondary more" onclick={() => (limit += PAGE)}>{t('showMore')}: {formatCount(duplicates.groups.length - limit)}</button>
    {/if}
  {/if}

  {#if chosen.length && duplicates.status === 'ready'}
    <div class="bar" transition:slide={{ duration: ms(200) }}>
      <span>{t('selectedSize')}: <strong>{formatSize(chosenSize)}</strong></span>
      <button class="primary" onclick={() => dialog.open()}>{t('toBin')}</button>
    </div>
  {/if}
</div>

<BinDialog bind:this={dialog} items={chosen} info={t('dupConfirm')} busy={duplicates.removing} onconfirm={remove} />

<style>
  .search { margin-top: 32px; }
  .row { display: flex; align-items: center; justify-content: space-between; gap: 16px; margin-bottom: 14px; font-size: 16px; }
  .numbers { margin-top: 12px; font-variant-numeric: tabular-nums; }
  .track { height: 4px; border-radius: 2px; background: var(--line); overflow: hidden; }
  .track span { display: block; height: 100%; background: var(--accent); transform-origin: left; transition: transform 200ms linear; }
  .unknown span { width: 30%; animation: travel 1.2s infinite alternate ease-in-out; }
  @keyframes travel { to { transform: translateX(233%); } }

  .tools { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 16px; margin: 20px 0 4px; }
  .buttons { display: flex; gap: 10px; }
  .total { color: var(--muted); font-size: 16px; }
  .total strong { margin-right: 4px; color: var(--text); font-size: 40px; font-weight: 600; font-variant-numeric: tabular-nums; }
  .none { margin: 0; }

  ul { margin: 16px 0 0; padding: 0; list-style: none; border-top: 1px solid var(--line); }
  li { padding: 14px 0; border-bottom: 1px solid var(--line); }
  .head { display: flex; justify-content: space-between; gap: 16px; margin-bottom: 4px; font-size: 16px; }
  .head strong { overflow-wrap: anywhere; }
  .size { white-space: nowrap; font-variant-numeric: tabular-nums; }
  .file { display: flex; align-items: center; gap: 14px; padding: 5px 0; }
  .file label { display: flex; flex: 1; align-items: center; gap: 12px; min-width: 0; }
  .path { overflow-wrap: anywhere; transition: opacity 160ms; }
  .chosen .path { opacity: 0.6; text-decoration: line-through; }
  .keep { color: var(--safe); white-space: nowrap; }
  .date { white-space: nowrap; }
  .link { color: var(--accent); }
  .link:hover { text-decoration: underline; }
  .more { margin-top: 16px; }
</style>
