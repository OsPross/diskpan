<script lang="ts">
  import Choice from '../lib/Choice.svelte'
  import { settings, t } from '../lib/i18n.svelte'
  import { updates } from '../lib/updates.svelte'
</script>

<h1>{t('settings')}</h1>
<div class="groups">
  <Choice
    label={t('theme')}
    bind:value={settings.theme}
    options={[
      { value: 'system', label: t('system') },
      { value: 'light', label: t('light') },
      { value: 'dark', label: t('dark') },
    ]}
  />
  <Choice
    label={t('language')}
    bind:value={settings.language}
    options={[
      { value: 'pl', label: 'Polski' },
      { value: 'en', label: 'English' },
    ]}
  />
  <section>
    <h2>{t('updates')}</h2>
    <p class="muted">Diskpan {updates.version}</p>
    {#if updates.next}
      <h3>{t('newVersion')} {updates.next.version}</h3>
      {#if updates.next.body}<p class="notes">{updates.next.body}</p>{/if}
      {#if updates.status === 'installing'}
        <p role="status">{t('updateDownloading')}</p>
        <div class="track"><span style:transform="scaleX({updates.progress ?? 0})"></span></div>
      {:else}
        {#if updates.status === 'installFailed'}<p role="alert">{t('updateFailed')}</p>{/if}
        <button class="primary" onclick={() => updates.install()}>{t('updateInstall')}</button>
        <p class="muted">{t('updateRestart')}</p>
      {/if}
    {:else}
      <p role="status">
        {#if updates.status === 'current'}{t('updateCurrent')}{:else if updates.status === 'checkFailed'}{t('updateCheckFailed')}{/if}
      </p>
      <button class="secondary" disabled={updates.status === 'checking'} onclick={() => updates.check()}>
        {t(updates.status === 'checking' ? 'updateChecking' : 'updateCheck')}
      </button>
    {/if}
  </section>
</div>

<style>
  section { display: grid; justify-items: start; gap: 10px; }
  h2, h3 { font-size: 16px; font-weight: 600; }
  .notes { max-width: 60ch; white-space: pre-line; overflow-wrap: anywhere; }
  .track { width: 100%; max-width: 320px; height: 4px; border-radius: 2px; background: var(--line); overflow: hidden; }
  .track span { display: block; height: 100%; background: var(--accent); transform-origin: left; transition: transform 200ms linear; }
  .groups { display: grid; gap: 32px; margin-top: 40px; }
</style>
