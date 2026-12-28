<script lang="ts" generics="T extends string">
  let {
    label,
    options,
    value = $bindable(),
  }: { label: string; options: { value: T; label: string }[]; value: T } = $props()

  const id = $props.id()
</script>

<fieldset>
  <legend>{label}</legend>
  <div class="options">
    {#each options as option (option.value)}
      <label>
        <input type="radio" name={id} value={option.value} bind:group={value} />
        <span>{option.label}</span>
      </label>
    {/each}
  </div>
</fieldset>

<style>
  fieldset { border: 0; padding: 0; margin: 0; }
  legend { padding: 0; margin-bottom: 8px; font-weight: 600; }
  .options { display: flex; flex-wrap: wrap; gap: 8px; }
  label { position: relative; }
  input { position: absolute; inset: 0; opacity: 0; margin: 0; cursor: pointer; }
  span {
    display: block;
    padding: 7px 16px;
    border: 1px solid var(--line);
    border-radius: 6px;
    transition: background 160ms, color 160ms, border-color 160ms;
  }
  label:hover span { background: var(--hover); }
  input:checked + span { background: var(--accent); border-color: var(--accent); color: var(--on-accent); }
  input:focus-visible + span { outline: 2px solid var(--accent); outline-offset: 2px; }
</style>
