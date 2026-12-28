export interface Rect {
  x: number
  y: number
  w: number
  h: number
}

/** Squarified treemap: one rectangle per size, in order. Sizes must be sorted, largest first. */
export function squarify(sizes: number[], area: Rect): Rect[] {
  const total = sizes.reduce((a, b) => a + b, 0)
  if (total <= 0 || area.w <= 0 || area.h <= 0) return sizes.map(() => ({ x: area.x, y: area.y, w: 0, h: 0 }))

  const scale = (area.w * area.h) / total
  const areas = sizes.map((s) => s * scale)
  const out: Rect[] = []
  let { x, y, w, h } = area

  for (let start = 0; start < areas.length; ) {
    const side = Math.min(w, h)
    let end = start
    let sum = 0
    let worst = Infinity
    while (end < areas.length) {
      const next = sum + areas[end]
      const ratio = Math.max((side * side * areas[start]) / (next * next), (next * next) / (side * side * areas[end]))
      if (ratio > worst) break
      worst = ratio
      sum = next
      end++
    }
    const thickness = side > 0 ? sum / side : 0
    let offset = 0
    for (let i = start; i < end; i++) {
      const length = thickness > 0 ? areas[i] / thickness : 0
      out.push(
        w >= h
          ? { x, y: y + offset, w: thickness, h: length }
          : { x: x + offset, y, w: length, h: thickness },
      )
      offset += length
    }
    if (w >= h) {
      x += thickness
      w = Math.max(0, w - thickness)
    } else {
      y += thickness
      h = Math.max(0, h - thickness)
    }
    start = end
  }
  return out
}

/** Moves `rect` by the mapping that carries `from` onto `to`. */
export function project(rect: Rect, from: Rect, to: Rect): Rect {
  const sx = to.w / from.w
  const sy = to.h / from.h
  return {
    x: to.x + (rect.x - from.x) * sx,
    y: to.y + (rect.y - from.y) * sy,
    w: rect.w * sx,
    h: rect.h * sy,
  }
}

export function mix(a: Rect, b: Rect, p: number): Rect {
  const at = (from: number, to: number) => from + (to - from) * p
  return { x: at(a.x, b.x), y: at(a.y, b.y), w: at(a.w, b.w), h: at(a.h, b.h) }
}

export const contains = (r: Rect, x: number, y: number) => x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h
