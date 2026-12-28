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
        this.#request++
        this.summary = summary
        this.top = top
        this.view = top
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

  /** Largest single files at any depth below a folder. */
  async biggest(path: number[]): Promise<BigFile[]> {
    if (!this.summary) return []
    return sampleData ? (await sample()).sampleBiggest(path) : invoke<BigFile[]>('biggest_files', { scan: this.summary.id, path })
  }

  reveal(path: number[]): Promise<void> {
    return sampleData ? Promise.resolve() : invoke('reveal', { scan: this.summary?.id, path })
  }

  async #load(scan: number, path: number[]): Promise<NodeView> {
    return sampleData ? (await sample()).sampleNode(path) : invoke<NodeView>('get_node', { scan, path })
  }
}

export const scan = new Scan()
