<script lang="ts">
  import { cubicOut } from 'svelte/easing'
  import { prefersReducedMotion } from 'svelte/motion'
  import { fly } from 'svelte/transition'
  import { settings, t } from './lib/i18n.svelte'
  import Icon, { type IconName } from './lib/Icon.svelte'
  import { titlebar } from './lib/titlebar'
  import { updates } from './lib/updates.svelte'
  import MapView from './views/MapView.svelte'
  import FreeSpace from './views/FreeSpace.svelte'
  import Search from './views/Search.svelte'
  import Duplicates from './views/Duplicates.svelte'
  import History from './views/History.svelte'
  import Junk from './views/Junk.svelte'
  import Projects from './views/Projects.svelte'
  import Overview from './views/Overview.svelte'
  import Settings from './views/Settings.svelte'

  const views: IconName[] = ['overview', 'map', 'search', 'projects', 'history', 'junk', 'duplicates', 'settings']
  const ITEM = 48

  /** "free" opens from the overview and has no place of its own in the navigation. */
  let view = $state<IconName | 'free'>('overview')
  const place = $derived(view === 'free' ? 'overview' : view)
  let search = $state<Search>()

  function onkeydown(event: KeyboardEvent) {
    if (event.key.toLowerCase() !== 'f' || !event.ctrlKey || event.altKey || event.shiftKey) return
    event.preventDefault()
    if (document.querySelector('dialog[open]')) return
    view = 'search'
    search?.focus()
  }

  updates.start().catch(console.error)

  $effect(() => {
    document.documentElement.dataset.theme = settings.theme
    localStorage.setItem('theme', settings.theme)
    return titlebar(settings.theme)
  })
  $effect(() => {
    document.documentElement.lang = settings.language
    localStorage.setItem('language', settings.language)
  })
</script>

<svelte:window {onkeydown} />

<div class="shell">
  <nav aria-label={t('nav')}>
    <span class="marker" style:transform="translateY({views.indexOf(place) * ITEM}px)"></span>
    {#each views as name (name)}
      <button aria-current={place === name ? 'page' : undefined} onclick={() => (view = name)}>
        <Icon {name} />
        <span>{t(name)}</span>
        {#if name === 'settings' && updates.next}<i title="{t('newVersion')} {updates.next.version}"></i>{/if}
      </button>
    {/each}
  </nav>

  <main>
    {#key view}
      <div class={['view', view === 'map' && 'wide']} in:fly={{ y: 10, duration: prefersReducedMotion.current ? 0 : 220, easing: cubicOut }}>
        {#if view === 'overview'}
          <Overview openMap={() => (view = 'map')} openFree={() => (view = 'free')} />
        {:else if view === 'free'}
          <FreeSpace goScan={() => (view = 'overview')} />
        {:else if view === 'search'}
          <Search bind:this={search} goScan={() => (view = 'overview')} openMap={() => (view = 'map')} />
        {:else if view === 'map'}
          <MapView goScan={() => (view = 'overview')} />
        {:else if view === 'projects'}
          <Projects goScan={() => (view = 'overview')} />
        {:else if view === 'history'}
          <History />
        {:else if view === 'junk'}
          <Junk />
        {:else if view === 'duplicates'}
          <Duplicates goScan={() => (view = 'overview')} />
        {:else}
          <Settings />
        {/if}
      </div>
    {/key}
  </main>
</div>

<style>
  .shell { display: grid; grid-template-columns: 184px minmax(0, 1fr); height: 100%; }
  nav { position: relative; padding: 16px 8px; background: var(--rail); border-right: 1px solid var(--line); overflow-y: auto; }
  nav button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    height: 48px;
    padding: 0 14px;
    border-radius: 6px;
    color: var(--muted);
    transition: background 160ms, color 160ms;
  }
  nav i { flex: none; width: 8px; height: 8px; border-radius: 50%; background: var(--accent); }
  nav button:hover { background: var(--hover); color: var(--text); }
  nav button[aria-current] { color: var(--accent); font-weight: 600; }
  nav button :global(svg) { transition: transform 260ms var(--ease); }
  nav button:hover :global(svg) { transform: scale(1.12); }
  nav button:active :global(svg) { transform: scale(0.9); }
  .marker {
    position: absolute;
    top: 28px;
    left: 8px;
    width: 3px;
    height: 24px;
    border-radius: 2px;
    background: var(--accent);
    transition: transform 260ms var(--ease);
  }
  main { overflow-y: auto; }
  .view { max-width: 860px; padding: 36px 44px; }
  .wide { max-width: none; height: 100%; }

  @media (max-width: 760px) {
    .shell { grid-template-columns: 65px minmax(0, 1fr); }
    nav button span { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
    .view { padding: 28px 24px; }
  }
</style>
