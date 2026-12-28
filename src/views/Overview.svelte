<script lang="ts">
  import { listDisks, sampleData, type Disk } from '../lib/disks'
  import { open } from '@tauri-apps/plugin-dialog'
  import { slide } from 'svelte/transition'
  import { prefersReducedMotion } from 'svelte/motion'
  import { formatCount, formatSize, settings, t } from '../lib/i18n.svelte'
  import { itemName, scan } from '../lib/scan.svelte'
  import UsageRing from '../lib/UsageRing.svelte'

  let { openMap, openFree }: { openMap: () => void; openFree: () => void } = $props()

  let disks = $state<Disk[]>([])
  let status = $state<'loading' | 'ready' | 'error'>('loading')
  let selected = $state('')

  const disk = $derived(disks.find((d) => d.mount === selected) ?? disks[0])
  const ratio = (d: Disk) => (d.total - d.free) / d.total
  const title = (d: Disk) => d.mount.replace(/\\$/, '')

  async function load() {
    status = 'loading'
    try {
      disks = await listDisks()
      status = 'ready'
    } catch (error) {
      console.error(error)
      status = 'error'
    }
  }
  load()

  // Drive scans have a known size to compare with; folders do not.
  const scanned = $derived(disks.find((d) => d.mount === scan.active))
  const done = $derived(scanned ? Math.min(1, scan.progress.bytes / (scanned.total - scanned.free)) : null)

  async function pickFolder() {
    if (sampleData) return
    const path = await open({ directory: true })
    if (path) await scan.start(path)
  }

  async function showInMap(path: number[]) {
    await scan.open(path)
    openMap()
  }

  const seconds = (ms: number) =>
    (ms / 1000).toLocaleString(settings.language, { style: 'unit', unit: 'second', maximumFractionDigits: 1 })
</script>

<h1>{t('overview')}</h1>
{#if sampleData}<p class="muted">{t('sample')}</p>{/if}

{#if status === 'loading'}
  <p class="state muted" role="status">{t('loading')}</p>
{:else if status === 'error'}
  <div class="state" role="alert">
    <p>{t('diskError')}</p>
    <button class="retry" onclick={load}>{t('retry')}</button>
  </div>
{:else if !disk}
  <p class="state muted">{t('noDisks')}</p>
{:else}
  <section class="summary">
    <UsageRing ratio={ratio(disk)} busy={scan.active !== null} scanned={done} />
    <div>
      <h2>{title(disk)} <span class="muted">{disk.name}</span></h2>
      <dl>
        <div><dt>{t('free')}</dt><dd class="main">{formatSize(disk.free)}</dd></div>
        <div><dt>{t('usedSpace')}</dt><dd>{formatSize(disk.total - disk.free)}</dd></div>
        <div><dt>{t('capacity')}</dt><dd>{formatSize(disk.total)}</dd></div>
      </dl>
      {#if scan.active === null}
        <div class="actions">
          <button class="primary" onclick={() => scan.start(disk.mount)}>{t('scan')} {title(disk)}</button>
          <button class="secondary" onclick={pickFolder}>{t('scanFolder')}</button>
          <button class="secondary" onclick={openFree}>{t('freeUp')}</button>
        </div>
      {/if}
    </div>
  </section>

  {#if scan.active !== null}
    <section class="scan" transition:slide={{ duration: prefersReducedMotion.current ? 0 : 220 }}>
      <div class="row">
        <h2>{t('scanning')} {scan.active}</h2>
        <button class="secondary" onclick={() => scan.cancel()}>{t('cancel')}</button>
      </div>
      <div class={['track', done === null && 'unknown']}><span style:transform={done === null ? undefined : `scaleX(${done})`}></span></div>
      <p class="muted numbers">{t('filesFound')}: {formatCount(scan.progress.files)} &nbsp; {t('scannedSize')}: {formatSize(scan.progress.bytes)}</p>
    </section>
  {:else if scan.failed}
    <p class="scan" role="alert">{t('scanError')}</p>
  {:else if scan.summary && scan.top}
    <section class="scan" transition:slide={{ duration: prefersReducedMotion.current ? 0 : 220 }}>
      <div class="row">
        <h2>{t('largest')} <span class="muted">{scan.summary.root}</span></h2>
        <button class="secondary" onclick={() => showInMap([])}>{t('openMap')}</button>
      </div>
      <ul class="stagger">
        {#each scan.top.items.slice(0, 5) as item (item.index)}
          <li>
            <button disabled={item.kind !== 'dir'} onclick={() => showInMap([item.index!])}>
              <span class="name">{itemName(item)}</span>
              <span class="track"><span class="grow" style:transform="scaleX({item.size / scan.top.size})"></span></span>
              <span class="size">{formatSize(item.size)}</span>
            </button>
          </li>
        {/each}
      </ul>
      <p class="muted numbers">
        {t('scannedSize')}: {formatSize(scan.summary.bytes)} &nbsp; {t('filesFound')}: {formatCount(scan.summary.files)} &nbsp;
        {t('time')}: {seconds(scan.summary.elapsedMs)}
        {#if scan.summary.skipped}&nbsp; {t('skipped')}: {formatCount(scan.summary.skipped)}{/if}
      </p>
    </section>
  {/if}

  {#if disks.length > 1}
    <section class="drives" aria-label={t('drives')}>
      {#each disks as d (d.mount)}
        <button aria-pressed={d === disk} onclick={() => (selected = d.mount)}>
          <span class="mount">{title(d)}</span>
          <span class="muted name">{d.name}{d.removable ? ` (${t('removable')})` : ''}</span>
          <span class="track"><span style:transform="scaleX({ratio(d)})"></span></span>
          <span class="size"><span class="muted">{t('free')}</span> {formatSize(d.free)}</span>
        </button>
      {/each}
    </section>
  {/if}
{/if}

<style>
  .muted { color: var(--muted); font-weight: 400; }
  .state { margin-top: 48px; }
  .retry { margin-top: 12px; padding: 8px 16px; border-radius: 6px; background: var(--accent); color: var(--on-accent); }
  .summary { display: flex; flex-wrap: wrap; align-items: center; gap: 32px 56px; margin: 40px 0 48px; }
  h2 { font-size: 18px; font-weight: 600; overflow-wrap: anywhere; }
  dl { display: flex; flex-wrap: wrap; align-items: baseline; gap: 12px 32px; margin-top: 12px; }
  dt { color: var(--muted); }
  dd { font-size: 18px; font-variant-numeric: tabular-nums; }
  .main { font-size: 32px; font-weight: 600; line-height: 1.2; }
  .actions { display: flex; flex-wrap: wrap; gap: 10px; margin-top: 24px; }
  .scan { margin-bottom: 40px; }
  .row { display: flex; align-items: center; justify-content: space-between; gap: 16px; margin-bottom: 14px; }
  .numbers { margin-top: 12px; font-variant-numeric: tabular-nums; }
  .scan > .track span { transition: transform 200ms linear; }
  .grow { animation: grow 700ms 120ms var(--ease) backwards; }
  @keyframes grow { from { transform: scaleX(0); } }
  .unknown span { width: 30%; animation: travel 1.2s infinite alternate ease-in-out; }
  @keyframes travel { to { transform: translateX(233%); } }
  ul { margin: 0; padding: 0; list-style: none; }
  li button {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(60px, 220px) 90px;
    align-items: center;
    gap: 16px;
    width: 100%;
    padding: 9px 12px;
    border-radius: 4px;
    text-align: left;
  }
  li button:not(:disabled):hover { background: var(--hover); }
  li button:disabled { cursor: default; }
  .drives { border-top: 1px solid var(--line); }
  .drives button {
    display: grid;
    grid-template-columns: minmax(48px, auto) minmax(0, 1fr) minmax(60px, 180px) 150px;
    align-items: center;
    gap: 16px;
    width: 100%;
    padding: 14px 12px;
    text-align: left;
    border-bottom: 1px solid var(--line);
    transition: background 160ms;
  }
  .drives button:hover { background: var(--hover); }
  .drives button[aria-pressed='true'] .mount { color: var(--accent); }
  .mount { font-weight: 600; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .track { height: 4px; border-radius: 2px; background: var(--line); overflow: hidden; }
  .track span { display: block; height: 100%; background: var(--accent); transform-origin: left; }
  .size { text-align: right; font-variant-numeric: tabular-nums; white-space: nowrap; }
</style>
