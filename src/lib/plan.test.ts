import assert from 'node:assert/strict'
import { test } from 'node:test'
import { pick } from './plan.ts'

const list = [
  { key: 'copy', size: 50, rank: 2 },
  { key: 'temp', size: 10, rank: 0 },
  { key: 'old', size: 20, rank: 1 },
  { key: 'new', size: 30, rank: 1 },
]

test('starts with the safest and stops at the target', () => {
  assert.deepEqual([...pick(list, 25)], ['temp', 'old'])
  assert.deepEqual([...pick(list, 30)], ['temp', 'old'])
  assert.deepEqual([...pick(list, 31)], ['temp', 'old', 'new'])
  assert.deepEqual([...pick(list, 0)], [])
})

test('takes everything when there is not enough', () => {
  assert.equal(pick(list, 999).size, 4)
})
