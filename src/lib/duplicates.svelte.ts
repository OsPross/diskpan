import { Channel, invoke } from '@tauri-apps/api/core'
import { sampleData } from './disks'
import { scan } from './scan.svelte'

export interface DuplicateFile {
  id: number
  path: string
  modified: number
}

export interface DuplicateGroup {
  size: number
  /** The best one to keep comes first. */
  files: DuplicateFile[]
}

export interface DuplicateProgress {
  read: number
  /** 0 until it is known which files need reading. */
  total: number
}

export interface DuplicateOutcome {
  id: number
  error: 'failed' | 'changed' | 'last' | 'protected' | null
}

const sample = () => import('./sample')

class Duplicates {
  groups = $state.raw<DuplicateGroup[]>([])
  status = $state<'idle' | 'searching' | 'ready' | 'error'>('idle')
  progress = $state.raw<DuplicateProgress>({ read: 0, total: 0 })
  /** Folder the groups come from. */
  root = $state('')
  removing = $state(false)
  result = $state.raw<{ moved: number; failed: { path: string; error: NonNullable<DuplicateOutcome['error']> }[] } | null>(null)

  async search() {
    if (this.status === 'searching' || this.removing || !scan.summary) return
    const { id, root } = scan.summary
    const before = this.status
    this.status = 'searching'
    this.progress = { read: 0, total: 0 }
    this.result = null
    const onProgress = (p: DuplicateProgress) => (this.progress = p)
    try {
      const groups = sampleData
        ? await (await sample()).sampleDuplicates(onProgress)
        : await invoke<DuplicateGroup[] | null>('find_duplicates', {
            scan: id,
            onProgress: new Channel<DuplicateProgress>(onProgress),
          })
      if (groups) {
        this.groups = groups
        this.root = root
      }
      this.status = groups ? 'ready' : before
    } catch (error) {
      console.error(error)
      this.status = 'error'
    }
  }

  async cancel() {
    if (sampleData) (await sample()).sampleCancel()
    else await invoke('cancel_duplicates')
  }

  async remove(ids: number[], rescan = true) {
    if (this.removing) return
    this.removing = true
    try {
      const outcomes = sampleData
        ? await (await sample()).sampleRemoveDuplicates(ids)
        : await invoke<DuplicateOutcome[]>('remove_duplicates', { ids })
      const errors = new Map(outcomes.map((o) => [o.id, o.error]))
      let moved = 0
      const failed = []
      for (const group of this.groups) {
        for (const { id, path } of group.files) {
          const error = errors.get(id)
          if (error === null) moved += group.size
          else if (error) failed.push({ path, error })
        }
      }
      this.result = { moved, failed }
      this.groups = this.groups
        .map((g) => ({ ...g, files: g.files.filter((f) => errors.get(f.id) !== null) }))
        .filter((g) => g.files.length > 1)
      // The map and sizes still show the old state.
      if (rescan && moved && scan.summary) void scan.start(scan.summary.root)
    } finally {
      this.removing = false
    }
  }

  reveal(id: number): Promise<void> {
    return sampleData ? Promise.resolve() : invoke('reveal_duplicate', { id })
  }
}

export const duplicates = new Duplicates()
