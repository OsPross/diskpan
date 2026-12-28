import { invoke, isTauri } from '@tauri-apps/api/core'

export interface Disk {
  mount: string
  name: string
  total: number
  free: number
  removable: boolean
}

/** True only when the dev server is opened in a normal browser. */
export const sampleData = import.meta.env.DEV && !isTauri()

const GB = 1024 ** 3

export async function listDisks(): Promise<Disk[]> {
  if (sampleData) {
    return [
      { mount: 'C:\\', name: 'System', total: 476 * GB, free: 138 * GB, removable: false },
      { mount: 'D:\\', name: '', total: 931 * GB, free: 702 * GB, removable: false },
      { mount: 'E:\\', name: 'USB', total: 58 * GB, free: 4 * GB, removable: true },
    ]
  }
  return invoke<Disk[]>('list_disks')
}
