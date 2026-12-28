<script lang="ts">
  import { formatSize, t } from '../lib/i18n.svelte'
  import ItemMenu from '../lib/ItemMenu.svelte'
  import { itemName, scan, type BigFile, type Category, type Item } from '../lib/scan.svelte'
  import TreeMap from '../lib/TreeMap.svelte'

  let { goScan }: { goScan: () => void } = $props()

  let hovered = $state.raw<Item | null>(null)
  let only = $state<Category | null>(null)
  let list = $state<'folder' | 'biggest'>('folder')
  let message = $state('')
  let menu = $state<ItemMenu>()
  const view = $derived(scan.view)
  const largest = $derived(view?.items[0]?.size ?? 1)

  let biggest = $state.raw<BigFile[] | null>(null)
  let biggestFailed = $state(false)
  $effect(() => {
    if (list !== 'biggest' || !view) return
    const current = view
    biggestFailed = false
    scan.biggest(current.path).then(
      (files) => {
        if (current === view) biggest = files
      },
      (error) => {
        console.error(error)
        if (current === view) biggestFailed = true
      },
    )
  })

  async function go(path: number[]) {
    hovered = null
    message = ''
    only = null
    await scan.open(path).catch(console.error)
  }

  /** Opens the folder of a file and points at it. */
  async function find(file: BigFile) {
    list = 'folder'
    only = null
    await scan.find(file.path)
  }
  $effect(() => {
    if (scan.focus === null || !view) return
    hovered = view.items.find((i) => i.index === scan.focus) ?? null
    scan.focus = null
  })

  async function reveal(path: number[]) {
    message = ''
    try {
      await scan.reveal(path)
    } catch (error) {
      console.error(error)
      message = t('revealError')
    }
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === 'Backspace' && view?.path.length) void go(view.path.slice(0, -1))
  }

  const show = (item: Item) => (node: HTMLElement) => {
    if (hovered === item) node.scrollIntoView({ block: 'nearest' })
  }
</script>

<svelte:window {onkeydown} />

{#if !view}
  <h1>{t('map')}</h1>
  <p class="lead">{t('mapEmpty')}</p>
  <button class="primary" onclick={goScan}>{t('goScan')}</button>
{:else}
  <div class="page">
    <header>
      <nav aria-label={t('location')}>
        {#each view.crumbs as crumb, i (i)}
          {#if i < view.crumbs.length - 1}
            <button onclick={() => go(view.path.slice(0, i))}>{crumb}</button>
            <span class="muted" aria-hidden="true">/</span>
          {:else}
            <h1>{crumb}</h1>
          {/if}
        {/each}
      </nav>
      <strong>{formatSize(view.size)}</strong>
    </header>

    {#if view.items.length === 0}
      <p class="muted">{t('emptyFolder')}</p>
    {:else}
      <div class="body">
        <TreeMap {view} {only} bind:hovered onopen={go} onup={() => go(view.path.slice(0, -1))} onmenu={(e, path, item) => menu?.open(e, { path, size: item.size })} />
        <aside>
          <div class="tabs">
            <button aria-pressed={list === 'folder'} onclick={() => (list = 'folder')}>{t('inFolder')}</button>
            <button aria-pressed={list === 'biggest'} onclick={() => (list = 'biggest')}>{t('biggestFiles')}</button>
          </div>
          {#if list === 'folder'}
            {#key view}
              <ul class="stagger">
                {#each view.items as item (item.index)}
                  <li {@attach show(item)}>
                    <button
                      class={{ active: hovered === item }}
                      disabled={item.kind === 'small' || item.kind === 'rest'}
                      title={item.kind === 'file' ? `${item.name}\n${t('reveal')}` : itemName(item)}
                      onmouseenter={() => (hovered = item)}
                      onmouseleave={() => (hovered = null)}
                      oncontextmenu={(e) => menu?.open(e, { path: [...view.path, item.index!], size: item.size })}
                      onclick={() => (item.kind === 'dir' ? go([...view.path, item.index!]) : reveal([...view.path, item.index!]))}
                    >
                      <span class="name">{itemName(item)}</span>
                      <span class="size">{formatSize(item.size)}</span>
                      <span class="share" style:background="var(--kind-{item.category})" style:transform="scaleX({item.size / largest})"></span>
                    </button>
                  </li>
                {/each}
              </ul>
            {/key}
          {:else if biggestFailed}
            <p role="alert">{t('scanError')}</p>
          {:else if biggest}
            {#key biggest}
              <ul class="stagger">
                {#each biggest as file (file.path.join())}
                  <li>
                    <button title="{file.folder}\{file.name}" onclick={() => find(file)} oncontextmenu={(e) => menu?.open(e, file)}>
                      <span class="name">{file.name}</span>
                      <span class="size">{formatSize(file.size)}</span>
                      <span class="name muted folder">{file.folder}</span>
                      <span class="share" style:background="var(--kind-{file.category})" style:transform="scaleX({file.size / biggest[0].size})"></span>
                    </button>
                  </li>
                {:else}
                  <li class="muted none">{t('noBigFiles')}</li>
                {/each}
              </ul>
            {/key}
          {/if}
        </aside>
      </div>
      <div class="legend" role="group" aria-label={t('kinds')}>
        {#each view.categories as kind (kind.name)}
          <button aria-pressed={only === kind.name} class={{ faded: only && only !== kind.name }} onclick={() => (only = only === kind.name ? null : kind.name)}>
            <i style:background="var(--kind-{kind.name})"></i>{t(kind.name)} <span class="muted">{formatSize(kind.size)}</span>
          </button>
        {/each}
      </div>
    {/if}

    <footer>
      <button class="link" onclick={() => reveal(view.path)}>{t('reveal')}</button>
      <span class="muted" role="status">{message || t('mapHint')}</span>
    </footer>
    <ItemMenu bind:this={menu} onmessage={(text) => (message = text)} />
  </div>
{/if}

<style>
  .page { display: grid; grid-template-rows: auto minmax(0, 1fr) auto auto; gap: 14px; height: 100%; }
  header { display: flex; align-items: baseline; justify-content: space-between; gap: 24px; }
  header strong { font-size: 20px; white-space: nowrap; font-variant-numeric: tabular-nums; }
  nav { display: flex; flex-wrap: wrap; align-items: baseline; gap: 2px 6px; min-width: 0; }
  nav button { padding: 2px 4px; border-radius: 4px; color: var(--muted); }
  nav button:hover { color: var(--text); background: var(--hover); }
  h1 { font-size: 20px; overflow-wrap: anywhere; }
  .body { display: grid; grid-template-columns: minmax(0, 1fr) 248px; gap: 16px; }
  aside { display: grid; grid-template-rows: auto minmax(0, 1fr); gap: 10px; min-height: 0; }
  .tabs { display: flex; gap: 16px; border-bottom: 1px solid var(--line); }
  .tabs button { padding: 4px 0 8px; color: var(--muted); font-weight: 600; box-shadow: 0 0 0 var(--accent); transition: color 160ms, box-shadow 160ms; }
  .tabs button:hover { color: var(--text); }
  .tabs button[aria-pressed='true'] { color: var(--text); box-shadow: 0 2px 0 var(--accent); }
  ul { margin: 0; padding: 0; list-style: none; overflow-y: auto; min-height: 0; }
  li button {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 1px 12px;
    width: 100%;
    padding: 6px 8px;
    border-radius: 4px;
    text-align: left;
    transition: background 120ms;
  }
  li button:disabled { opacity: 1; color: var(--muted); }
  li button.active, li button:not(:disabled):hover { background: var(--hover); }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .folder { grid-column: 1 / -1; font-size: 12px; }
  .size { color: var(--muted); white-space: nowrap; font-variant-numeric: tabular-nums; }
  .share { grid-column: 1 / -1; height: 3px; margin-top: 3px; border-radius: 2px; transform-origin: left; }
  .none { padding: 6px 8px; }
  .legend { display: flex; flex-wrap: wrap; gap: 4px 6px; margin-left: -8px; }
  .legend button { display: flex; align-items: center; gap: 7px; padding: 4px 8px; border-radius: 4px; transition: opacity 160ms, background 160ms; }
  .legend button:hover, .legend button[aria-pressed='true'] { background: var(--hover); }
  .legend .faded { opacity: 0.5; }
  i { width: 10px; height: 10px; border-radius: 3px; }
  footer { display: flex; align-items: center; gap: 20px; }
  footer span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .link { padding: 4px 0; color: var(--accent); white-space: nowrap; }
  .link:hover { text-decoration: underline; }

  @media (max-width: 760px) {
    .body { grid-template-columns: minmax(0, 1fr); grid-template-rows: minmax(0, 3fr) minmax(0, 2fr); }
  }
</style>
