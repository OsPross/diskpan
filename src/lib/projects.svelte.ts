import { invoke } from '@tauri-apps/api/core'
import { sampleData } from './disks'
import { scan } from './scan.svelte'

export type Rating = 'safe' | 'check' | 'blocked'
export type Reason = 'unpinned' | 'outputs' | 'tracked' | 'gitUnknown'

export interface ProjectItem {
  id: number
  dir: string
  path: string
  size: number
  command: string
  rating: Rating
  reason: Reason | null
}

export interface Project {
  name: string
  path: string
  changed: number | null
  uncommitted: boolean | null
  items: ProjectItem[]
}

export interface Outcome {
  id: number
  error: 'failed' | 'changed' | 'tracked' | 'protected' | null
}

export interface Removed {
  at: number
  path: string
  size: number
}

export interface Result {
  moved: number
  failed: { path: string; error: NonNullable<Outcome['error']> }[]
}

const sample = () => import('./sample')

class Projects {
  list = $state.raw<Project[]>([])
  status = $state<'idle' | 'loading' | 'ready' | 'error'>('idle')
  removing = $state(false)
  result = $state.raw<Result | null>(null)
  #scan = 0

  /** Loads the projects of a scan once. */
  async load(scanId: number) {
    if (this.#scan === scanId && this.status !== 'error') return
    this.#scan = scanId
    // After a clean-up the old list stays visible until the new one is ready.
    if (!this.result) this.status = 'loading'
    try {
      const list = sampleData
        ? (await sample()).sampleProjects()
        : await invoke<Project[]>('find_projects', { scan: scanId })
      if (this.#scan !== scanId) return
      this.list = list
      this.status = 'ready'
    } catch (error) {
      console.error(error)
      if (this.#scan === scanId) this.status = 'error'
    }
  }

  async remove(items: ProjectItem[], rescan = true) {
    if (this.removing) return
    this.removing = true
    try {
      const ids = items.map((i) => i.id)
      const outcomes = sampleData
        ? await (await sample()).sampleRemove(items)
        : await invoke<Outcome[]>('remove_items', { ids })
      const errors = new Map(outcomes.map((o) => [o.id, o.error]))
      const done = new Set(outcomes.filter((o) => o.error === null).map((o) => o.id))
      this.result = {
        moved: items.filter((i) => done.has(i.id)).reduce((sum, i) => sum + i.size, 0),
        failed: items.flatMap((i) => {
          const error = errors.get(i.id)
          return error ? [{ path: i.path, error }] : []
        }),
      }
      this.list = this.list
        .map((p) => ({ ...p, items: p.items.filter((i) => !done.has(i.id)) }))
        .filter((p) => p.items.length > 0)
      // The map and sizes still show the old state.
      if (rescan && done.size && scan.summary) void scan.start(scan.summary.root)
    } finally {
      this.removing = false
    }
  }

  reveal(id: number): Promise<void> {
    return sampleData ? Promise.resolve() : invoke('reveal_item', { id })
  }
}

export const projects = new Projects()

export const loadRemoved = async (): Promise<Removed[]> =>
  sampleData ? (await sample()).sampleRemoved() : invoke<Removed[]>('removed_items')
