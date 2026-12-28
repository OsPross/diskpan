/** Made-up scan for the browser preview. Never part of a release build. */
import type { Comparison, SavedScan } from './history'
import type { JunkGroup, JunkOutcome } from './junk.svelte'
import type { Outcome, Project, ProjectItem, Rating, Reason, Removed } from './projects.svelte'
import type { DuplicateGroup, DuplicateOutcome, DuplicateProgress } from './duplicates.svelte'
import { categories, type BigFile, type Category, type Hits, type Item, type NodeView, type Progress, type Summary } from './scan.svelte'

const GB = 1024 ** 3
interface Fake { name: string; kind: Item['kind']; size: number; children: Fake[] }

const file = (name: string, gb: number): Fake => ({ name, kind: 'file', size: gb * GB, children: [] })
const dir = (name: string, children: Fake[]): Fake => ({
  name,
  kind: 'dir',
  size: children.reduce((a, c) => a + c.size, 0),
  children: children.sort((a, b) => b.size - a.size),
})
const small = (gb: number): Fake => ({ ...file('', gb), kind: 'small' })

const root = dir('C:\\', [
  dir('Games', [dir('Space Trader', [file('world.pak', 48), file('audio.pak', 12), small(1)]), dir('Rally', [file('tracks.bin', 31), small(2)])]),
  dir('Users', [dir('Videos', [file('trip.mp4', 22), file('concert.mkv', 14)]), dir('Projects', [dir('node_modules', [small(9)]), dir('target', [file('app.lib', 3), small(8)])]), dir('AppData', [small(26)])]),
  dir('Windows', [dir('System32', [small(14)]), dir('WinSxS', [small(11)])]),
  dir('Program Files', [dir('Editor', [small(7)]), dir('Browser', [file('chrome.dll', 0.3), small(1)])]),
  file('pagefile.sys', 16),
])

const kinds: Record<string, Category> = { mp4: 'video', mkv: 'video', pak: 'app', dll: 'app', lib: 'app', bin: 'archive' }
const kindOf = (n: Fake): Category => {
  if (n.kind === 'file') return kinds[n.name.split('.').at(-1)!] ?? 'other'
  return n.children[0] ? kindOf(n.children[0]) : 'other'
}
const files = (n: Fake): Fake[] => (n.kind === 'dir' ? n.children.flatMap(files) : [n])

const item = (n: Fake, index: number, nested: boolean): Item => ({
  index,
  name: n.name,
  kind: n.kind,
  category: kindOf(n),
  size: n.size,
  files: 1,
  children: nested ? n.children.map((c, i) => item(c, i, false)) : [],
})

export function sampleNode(path: number[]): NodeView {
  let node = root
  const crumbs = [root.name]
  for (const i of path) {
    node = node.children[i]
    crumbs.push(node.name)
  }
  const all = files(node)
  return {
    path,
    crumbs,
    size: node.size,
    files: 1200,
    items: node.children.map((c, i) => item(c, i, true)),
    categories: categories
      .map((name) => ({ name, size: all.filter((f) => kindOf(f) === name).reduce((a, f) => a + f.size, 0) }))
      .filter((c) => c.size > 0),
  }
}

export function sampleBiggest(path: number[]): BigFile[] {
  const found: BigFile[] = []
  const visit = (n: Fake, at: number[], folder: string[]) =>
    n.children.forEach((c, i) => {
      if (c.kind === 'dir') visit(c, [...at, i], [...folder, c.name])
      else if (c.kind === 'file')
        found.push({ path: [...at, i], name: c.name, folder: folder.join('\\'), category: kindOf(c), size: c.size })
    })
  visit(path.reduce((n, i) => n.children[i], root), path, [])
  return found.sort((a, b) => b.size - a.size)
}

/** Words and extensions only; sizes are read in Rust. */
export function sampleSearch(text: string): Hits {
  const words = text.toLowerCase().split(/\s+/).filter((w) => !/^[<>]/.test(w))
  const shown: Hits['shown'] = []
  const visit = (n: Fake, at: number[], folder: string[]) =>
    n.children.forEach((c, i) => {
      const kind = c.kind
      if ((kind === 'dir' || kind === 'file') && words.every((w) => c.name.toLowerCase().includes(w)))
        shown.push({ path: [...at, i], name: c.name, folder: folder.join('\\'), kind, category: kindOf(c), size: c.size })
      visit(c, [...at, i], [...folder, c.name])
    })
  visit(root, [], [])
  return { count: shown.length, shown: shown.sort((a, b) => b.size - a.size) }
}

export async function sampleRemoveNode(path: number[]): Promise<'protected' | null> {
  await new Promise((r) => setTimeout(r, 500))
  if (['Windows', 'Program Files'].includes(root.children[path[0]].name)) return 'protected'
  const parents = [root]
  for (const i of path.slice(0, -1)) parents.push(parents.at(-1)!.children[i])
  const [gone] = parents.at(-1)!.children.splice(path.at(-1)!, 1)
  for (const p of parents) p.size -= gone.size
  return null
}

const DAY = 86_400_000
let id = 0
let gone: Removed[] = []
const samples: [string, number, boolean, [string, number, string, Rating, Reason | null][]][] = [
  ['shop', 210, false, [['node_modules', 1.4, 'npm ci', 'safe', null], ['.next/cache', 0.6, 'npm run dev', 'safe', null]]],
  ['engine', 95, true, [['target', 6.2, 'cargo build', 'safe', null]]],
  ['notebook', 41, false, [['.venv', 2.1, 'python -m venv', 'check', 'unpinned']]],
  ['legacy-site', 700, false, [['vendor', 0.2, 'composer install', 'blocked', 'tracked']]],
  ['diskpan', 0, true, [['target', 3.4, 'cargo build', 'safe', null], ['node_modules', 0.09, 'npm ci', 'safe', null]]],
]

export const sampleProjects = (): Project[] =>
  samples
    .map(([name, days, uncommitted, items]) => ({
      name,
      path: `C:\\Code\\${name}`,
      changed: Date.now() - days * DAY,
      uncommitted,
      items: items
        .map(([dir, gb, command, rating, reason]) => ({
          id: id++, dir, path: `C:\\Code\\${name}\\${dir}`, size: gb * GB, command, rating, reason,
        }))
        .filter((i) => !gone.some((g) => g.path === i.path)),
    }))
    .filter((p) => p.items.length)

export async function sampleRemove(items: ProjectItem[]): Promise<Outcome[]> {
  await new Promise((r) => setTimeout(r, 700))
  return items.map((item) => {
    if (item.dir === '.venv') return { id: item.id, error: 'failed' }
    gone = [{ at: Date.now(), path: item.path, size: item.size }, ...gone]
    return { id: item.id, error: null }
  })
}

export const sampleRemoved = () => gone

export const sampleScans = (): SavedScan[] =>
  [0, 3, 12].map((days) => ({ at: Date.now() - days * DAY, root: 'C:\\', size: root.size }))

export const sampleComparison = (): Comparison => ({
  total: 23 * GB,
  changes: [
    { path: 'C:\\Games\\Rally', delta: 31 * GB, rest: false },
    { path: 'C:\\Users\\Videos\\concert.mkv', delta: -14 * GB, rest: false },
    { path: 'C:\\Users\\AppData\\Local\\Browser', delta: 4.5 * GB, rest: false },
    { path: 'C:\\Users\\AppData', delta: 1.5 * GB, rest: true },
  ],
})

const group = (name: string, rating: Rating, days: number, folder: string, sizes: number[]): JunkGroup => ({
  id: id++,
  name: { pl: name, en: name },
  note: { pl: 'Przykładowy opis.', en: 'Sample note.' },
  days,
  rating,
  size: sizes.reduce((a, b) => a + b, 0) * GB,
  entries: sizes.map((gb, i) => ({ path: `C:\\Users\\me\\AppData\\Local\\${folder}\\${i}`, size: gb * GB })),
})
let junk = [
  group('Temp', 'safe', 7, 'Temp', [2.4, 0.8, 0.1]),
  group('Cache', 'safe', 0, 'Browser\\Cache', [1.6]),
  group('Logs', 'check', 7, 'Logs', [0.3, 0.02]),
]
export const sampleJunk = () => junk

export async function sampleRemoveJunk(groups: JunkGroup[]): Promise<JunkOutcome> {
  await new Promise((r) => setTimeout(r, 700))
  junk = junk.filter((g) => !groups.includes(g))
  return { moved: groups.reduce((sum, g) => sum + g.size, 0), left: 2 }
}

let stopped = false
export const sampleCancel = () => void (stopped = true)

export async function sampleScan(onProgress: (p: Progress) => void): Promise<Summary | null> {
  stopped = false
  for (let i = 1; i <= 20; i++) {
    await new Promise((r) => setTimeout(r, 100))
    if (stopped) return null
    onProgress({ files: i * 41_237, bytes: (root.size * i) / 20 })
  }
  return { id: 1, root: 'C:\\', files: 824_740, bytes: root.size, skipped: 14, elapsedMs: 2000 }
}

const copies = (gb: number, ...paths: string[]): DuplicateGroup => ({
  size: gb * GB,
  files: paths.map((path, i) => ({ id: id++, path: `C:\\Users\\me\\${path}`, modified: Date.now() - (400 - i * 90) * DAY })),
})

export async function sampleDuplicates(onProgress: (p: DuplicateProgress) => void): Promise<DuplicateGroup[] | null> {
  stopped = false
  for (let i = 0; i <= 20; i++) {
    await new Promise((r) => setTimeout(r, 100))
    if (stopped) return null
    onProgress(i < 5 ? { read: 0, total: 0 } : { read: ((i - 5) / 15) * 14 * GB, total: 14 * GB })
  }
  return [
    copies(4.2, 'Videos\\trip.mp4', 'Desktop\\trip - Copy.mp4', 'Downloads\\trip (1).mp4'),
    copies(0.9, 'Documents\\backup.zip', 'Downloads\\backup.zip'),
    copies(0.02, 'Pictures\\2024\\IMG_2041.jpg', 'Pictures\\phone\\IMG_2041.jpg'),
  ]
}

export async function sampleRemoveDuplicates(ids: number[]): Promise<DuplicateOutcome[]> {
  await new Promise((r) => setTimeout(r, 700))
  return ids.map((id, i) => ({ id, error: ids.length > 2 && i === ids.length - 1 ? 'changed' : null }))
}
