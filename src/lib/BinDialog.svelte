<script lang="ts">
  import { formatSize, t } from './i18n.svelte'

  interface Props {
    items: { path: string; size: number }[]
    info: string
    busy: boolean
    onconfirm: () => Promise<void>
  }
  let { items, info, busy, onconfirm }: Props = $props()

  let dialog: HTMLDialogElement
  const total = $derived(items.reduce((sum, i) => sum + i.size, 0))

  export const open = () => dialog.showModal()

  async function confirm() {
    await onconfirm()
    dialog.close()
  }
</script>

<dialog bind:this={dialog} aria-labelledby="confirm" oncancel={(e) => busy && e.preventDefault()}>
  <h2 id="confirm">{t('confirmTitle')}</h2>
  <ul>
    {#each items as item (item.path)}
      <li><span class="mono">{item.path}</span><span class="size">{formatSize(item.size)}</span></li>
    {/each}
  </ul>
  <p class="muted">{info}</p>
  <div class="actions">
    <!-- svelte-ignore a11y_autofocus -->
    <button class="secondary" autofocus disabled={busy} onclick={() => dialog.close()}>{t('back')}</button>
    <button class="primary" disabled={busy} onclick={confirm}>
      {busy ? t('moving') : `${t('toBin')}: ${formatSize(total)}`}
    </button>
  </div>
</dialog>

<style>
  dialog {
    width: min(600px, calc(100vw - 48px));
    max-height: calc(100vh - 80px);
    padding: 24px;
    border: 1px solid var(--line);
    border-radius: 10px;
    color: var(--text);
    background: var(--bg);
  }
  dialog[open] { animation: rise 200ms var(--ease); }
  dialog::backdrop { background: rgb(0 0 0 / 0.6); }
  @keyframes rise { from { opacity: 0; transform: translateY(10px); } }
  h2 { font-size: 20px; }
  ul { max-height: 260px; margin: 16px 0; padding: 0; list-style: none; overflow-y: auto; border-block: 1px solid var(--line); }
  li { display: flex; justify-content: space-between; gap: 16px; padding: 8px 0; content-visibility: auto; contain-intrinsic-height: auto 37px; }
  .mono { overflow-wrap: anywhere; }
  .size { font-variant-numeric: tabular-nums; white-space: nowrap; }
  .actions { display: flex; justify-content: flex-end; gap: 10px; margin-top: 20px; }
</style>
