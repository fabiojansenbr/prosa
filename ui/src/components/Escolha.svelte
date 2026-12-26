<script lang="ts" generics="T extends string">
  let { value = $bindable(), options, label, onpick }: {
    value: T
    options: [T, string][]
    label: string
    onpick?: (v: T) => void
  } = $props()
  const id = $props.id()
</script>

<div class="escolha" role="radiogroup" aria-label={label}>
  {#each options as [key, text] (key)}
    <label class={{ atual: value === key }}>
      <input class="so-leitor" type="radio" name={id} value={key} checked={value === key}
        onchange={() => { value = key; onpick?.(key) }} />
      <span>{text}</span>
    </label>
  {/each}
</div>

<style>
  .escolha { display: flex; flex-wrap: wrap; align-content: start; gap: 0.1rem 0.35rem; }
  label { position: relative; padding: 0.25rem 0.5rem; border-radius: 3px; color: var(--tinta-2); cursor: pointer; }
  label:hover { color: var(--tinta); background: var(--pauta); }
  .atual, .atual:hover { background: var(--marca); color: var(--sobre-marca); font-weight: 600; }
  label:has(:focus-visible) { outline: 2px solid var(--foco); outline-offset: 2px; }
</style>
