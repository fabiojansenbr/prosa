<script lang="ts">
  import type { Config } from '../lib/api'
  import { NAMES, t } from '../lib/texto'
  import Escolha from './Escolha.svelte'
  let { value = $bindable() }: { value: Config['interface'] } = $props()
  // Cada idioma com o próprio nome: quem caiu num que não lê precisa achar o seu.
  const options: [string, string][] = [['', t('O do sistema')], ...Object.entries(NAMES)]
</script>

<div class="linha">
  <span>{t('Idioma do Prosa')}</span>
  <Escolha bind:value label={t('Idioma do Prosa')} {options} />
</div>
