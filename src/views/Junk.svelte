<script lang="ts">
  import { cubicOut } from 'svelte/easing'
  import { prefersReducedMotion, Tween } from 'svelte/motion'
  import { SvelteSet } from 'svelte/reactivity'
  import { slide } from 'svelte/transition'
  import BinDialog from '../lib/BinDialog.svelte'
  import { formatCount, formatSize, settings, t } from '../lib/i18n.svelte'
  import { junk } from '../lib/junk.svelte'
  import MovedNotice from '../lib/MovedNotice.svelte'
  import RatingBadge from '../lib/RatingBadge.svelte'

  const selected = new SvelteSet<number>()
  let dialog: BinDialog
  let page: HTMLElement

  void junk.load()

  const chosen = $derived(junk.groups.filter((g) => selected.has(g.id)))
  const chosenSize = $derived(chosen.reduce((sum, g) => sum + g.size, 0))
  const safe = $derived(junk.groups.filter((g) => g.rating === 'safe'))

  const ms = (duration: number) => (prefersReducedMotion.current ? 0 : duration)
  const total = new Tween(0, { easing: cubicOut })
  $effect(() => {
    total.set(junk.groups.reduce((sum, g) => sum + g.size, 0), { duration: ms(600) })
  })

  function toggle(id: number) {
    if (!selected.delete(id)) selected.add(id)
  }

  async function remove() {
    await junk.remove(chosen).catch(console.error)
    selected.clear()
    // The result is shown above the list.
    page.closest('main')?.scrollTo({ top: 0, behavior: prefersReducedMotion.current ? 'auto' : 'smooth' })
  }
</script>

<div bind:this={page}>
  <h1>{t('junk')}</h1>

  {#if junk.status === 'error'}
    <p class="lead" role="alert">{t('junkError')}</p>
    <button class="primary" onclick={() => junk.load()}>{t('retry')}</button>
  {:else if junk.status !== 'ready'}
    <p class="lead muted" role="status">{t('junkSearching')}</p>
  {:else}
    {#if junk.result}
      <MovedNotice moved={junk.result.moved}>
        {#if junk.result.left}
          <p><strong>{t('leftInPlace')}: {formatCount(junk.result.left)}.</strong> {t('leftInfo')}</p>
        {/if}
        {#if !junk.result.moved && !junk.result.left}
          <p>{t('junkChanged')}</p>
        {/if}
      </MovedNotice>
    {/if}

    {#if junk.groups.length === 0}
      <p class="lead">{t('noJunk')}</p>
    {:else}
      <div class="tools">
        <p class="total"><strong>{formatSize(total.current)}</strong> {t('recoverable')}</p>
        {#if chosen.length}
          <button class="secondary" onclick={() => selected.clear()}>{t('clear')}</button>
        {:else if safe.length}
          <button class="secondary" onclick={() => safe.forEach((g) => selected.add(g.id))}>{t('selectShown')}</button>
        {/if}
      </div>
      <ul class="stagger">
        {#each junk.groups as group (group.name.en)}
          <li transition:slide={{ duration: ms(260) }}>
            <label>
              <input type="checkbox" checked={selected.has(group.id)} onchange={() => toggle(group.id)} />
              <strong>{group.name[settings.language]}</strong>
              <RatingBadge rating={group.rating} />
              <span class="size">{formatSize(group.size)}</span>
            </label>
            <p class="muted">
              {group.note[settings.language]}
              {#if group.days}{t('untouchedDays')}: {group.days}.{/if}
            </p>
            <details>
              <summary>{t('entries')}: {formatCount(group.entries.length)}</summary>
              <ul class="entries">
                {#each group.entries as entry (entry.path)}
                  <li><span class="mono">{entry.path}</span><span class="size">{formatSize(entry.size)}</span></li>
                {/each}
              </ul>
            </details>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}

  {#if chosen.length}
    <div class="bar" transition:slide={{ duration: ms(200) }}>
      <span>{t('selectedSize')}: <strong>{formatSize(chosenSize)}</strong></span>
      <button class="primary" onclick={() => dialog.open()}>{t('toBin')}</button>
    </div>
  {/if}
</div>

<BinDialog
  bind:this={dialog}
  items={chosen.flatMap((g) => g.entries)}
  info={t('junkConfirm')}
  busy={junk.removing}
  onconfirm={remove}
/>

<style>
  .tools { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 16px; margin: 20px 0; }
  .total { color: var(--muted); font-size: 16px; }
  .total strong { margin-right: 4px; color: var(--text); font-size: 40px; font-weight: 600; font-variant-numeric: tabular-nums; }

  ul { margin: 0; padding: 0; list-style: none; border-top: 1px solid var(--line); }
  li { padding: 16px 0; border-bottom: 1px solid var(--line); }
  label { display: flex; align-items: center; gap: 12px; }
  label strong { font-size: 16px; }
  .size { margin-left: auto; font-variant-numeric: tabular-nums; white-space: nowrap; }
  label .size { font-size: 16px; font-weight: 600; }
  li > p, details { margin: 4px 0 0 29px; }
  summary { width: fit-content; color: var(--muted); cursor: pointer; }
  summary:hover { color: var(--text); }
  .entries { max-height: 260px; margin-top: 8px; overflow-y: auto; }
  .entries li { display: flex; gap: 16px; padding: 7px 0; content-visibility: auto; contain-intrinsic-height: auto 35px; }
  .entries .mono { overflow-wrap: anywhere; user-select: text; }
</style>
