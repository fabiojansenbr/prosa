<script lang="ts">
  let { checked = $bindable(), label, hint = '' }: { checked: boolean; label: string; hint?: string } = $props()
  const id = $props.id()
</script>

<div class="chave">
  <input {id} type="checkbox" role="switch" bind:checked aria-describedby={hint ? `${id}-d` : undefined} />
  <label for={id}>{label}</label>
  {#if hint}<p id="{id}-d" class="miudo fraco">{hint}</p>{/if}
</div>

<style>
  .chave { display: grid; grid-template-columns: auto 1fr; gap: 0 0.75rem; align-items: center; }
  label { padding: 0.15rem 0; }
  p { grid-column: 2; max-width: 34rem; }
  input {
    appearance: none; position: relative; width: 2.3rem; height: 1.3rem; border: 1px solid var(--borda);
    border-radius: 1rem; background: var(--folha); cursor: pointer; transition: background 0.12s;
  }
  input::before {
    content: ''; position: absolute; top: 0.18rem; left: 0.2rem; width: 0.82rem; height: 0.82rem;
    border-radius: 50%; background: var(--borda); transition: translate 0.12s;
  }
  input:checked { background: var(--tinta); border-color: var(--tinta); }
  input:checked::before { translate: 0.95rem; background: var(--acafrao); }
</style>
