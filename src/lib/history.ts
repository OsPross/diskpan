import { invoke } from '@tauri-apps/api/core'
import { sampleData } from './disks'

export interface SavedScan {
  /** Time in milliseconds, also the identifier. */
  at: number
  root: string
  size: number
}

export interface Comparison {
  total: number
  changes: { path: string; delta: number; rest: boolean }[]
}

const sample = () => import('./sample')

/** Newest first. */
export const loadScans = async (): Promise<SavedScan[]> =>
  sampleData ? (await sample()).sampleScans() : invoke<SavedScan[]>('list_scans')

export const compareScans = async (from: number, to: number): Promise<Comparison> =>
  sampleData ? (await sample()).sampleComparison() : invoke<Comparison>('compare_scans', { from, to })
