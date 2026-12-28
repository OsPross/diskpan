import { getVersion } from '@tauri-apps/api/app'
import { check, type Update } from '@tauri-apps/plugin-updater'
import { sampleData } from './disks'
import { duplicates } from './duplicates.svelte'
import { junk } from './junk.svelte'
import { projects } from './projects.svelte'
import { scan } from './scan.svelte'

const moving = () => scan.removing || projects.removing || junk.removing || duplicates.removing

class Updates {
  version = $state('')
  status = $state<'idle' | 'checking' | 'current' | 'available' | 'installing' | 'checkFailed' | 'installFailed'>('idle')
  /** Downloaded part from 0 to 1; null while the size is unknown. */
  progress = $state<number | null>(null)
  next = $state.raw<Pick<Update, 'version' | 'body' | 'download' | 'install'> | null>(null)

  async start() {
    this.version = sampleData ? '0.1.0' : await getVersion()
    await this.check()
  }

  async check() {
    if (this.status === 'checking' || this.status === 'installing') return
    this.status = 'checking'
    try {
      this.next = sampleData ? null : await check()
      this.status = this.next ? 'available' : 'current'
    } catch (error) {
      console.error(error)
      this.status = 'checkFailed'
    }
  }

  async install() {
    if (!this.next || this.status === 'installing') return
    this.status = 'installing'
    this.progress = null
    let total = 0
    let read = 0
    try {
      await this.next.download((event) => {
        if (event.event === 'Started') total = event.data.contentLength ?? 0
        if (event.event === 'Progress') read += event.data.chunkLength
        this.progress = total ? Math.min(1, read / total) : null
      })
      // The installer closes the app, which must not interrupt moving files to the bin.
      while (moving()) await new Promise((r) => setTimeout(r, 200))
      await this.next.install()
    } catch (error) {
      console.error(error)
      this.status = 'installFailed'
    }
  }
}

export const updates = new Updates()
