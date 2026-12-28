import { Channel, invoke } from '@tauri-apps/api/core'
import { sampleData } from './disks'
import { t } from './i18n.svelte'

export interface Progress {
  files: number
  bytes: number
}

export interface Summary extends Progress {
  id: number
  root: string
  skipped: number
  elapsedMs: number
}

export const categories = ['video', 'image', 'audio', 'archive', 'app', 'document', 'other'] as const
/** Kind of file; for a folder the kind that takes the most space in it. */
export type Category = (typeof categories)[number]

export interface BigFile {
  /** Positions from the root of the scan. */
  path: number[]
  name: string
  folder: string
  category: Category
  size: number
}

export interface Hits {
  count: number
  /** Largest first; only the first ones when there are many. */
  shown: (BigFile & { kind: 'dir' | 'file' })[]
}

export interface Item {
  index: number | null
  name: string
  kind: 'dir' | 'file' | 'small' | 'rest'
  category: Category
  size: number
  files: number
  children: Item[]
}

export interface NodeView {
  path: number[]
  crumbs: string[]
  size: number
  files: number
  items: Item[]
  categories: { name: Category; size: number }[]
}

export const itemName = (item: Item) =>
  item.kind === 'small' ? t('smallFiles') : item.kind === 'rest' ? t('otherItems') : item.name

const sample = () => import('./sample')

class Scan {
  /** Path being scanned, or null. */
  active = $state<string | null>(null)
  progress = $state<Progress>({ files: 0, bytes: 0 })
  failed = $state(false)
  summary = $state.raw<Summary | null>(null)
  top = $state.raw<NodeView | null>(null)
  /** Folder open in the map. */
  view = $state.raw<NodeView | null>(null)
  /** Position of the item the map should point at once its folder is open. */
  focus = $state<number | null>(null)
  /** Text in the search field; kept while another view is open. */
  query = $state('')
  removing = $state(false)
  #request = 0

  async start(path: string) {
    if (this.active !== null) return
    this.active = path
    this.failed = false
    this.progress = { files: 0, bytes: 0 }
    const onProgress = (p: Progress) => (this.progress = p)
    try {
      const summary = sampleData
        ? await (await sample()).sampleScan(onProgress)
        : await invoke<Summary | null>('start_scan', { path, onProgress: new Channel<Progress>(onProgress) })
      if (summary) {
        const top = await this.#load(summary.id, [])
        const view = this.summary?.root === summary.root && this.view ? await this.#again(summary.id, top, this.view) : top
        this.#request++
        this.summary = summary
        this.top = top
        this.view = view
      }
    } catch (error) {
      console.error(error)
      this.failed = true
    } finally {
      this.active = null
    }
  }

  async cancel() {
    if (sampleData) (await sample()).sampleCancel()
    else await invoke('cancel_scan')
  }

  async open(path: number[]) {
    if (!this.summary) return
    const request = ++this.#request
    const view = await this.#load(this.summary.id, path)
    // A later click or a new scan wins over a slow answer.
    if (request === this.#request) this.view = view
  }

  /** Opens the folder of an item and points at it. */
  async find(path: number[]) {
    await this.open(path.slice(0, -1))
    this.focus = path.at(-1) ?? null
  }

  search(text: string): Promise<Hits> {
    return sampleData ? sample().then((s) => s.sampleSearch(text)) : invoke<Hits>('search_files', { scan: this.summary?.id, text })
  }

  fullPath(path: number[]): Promise<string> {
    return sampleData ? sample().then((s) => s.sampleNode(path).crumbs.join('\\').replace('\\\\', '\\')) : invoke<string>('full_path', { scan: this.summary?.id, path })
  }

  /** Moves one item to the bin. Resolves to a reason when it stays. */
  async remove(path: number[]): Promise<'failed' | 'changed' | 'protected' | null> {
    if (!this.summary || this.removing) return 'failed'
    this.removing = true
    try {
      const error = sampleData
        ? await (await sample()).sampleRemoveNode(path)
        : await invoke<'failed' | 'changed' | 'protected' | null>('remove_node', { scan: this.summary.id, path })
      if (!error) void this.start(this.summary.root)
      return error
    } finally {
      this.removing = false
    }
  }

  /** Largest single files at any depth below a folder. */
  async biggest(path: number[]): Promise<BigFile[]> {
    if (!this.summary) return []
    return sampleData ? (await sample()).sampleBiggest(path) : invoke<BigFile[]>('biggest_files', { scan: this.summary.id, path })
  }

  reveal(path: number[]): Promise<void> {
    return sampleData ? Promise.resolve() : invoke('reveal', { scan: this.summary?.id, path })
  }

  /** The same folder in a new scan, or its nearest parent that is still there. */
  async #again(id: number, top: NodeView, old: NodeView): Promise<NodeView> {
    let view = top
    for (const name of old.crumbs.slice(1)) {
      const next = view.items.find((i) => i.kind === 'dir' && i.name === name)
      if (!next) break
      view = await this.#load(id, [...view.path, next.index!])
    }
    return view
  }

  async #load(scan: number, path: number[]): Promise<NodeView> {
    return sampleData ? (await sample()).sampleNode(path) : invoke<NodeView>('get_node', { scan, path })
  }
}

export const scan = new Scan()
