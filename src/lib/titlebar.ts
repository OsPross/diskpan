import { invoke, isTauri } from '@tauri-apps/api/core'
import type { Theme } from './i18n.svelte'

/** Keeps the native title bar in the page's colours. Returns a cleanup function. */
export function titlebar(theme: Theme): () => void {
  if (!isTauri()) return () => {}
  const system = matchMedia('(prefers-color-scheme: dark)')
  const apply = () => {
    const dark = theme === 'system' ? system.matches : theme === 'dark'
    invoke('set_titlebar', { theme: theme === 'system' ? null : theme, dark }).catch(console.error)
  }
  apply()
  system.addEventListener('change', apply)
  return () => system.removeEventListener('change', apply)
}
