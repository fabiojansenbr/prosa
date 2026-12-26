<script lang="ts">
  import { t } from '../lib/texto'
  let { loading = false, error = '', retry }: { loading?: boolean; error?: string; retry?: () => void } = $props()
</script>

{#if error}
  <div class="estado" role="alert">
    <p class="erro">{error}</p>
    {#if retry}<button class="botao" onclick={retry}>{t('Tentar de novo')}</button>{/if}
  </div>
{:else if loading}
  <div class="estado" role="status">
    <span class="so-leitor">{t('Carregando')}</span>
    <i></i><i></i><i></i>
  </div>
{/if}

<style>
  .estado { display: grid; justify-items: start; gap: 0.8rem; padding: 1rem 0; }
  /* Linhas de pauta que se preenchem; só aparecem se a espera for perceptível. */
  i { width: 100%; height: 1px; background: linear-gradient(90deg, var(--tinta-3) 50%, var(--pauta) 50%) 100% / 200%; animation: escreve 1.4s ease-in-out infinite, surge 0.2s 0.2s backwards; margin: 0.5rem 0; }
  i:nth-of-type(2) { animation-delay: 0.15s, 0.2s; }
  i:nth-of-type(3) { width: 60%; animation-delay: 0.3s, 0.2s; }
  @keyframes escreve { to { background-position: 0; } }
  @keyframes surge { from { opacity: 0; } }
</style>
