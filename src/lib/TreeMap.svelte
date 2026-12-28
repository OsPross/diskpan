<script lang="ts">
  import { cubicInOut, cubicOut } from 'svelte/easing'
  import { prefersReducedMotion } from 'svelte/motion'
  import { formatCount, formatSize, settings, t } from './i18n.svelte'
  import { categories, itemName, type Category, type Item, type NodeView } from './scan.svelte'
  import { contains, mix, project, squarify, type Rect } from './treemap'

  interface Props {
    view: NodeView
    /** Item of this folder under the pointer, here or in the list next to the map. */
    hovered?: Item | null
    /** Only this kind of file keeps its colour. */
    only?: Category | null
    onopen: (path: number[]) => void
    onup: () => void
    onmenu: (event: MouseEvent, path: number[], item: Item) => void
  }
  let { view, hovered = $bindable(null), only = null, onopen, onup, onmenu }: Props = $props()

  interface Inner { item: Item; rect: Rect }
  interface Tile { item: Item; rect: Rect; inner: Inner[] }
  type Colors = Record<Category | 'bg' | 'text' | 'accent', string>
  type Context = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D

  const ZOOM = 380
  const INTRO = 420
  const LABEL = 42
  const GAP = 2
  const FONT = "'Segoe UI Variable Text', 'Segoe UI', system-ui, sans-serif"

  let canvas: HTMLCanvasElement
  let width = $state(0)
  let height = $state(0)
  let pointer = $state.raw<{ x: number; y: number; tile: Tile; inner: Inner | null } | null>(null)
  let colors: Colors
  let tiles: Tile[] = []
  let shown: NodeView | null = null
  /** The resting map, so that following the pointer redraws only the outline. */
  let still: OffscreenCanvas | null = null
  let frame = 0
  let moving = false

  const full = (): Rect => ({ x: 0, y: 0, w: width, h: height })

  function layout(v: NodeView): Tile[] {
    const rects = squarify(v.items.map((i) => i.size), full())
    return v.items.map((item, i) => {
      const r = rects[i]
      const room = item.children.length > 0 && r.w > 70 && r.h > LABEL + 30
      const inner = room
        ? squarify(item.children.map((c) => c.size), { x: r.x + 6, y: r.y + LABEL, w: r.w - 12 - GAP, h: r.h - LABEL - 6 - GAP })
        : []
      return { item, rect: r, inner: inner.map((rect, n) => ({ item: item.children[n], rect })) }
    })
  }

  /** Canvas cannot use CSS variables, so the browser resolves them through the element's colour. */
  function readColors(): Colors {
    const read = (name: string) => {
      canvas.style.color = `var(--${name})`
      return getComputedStyle(canvas).color
    }
    const kinds = categories.map((c) => [c, read(`kind-${c}`)])
    return Object.fromEntries([...kinds, ...['bg', 'text', 'accent'].map((n) => [n, read(n)])]) as Colors
  }

  function fit(ctx: Context, text: string, max: number): string {
    if (ctx.measureText(text).width <= max) return text
    let low = 0
    let high = text.length
    while (low < high) {
      const mid = Math.ceil((low + high) / 2)
      if (ctx.measureText(text.slice(0, mid) + '…').width <= max) low = mid
      else high = mid - 1
    }
    return low ? text.slice(0, low) + '…' : ''
  }

  function box(ctx: Context, r: Rect, radius: number) {
    ctx.beginPath()
    ctx.roundRect(r.x, r.y, r.w, r.h, Math.min(radius, r.w / 2, r.h / 2))
  }

  const shrink = (r: Rect): Rect => ({ ...r, w: Math.max(0.5, r.w - GAP), h: Math.max(0.5, r.h - GAP) })
  const visible = (r: Rect) => r.x < width && r.y < height && r.x + r.w > 0 && r.y + r.h > 0

  function fill(ctx: Context, r: Rect, item: Item, strength: number, alpha: number, radius: number) {
    const dimmed = only && item.category !== only
    ctx.globalAlpha = alpha
    ctx.fillStyle = colors.bg
    box(ctx, r, radius)
    ctx.fill()
    ctx.globalAlpha = alpha * strength * (dimmed ? 0.25 : 1)
    ctx.fillStyle = colors[item.category]
    ctx.fill()
  }

  function paint(ctx: Context, list: Tile[], move: (r: Rect, index: number) => Rect, alpha: number | ((index: number) => number)) {
    list.forEach((tile, index) => {
      const { item, rect, inner } = tile
      const outer = move(rect, index)
      const a = typeof alpha === 'number' ? alpha : alpha(index)
      if (a <= 0 || !visible(outer)) return
      const r = shrink(outer)
      fill(ctx, r, item, inner.length ? 0.2 : 0.42, a, 5)

      for (const { item: child, rect: small } of inner) {
        // Inner tiles keep their place in the outer one while it moves.
        const n = shrink(project(small, rect, outer))
        if (n.w < 2 || n.h < 2) continue
        fill(ctx, n, child, 0.42, a, 3)
        if (n.w > 54 && n.h > 20) {
          ctx.globalAlpha = a * 0.85
          ctx.fillStyle = colors.text
          ctx.font = `12px ${FONT}`
          ctx.fillText(fit(ctx, itemName(child), n.w - 12), n.x + 6, n.y + 15)
        }
      }

      if (r.w > 44 && r.h > 24) {
        ctx.globalAlpha = a
        ctx.fillStyle = colors.text
        ctx.font = `600 13px ${FONT}`
        ctx.fillText(fit(ctx, itemName(item), r.w - 16), r.x + 8, r.y + 18)
        if (r.h > LABEL) {
          ctx.font = `12px ${FONT}`
          ctx.fillText(fit(ctx, formatSize(item.size), r.w - 16), r.x + 8, r.y + 34)
        }
      }
    })
    ctx.globalAlpha = 1
  }

  function prepare(target: HTMLCanvasElement | OffscreenCanvas): Context {
    const ratio = devicePixelRatio
    const [w, h] = [Math.max(1, Math.round(width * ratio)), Math.max(1, Math.round(height * ratio))]
    if (target.width !== w || target.height !== h) {
      target.width = w
      target.height = h
    }
    const ctx = target.getContext('2d') as Context
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0)
    ctx.fillStyle = colors.bg
    ctx.fillRect(0, 0, width, height)
    return ctx
  }

  function drawStill() {
    still ??= new OffscreenCanvas(1, 1)
    paint(prepare(still), tiles, (r) => r, 1)
    drawOutline()
  }

  function drawOutline() {
    if (!still) return
    const ctx = prepare(canvas)
    ctx.drawImage(still, 0, 0, width, height)
    const tile = tiles.find((o) => o.item === hovered)
    if (!tile) return
    const outline = (r: Rect, radius: number, line: number) => {
      box(ctx, { x: r.x + line / 2, y: r.y + line / 2, w: Math.max(0, r.w - line), h: Math.max(0, r.h - line) }, radius)
      ctx.globalAlpha = 0.14
      ctx.fillStyle = colors.text
      ctx.fill()
      ctx.globalAlpha = 1
      ctx.strokeStyle = colors.accent
      ctx.lineWidth = line
      ctx.stroke()
    }
    outline(shrink(tile.rect), 5, 2)
    if (pointer?.inner && pointer.tile === tile) outline(shrink(pointer.inner.rect), 3, 2)
  }

  function run(duration: number, draw: (time: number) => void) {
    const start = performance.now()
    moving = true
    const step = (now: number) => {
      const time = Math.min(1, Math.max(0, (now - start) / duration))
      if (time === 1) {
        moving = false
        drawStill()
        return
      }
      draw(time)
      frame = requestAnimationFrame(step)
    }
    draw(0)
    frame = requestAnimationFrame(step)
  }

  /** `outer` is a parent folder, `inner` the folder that grows out of `tile`. */
  function zoom(outer: Tile[], inner: Tile[], tile: Rect, into: boolean) {
    run(ZOOM, (time) => {
      const p = into ? cubicInOut(time) : 1 - cubicInOut(time)
      const window = mix(tile, full(), p)
      const ctx = prepare(canvas)
      paint(ctx, outer, (r) => project(r, tile, window), 1 - p * p)
      paint(ctx, inner, (r) => project(r, full(), window), p)
    })
  }

  /** Tiles grow into place one after another, largest first. */
  function intro(list: Tile[]) {
    const wait = 0.5 / Math.max(1, Math.min(list.length, 24))
    const progress = (index: number, time: number) =>
      cubicOut(Math.min(1, Math.max(0, (time - Math.min(index, 24) * wait) / 0.5)))
    run(INTRO, (time) => {
      paint(
        prepare(canvas),
        list,
        (r, i) => {
          const p = 0.86 + 0.14 * progress(i, time)
          return { x: r.x + (r.w * (1 - p)) / 2, y: r.y + (r.h * (1 - p)) / 2, w: r.w * p, h: r.h * p }
        },
        (i) => progress(i, time),
      )
    })
  }

  /** Place of the folder at `path` in the map of its parent or grandparent. */
  function placeOf(list: Tile[], from: number[], path: number[]): Rect | null {
    if (path.length <= from.length || !from.every((v, i) => path[i] === v)) return null
    const tile = list.find((o) => o.item.index === path[from.length])
    if (path.length === from.length + 1) return tile?.rect ?? null
    return tile?.inner.find((i) => i.item.index === path[from.length + 1])?.rect ?? null
  }

  $effect(() => {
    void settings.theme
    void settings.language
    void only
    if (!width || !height) return
    cancelAnimationFrame(frame)
    moving = false
    colors = readColors()
    const previous = shown
    const before = previous && layout(previous)
    tiles = layout(view)
    shown = view

    if (previous !== view && !prefersReducedMotion.current) {
      pointer = null
      const into = previous && placeOf(before!, previous.path, view.path)
      const out = previous && placeOf(tiles, view.path, previous.path)
      if (into && into.w > 0 && into.h > 0) zoom(before!, tiles, into, true)
      else if (out && out.w > 0 && out.h > 0) zoom(tiles, before!, out, false)
      else intro(tiles)
      return
    }
    drawStill()
  })

  $effect(() => {
    void hovered
    void pointer
    if (shown && !moving) drawOutline()
  })

  $effect(() => {
    const system = matchMedia('(prefers-color-scheme: dark)')
    const update = () => {
      colors = readColors()
      if (!moving) drawStill()
    }
    system.addEventListener('change', update)
    return () => {
      system.removeEventListener('change', update)
      cancelAnimationFrame(frame)
    }
  })

  function move(event: MouseEvent) {
    const { offsetX: x, offsetY: y } = event
    const tile = tiles.find((o) => contains(o.rect, x, y))
    pointer = tile ? { x, y, tile, inner: tile.inner.find((i) => contains(i.rect, x, y)) ?? null } : null
    hovered = tile?.item ?? null
  }

  function leave() {
    pointer = null
    hovered = null
  }

  const isFolder = (item?: Item | null) => item?.kind === 'dir' && item.index !== null

  function open(deep: boolean) {
    if (!pointer || moving) return
    const { tile, inner } = pointer
    if (!isFolder(tile.item)) return
    const path = [...view.path, tile.item.index!]
    onopen(deep && isFolder(inner?.item) ? [...path, inner!.item.index!] : path)
  }

  function menu(event: MouseEvent) {
    event.preventDefault()
    if (moving) return
    move(event)
    if (!pointer) return
    const { tile, inner } = pointer
    if (tile.item.index === null || tile.item.kind === 'small') return
    const path = [...view.path, tile.item.index]
    const deep = inner && inner.item.index !== null && inner.item.kind !== 'small'
    onmenu(event, deep ? [...path, inner.item.index!] : path, deep ? inner.item : tile.item)
    pointer = null
  }

  let lastWheel = 0
  let turned = 0
  /** One step per turn of the wheel; touchpads send many small ones. */
  function wheel(event: WheelEvent) {
    event.preventDefault()
    const now = performance.now()
    if (now - lastWheel > 250) turned = 0
    lastWheel = now
    if (moving) return
    turned += event.deltaY
    if (Math.abs(turned) < 50) return
    const into = turned < 0
    turned = 0
    // After a zoom the pointer may not have moved over the new tiles yet.
    move(event)
    if (into) open(false)
    else if (view.path.length) onup()
  }

  const target = $derived(pointer ? (pointer.inner?.item ?? pointer.tile.item) : null)
  const share = (item: Item) =>
    (item.size / Math.max(1, view.size)).toLocaleString(settings.language, { style: 'percent', maximumFractionDigits: 1 })
</script>

<!-- The list next to the map offers the same items to keyboards and screen readers. -->
<div class="map" bind:clientWidth={width} bind:clientHeight={height} aria-hidden="true">
  <canvas
    bind:this={canvas}
    class={{ open: isFolder(pointer?.tile.item) }}
    onmousemove={move}
    onmouseleave={leave}
    onclick={() => open(true)}
    onwheel={wheel}
    oncontextmenu={menu}
  ></canvas>
  {#if pointer && target}
    <div
      class="tip"
      style:left="{pointer.x}px"
      style:top="{pointer.y}px"
      style:--x={pointer.x > width / 2 ? 'calc(-100% - 14px)' : '14px'}
      style:--y={pointer.y > height / 2 ? 'calc(-100% - 14px)' : '14px'}
    >
      <strong>{itemName(target)}</strong>
      <span>{formatSize(target.size)}, {share(target)}</span>
      <span class="kind"><i style:background="var(--kind-{target.category})"></i>{t(target.category)}</span>
      {#if target.files > 1}<span class="muted">{t('filesFound')}: {formatCount(target.files)}</span>{/if}
    </div>
  {/if}
</div>

<style>
  .map { position: relative; min-width: 0; min-height: 0; }
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; }
  .open { cursor: pointer; }
  .tip {
    position: absolute;
    z-index: 1;
    display: grid;
    gap: 1px;
    width: max-content;
    max-width: 280px;
    padding: 10px 12px;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: var(--bg);
    pointer-events: none;
    font-variant-numeric: tabular-nums;
    transform: translate(var(--x), var(--y));
    transition: transform 160ms var(--ease);
    animation: appear 140ms ease-out;
  }
  .tip strong { overflow-wrap: anywhere; }
  .kind { display: flex; align-items: center; gap: 7px; }
  i { width: 10px; height: 10px; border-radius: 3px; }
  @keyframes appear { from { opacity: 0; } }
</style>
