import { invoke } from '@tauri-apps/api/core'
import { sampleData } from './disks'
import type { Language } from './i18n.svelte'
import type { Rating } from './projects.svelte'
import { scan } from './scan.svelte'

export interface JunkGroup {
  id: number
  name: Record<Language, string>
  note: Record<Language, string>
  /** Only entries untouched for this long are listed; 0 means all. */
  days: number
  rating: Rating
  size: number
  entries: { path: string; size: number }[]
}

export interface JunkOutcome {
  moved: number
  left: number
}

const sample = () => import('./sample')

class Junk {
  groups = $state.raw<JunkGroup[]>([])
  status = $state<'idle' | 'loading' | 'ready' | 'error'>('idle')
  removing = $state(false)
  result = $state.raw<JunkOutcome | null>(null)
  #loading = false

  async load() {
    if (this.#loading || this.removing) return
    this.#loading = true
    if (this.status !== 'ready') this.status = 'loading'
    try {
      this.groups = sampleData ? (await sample()).sampleJunk() : await invoke<JunkGroup[]>('find_junk')
      this.status = 'ready'
    } catch (error) {
      console.error(error)
      this.status = 'error'
    } finally {
      this.#loading = false
    }
  }

  async remove(groups: JunkGroup[], rescan = true) {
    if (this.removing || this.#loading) return
    this.removing = true
    try {
      const ids = groups.map((g) => g.id)
      this.result = sampleData
        ? await (await sample()).sampleRemoveJunk(groups)
        : await invoke<JunkOutcome>('remove_junk', { ids })
    } finally {
      this.removing = false
    }
    await this.load()
    // The map and sizes still show the old state.
    if (rescan && this.result.moved && scan.summary) void scan.start(scan.summary.root)
  }
}

export const junk = new Junk()
