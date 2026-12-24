<script lang="ts">
  let { value = $bindable(), min, max, label, unit = '' }: {
    value: number
    min: number
    max: number
    label: string
    unit?: string
  } = $props()
  const id = $props.id()

  // Só vale ao sair do campo: um campo vazio no meio da digitação não pode ir para o arquivo.
  function commit(e: Event & { currentTarget: HTMLInputElement }) {
    const n = Math.round(e.currentTarget.valueAsNumber)
    if (Number.isFinite(n)) value = Math.min(max, Math.max(min, n))
    e.currentTarget.value = String(value)
  }
</script>

<div class="linha">
  <label for={id}>{label}</label>
  <input {id} type="number" class="numeros" {min} {max} {value} onchange={commit} />
  {#if unit}<span class="medio">{unit}</span>{/if}
</div>

<style>
  input { width: 5rem; }
</style>
