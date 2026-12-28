import assert from 'node:assert/strict'
import { test } from 'node:test'
import { defaultBaseline } from './baseline.ts'

const scans = (...hoursAgo: number[]) => hoursAgo.map((h) => ({ at: (1000 - h) * 3_600_000 }))

test('compares with the newest scan at least half a day older', () => {
  assert.deepEqual(defaultBaseline(scans(0, 1, 20, 90)), scans(20)[0])
  assert.deepEqual(defaultBaseline(scans(0, 1, 2)), scans(2)[0])
})
