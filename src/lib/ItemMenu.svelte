<script lang="ts" module>
  export interface Target {
    /** Positions from the root of the scan. */
    path: number[]
    size: number
  }
</script>

<script lang="ts">
  import { tick } from 'svelte'
  import BinDialog from './BinDialog.svelte'
  import { t, type Key } from './i18n.svelte'
  import { scan } from './scan.svelte'

  /** Told about the result of an action, in words; empty when there is nothing to say. */
  let { onmessage }: { onmessage: (text: string) => void } = $props()

  let target = $state.raw<Target | null>(null)
  let place = $state({ x: 0, y: 0 })
  let doomed = $state.raw<{ path: string; size: number }[]>([])
  let menu = $state<HTMLElement>()
  let dialog: BinDialog
  let before: Element | null = null

  export async function open(event: MouseEvent, item: Target) {
    event.preventDefault()
    before = document.activeElement
    target = item
    // The menu key on a keyboard has no pointer position.
    const box = (event.currentTarget as Element).getBoundingClientRect()
    const keyboard = event.clientX === 0 && event.clientY === 0
    place = keyboard ? { x: box.left + 20, y: box.top + 20 } : { x: event.clientX, y: event.clientY }
    await tick()
    if (!menu) return
    const { width, height } = menu.getBoundingClientRect()
    place = { x: Math.min(place.x, innerWidth - width - 8), y: Math.min(place.y, innerHeight - height - 8) }
    menu.querySelector('button')?.focus()
  }

  function close() {
    target = null
    if (before instanceof HTMLElement) before.focus({ preventScroll: true })
  }

  async function run(action: (item: Target) => Promise<string>) {
    const item = target
    if (!item) return
    close()
    onmessage('')
    try {
      onmessage(await action(item))
    } catch (error) {
      console.error(error)
      onmessage(t('actionFailed'))
    }
  }

  const reveal = () =>
    run(async (item) => {
      await scan.reveal(item.path)
      return ''
    })
  const copy = () =>
    run(async (item) => {
      await navigator.clipboard.writeText(await scan.fullPath(item.path))
      return t('pathCopied')
    })
  let removing: Target | null = null
  const ask = () =>
    run(async (item) => {
      doomed = [{ path: await scan.fullPath(item.path), size: item.size }]
      removing = item
      dialog.open()
      return ''
    })

  async function remove() {
    if (!removing) return
    try {
      const error = await scan.remove(removing.path)
      onmessage(error ? `${t('notMoved')}: ${t(`map${error[0].toUpperCase()}${error.slice(1)}` as Key)}` : `${t('moved')}: ${doomed[0].path}`)
    } catch (error) {
      console.error(error)
      onmessage(t('actionFailed'))
    }
  }

  function onkeydown(event: KeyboardEvent) {
    if (!target || !menu) return
    // Keys meant for the menu must not reach the map behind it.
    if (event.key === 'Escape' || event.key === 'Tab') close()
    else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      const items = [...menu.querySelectorAll('button')]
      const step = event.key === 'ArrowDown' ? 1 : -1
      items[(items.indexOf(document.activeElement as HTMLButtonElement) + step + items.length) % items.length].focus()
    } else if (event.key !== 'Enter' && event.key !== ' ') return
    else return event.stopPropagation()
    event.preventDefault()
    event.stopPropagation()
  }
</script>

<svelte:window
  onkeydowncapture={onkeydown}
  onpointerdown={(e) => target && !menu?.contains(e.target as Node) && (target = null)}
  onblur={() => (target = null)}
  onwheel={() => (target = null)}
/>

{#if target}
  <div class="menu" role="menu" bind:this={menu} style:left="{place.x}px" style:top="{place.y}px">
    <button role="menuitem" onclick={reveal}>{t('reveal')}</button>
    <button role="menuitem" onclick={copy}>{t('copyPath')}</button>
    <button role="menuitem" onclick={ask}>{t('toBin')}…</button>
  </div>
{/if}

<BinDialog bind:this={dialog} items={doomed} info={t('mapConfirm')} busy={scan.removing} onconfirm={remove} />

<style>
  .menu {
    position: fixed;
    z-index: 5;
    display: grid;
    min-width: 190px;
    padding: 5px;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: var(--bg);
    animation: open 130ms var(--ease);
    transform-origin: top left;
  }
  button { padding: 7px 12px; border-radius: 5px; text-align: left; }
  button:hover, button:focus-visible { background: var(--hover); outline: none; }
  @keyframes open { from { opacity: 0; transform: scale(0.95); } }
</style>
