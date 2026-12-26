<script lang="ts">
  import { t } from '../lib/texto'
  import Frase from './Frase.svelte'
  import type { Config } from '../lib/api'

  let { config = $bindable() }: { config: Config } = $props()
  const rules = $derived(config.cleanup === 'verbatim' ? config.app_rules.filter((r) => r.cleanup && r.cleanup !== 'verbatim') : [])
</script>

{#if rules.length}
  <div class="aviso" role="status">
    <p>
      {#snippet apps()}<strong>{rules.map((r) => r.app).join(', ')}</strong>{/snippet}
      <Frase texto={'Com regra própria, estes apps ainda mandam o ditado para a IA: {apps}.'} partes={{ apps }} />
    </p>
    <button class="texto" onclick={() => rules.forEach((r) => (r.cleanup = null))}>{t('Deixar literais também')}</button>
  </div>
{/if}

<style>
  .aviso { border-left: 3px solid var(--acafrao); padding-left: 0.8rem; }
  p { margin-bottom: 0.35rem; }
</style>
