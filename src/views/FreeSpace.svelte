<script lang="ts">
  import { cubicOut } from 'svelte/easing'
  import { prefersReducedMotion, Tween } from 'svelte/motion'
  import { SvelteMap } from 'svelte/reactivity'
  import { slide } from 'svelte/transition'
  import BinDialog from '../lib/BinDialog.svelte'
  import { duplicates, type DuplicateGroup } from '../lib/duplicates.svelte'
  import { formatSize, settings, t } from '../lib/i18n.svelte'
  import { junk, type JunkGroup } from '../lib/junk.svelte'
  import MovedNotice from '../lib/MovedNotice.svelte'
  import { pick, type Candidate } from '../lib/plan'
  import { projects, type ProjectItem } from '../lib/projects.svelte'
  import { scan } from '../lib/scan.svelte'

  let { goScan }: { goScan: () => void } = $props()

  const GB = 1024 ** 3
  interface Offer extends Candidate {
    name: string
    kind: 'junk' | 'projects' | 'duplicates'
    junk?: JunkGroup
    project?: ProjectItem
    copies?: DuplicateGroup
    entries: { path: string; size: number }[]
  }

  let wanted = $state<number | null>(10)
  let busy = $state(false)
  let result = $state.raw<{ moved: number; left: number; failed: string[] } | null>(null)
  let dialog: BinDialog
  let page: HTMLElement

  void junk.load()
  $effect(() => {
    if (scan.summary) void projects.load(scan.summary.id)
  })

  // Only what comes back by itself, or stays behind in another copy, is ever suggested.
  const offers = $derived<Offer[]>([
    ...junk.groups
      .filter((g) => g.rating === 'safe')
      .map((g) => ({ key: `junk ${g.name.en}`, name: g.name[settings.language], kind: 'junk' as const, rank: 0, size: g.size, junk: g, entries: g.entries })),
    ...projects.list
      // Projects nobody touched for the longest time come first.
      .toSorted((a, b) => (a.changed ?? Infinity) - (b.changed ?? Infinity))
      .flatMap((p) => p.items.filter((i) => i.rating === 'safe').map((i) => ({ key: i.path, name: `${p.name} / ${i.dir}`, kind: 'projects' as const, rank: 1, size: i.size, project: i, entries: [i] }))),
    ...duplicates.groups.map((g) => {
      const entries = g.files.slice(1).map((f) => ({ path: f.path, size: g.size }))
      return { key: g.files[0].path, name: g.files[0].path, kind: 'duplicates' as const, rank: 2, size: g.size * entries.length, copies: g, entries }
    }),
  ])
  const target = $derived(Math.max(0, wanted ?? 0) * GB)
  const available = $derived(offers.reduce((sum, o) => sum + o.size, 0))

  /** What the user ticked or unticked by hand. New finds must not undo it, only a new goal does. */
  const byHand = new SvelteMap<string, boolean>()
  const picked = $derived(pick(offers, target))
  const isChosen = (key: string) => byHand.get(key) ?? picked.has(key)
  const chosen = $derived(offers.filter((o) => isChosen(o.key)))
  const chosenSize = $derived(chosen.reduce((sum, o) => sum + o.size, 0))
  const loading = $derived(junk.status === 'loading' || (scan.summary !== null && projects.status === 'loading'))

  const ms = (duration: number) => (prefersReducedMotion.current ? 0 : duration)
  const shown = new Tween(0, { easing: cubicOut })
  $effect(() => {
    shown.set(chosenSize, { duration: ms(500) })
  })


  async function remove() {
    const plan = chosen
    const failed: string[] = []
    let moved = 0
    let left = 0
    busy = true
    try {
      const groups = plan.flatMap((o) => o.junk ?? [])
      if (groups.length) {
        await junk.remove(groups, false)
        moved += junk.result?.moved ?? 0
        left = junk.result?.left ?? 0
      }
      const items = plan.flatMap((o) => o.project ?? [])
      if (items.length) {
        await projects.remove(items, false)
        moved += projects.result?.moved ?? 0
        failed.push(...(projects.result?.failed ?? []).map((f) => f.path))
      }
      // Last: a copy only goes while Rust still finds an identical one.
      const ids = plan.flatMap((o) => o.copies?.files.slice(1).map((f) => f.id) ?? [])
      if (ids.length) {
        await duplicates.remove(ids, false)
        moved += duplicates.result?.moved ?? 0
        failed.push(...(duplicates.result?.failed ?? []).map((f) => f.path))
      }
    } catch (error) {
      console.error(error)
      failed.push(t('actionFailed'))
    } finally {
      busy = false
      result = { moved, left, failed }
      if (moved && scan.summary) void scan.start(scan.summary.root)
      page.closest('main')?.scrollTo({ top: 0, behavior: prefersReducedMotion.current ? 'auto' : 'smooth' })
    }
  }
</script>

<div bind:this={page}>
  <h1>{t('freeUp')}</h1>
  {#if result}
    <MovedNotice moved={result.moved}>
      {#if result.left}<p><strong>{t('leftInPlace')}: {result.left}.</strong> {t('leftInfo')}</p>{/if}
      {#each result.failed as path (path)}<p><strong>{t('notMoved')}</strong> <span class="mono">{path}</span></p>{/each}
    </MovedNotice>
  {/if}

  <div class="goal">
    <label>{t('freeWanted')} <input type="number" min="1" max="99999" bind:value={wanted} oninput={() => byHand.clear()} /> GB</label>
    <div class="quick">
      {#each [5, 20, 50] as gb (gb)}<button class="secondary" aria-pressed={wanted === gb} onclick={() => { wanted = gb; byHand.clear() }}>{gb} GB</button>{/each}
    </div>
  </div>
  <p class="total"><strong>{formatSize(shown.current)}</strong> {t('freeChosen')}</p>
  <div class="track"><span style:transform="scaleX({target ? Math.min(1, shown.current / target) : 0})"></span></div>

  <div class="hints">
    {#if loading}
      <p class="muted" role="status">{t('freeLoading')}</p>
    {:else if available < target}
      <p>{t('freeNotEnough')} <strong>{formatSize(available)}</strong>. {t('freeElsewhere')}</p>
    {/if}
    {#if !scan.summary}
      <p>{t('freeNoScan')} <button class="link" onclick={goScan}>{t('goScan')}</button></p>
    {:else if duplicates.status === 'searching'}
      <p class="muted" role="status">{t('dupReading')}</p>
    {:else if duplicates.status !== 'ready'}
      <p><button class="link" onclick={() => duplicates.search()}>{t('freeDuplicates')}</button></p>
    {/if}
  </div>

  {#if offers.length}
    <ul class="stagger">
      {#each offers as offer (offer.key)}
        <li transition:slide={{ duration: ms(240) }}>
          <label>
            <input type="checkbox" checked={isChosen(offer.key)} onchange={(e) => byHand.set(offer.key, e.currentTarget.checked)} />
            <span class="name">{offer.name}</span>
            <span class="muted">{t(offer.kind)}</span>
            <span class="size">{formatSize(offer.size)}</span>
          </label>
        </li>
      {/each}
    </ul>
  {:else if !loading}
    <p class="lead">{t('freeNothing')}</p>
  {/if}

  {#if chosen.length}
    <div class="bar" transition:slide={{ duration: ms(200) }}>
      <span>{t('selectedSize')}: <strong>{formatSize(chosenSize)}</strong></span>
      <button class="primary" onclick={() => dialog.open()}>{t('toBin')}</button>
    </div>
  {/if}
</div>

<BinDialog bind:this={dialog} items={chosen.flatMap((o) => o.entries)} info={t('freeConfirm')} {busy} onconfirm={remove} />

<style>
  .goal { display: flex; flex-wrap: wrap; align-items: center; gap: 14px 24px; margin-top: 24px; font-size: 16px; }
  .goal label { display: flex; align-items: center; gap: 10px; }
  input[type='number'] {
    width: 96px;
    padding: 7px 10px;
    border: 1px solid var(--line);
    border-radius: 6px;
    color: inherit;
    background: none;
    font: inherit;
    font-weight: 600;
  }
  input[type='number']:focus { border-color: var(--accent); outline: none; }
  .quick { display: flex; gap: 8px; }
  .quick [aria-pressed='true'] { box-shadow: inset 0 0 0 1px var(--accent); color: var(--accent); }
  .total { margin-top: 24px; color: var(--muted); font-size: 16px; }
  .total strong { margin-right: 4px; color: var(--text); font-size: 40px; font-weight: 600; font-variant-numeric: tabular-nums; }
  .track { height: 6px; margin-top: 10px; border-radius: 3px; background: var(--line); overflow: hidden; }
  .track span { display: block; height: 100%; background: var(--accent); transform-origin: left; }
  .hints { display: grid; gap: 6px; margin: 16px 0; }
  .link { padding: 0; color: var(--accent); }
  .link:hover { text-decoration: underline; }
  ul { margin: 0; padding: 0; list-style: none; border-top: 1px solid var(--line); }
  li { border-bottom: 1px solid var(--line); }
  li label { display: flex; align-items: center; gap: 12px; padding: 11px 0; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; }
  li .muted { white-space: nowrap; }
  .size { margin-left: auto; white-space: nowrap; font-variant-numeric: tabular-nums; }
</style>
