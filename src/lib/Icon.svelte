<script lang="ts" module>
  const paths = {
    overview: 'M12 3a9 9 0 1 0 9 9M12 3v9h9A9 9 0 0 0 12 3Z',
    map: 'M4 4h9v16H4zM13 4h7v7h-7zM13 11h7v9h-7z',
    search: 'M10.5 4a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13ZM15.5 15.5 20 20',
    projects: 'm8 7-5 5 5 5M16 7l5 5-5 5',
    history: 'M3 17l5-6 4 4 8-9M15 6h5v5',
    junk: 'M12 3v8M7 11h10l2.5 9h-15zM7.5 16.5h9',
    duplicates: 'M9 9h11v11H9zM15 9V4H4v11h5',
    settings: 'M4 7h9M19 7h1M4 17h1M11 17h9M16 4.5v5M8 14.5v5',
  }
  export type IconName = keyof typeof paths
</script>

<script lang="ts">
  let { name }: { name: IconName } = $props()
</script>

<svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true">
  <path d={paths[name]} />
</svg>

<style>
  path {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
