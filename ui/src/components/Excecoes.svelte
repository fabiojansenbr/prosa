<script lang="ts">
  import type { Config } from '../lib/api'

  let { config = $bindable() }: { config: Config } = $props()
  const rules = $derived(config.cleanup === 'verbatim' ? config.app_rules.filter((r) => r.cleanup && r.cleanup !== 'verbatim') : [])
</script>

{#if rules.length}
  <div class="aviso" role="status">
    <p>Com regra própria, estes apps ainda mandam o ditado para a IA: <strong>{rules.map((r) => r.app).join(', ')}</strong>.</p>
    <button class="texto" onclick={() => rules.forEach((r) => (r.cleanup = null))}>Deixar literais também</button>
  </div>
{/if}

<style>
  .aviso { border-left: 3px solid var(--acafrao); padding-left: 0.8rem; }
  p { margin-bottom: 0.35rem; }
</style>
