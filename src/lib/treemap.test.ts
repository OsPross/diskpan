import assert from 'node:assert/strict'
import { test } from 'node:test'
import { project, squarify, type Rect } from './treemap.ts'

const near = (a: number, b: number) => assert.ok(Math.abs(a - b) < 0.01, `${a} is not close to ${b}`)
const area: Rect = { x: 10, y: 20, w: 600, h: 400 }

test('tiles are proportional, inside the area and do not overlap', () => {
  const sizes = [500, 300, 120, 80, 40, 40, 9, 1]
  const total = sizes.reduce((a, b) => a + b)
  const tiles = squarify(sizes, area)
  assert.equal(tiles.length, sizes.length)
  tiles.forEach((t, i) => {
    near(t.w * t.h, (sizes[i] / total) * area.w * area.h)
    assert.ok(t.x >= area.x - 0.01 && t.y >= area.y - 0.01)
    assert.ok(t.x + t.w <= area.x + area.w + 0.01 && t.y + t.h <= area.y + area.h + 0.01)
    for (const o of tiles.slice(i + 1)) {
      const overlapX = Math.min(t.x + t.w, o.x + o.w) - Math.max(t.x, o.x)
      const overlapY = Math.min(t.y + t.h, o.y + o.h) - Math.max(t.y, o.y)
      assert.ok(overlapX < 0.01 || overlapY < 0.01)
    }
  })
})

test('handles empty and degenerate input', () => {
  assert.deepEqual(squarify([], area), [])
  assert.equal(squarify([5], { ...area, w: 0 })[0].w, 0)
  const [only] = squarify([7], area)
  for (const key of ['x', 'y', 'w', 'h'] as const) near(only[key], area[key])
})

test('projecting a tile onto the full area fills it', () => {
  const tile = { x: 50, y: 60, w: 100, h: 80 }
  assert.deepEqual(project(tile, tile, area), area)
})
