<script lang="ts">
  import { call } from '../lib/api'
  import { t } from '../lib/texto'

  const about = call('about').catch(() => null)
</script>

{#await about then info}
  {#if info?.os === 'macos'}
    <p class="miudo medio">{t('Se o acesso já estiver ativado, desligue e ligue o Prosa de novo em Ajustes do Sistema > Privacidade e Segurança.')}</p>
  {/if}
{/await}
