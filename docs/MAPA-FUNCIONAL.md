# Mapa funcional

Internal project notes in Portuguese.

Levantado em 24/12/2026 a partir de páginas públicas (site, ajuda, notas de versão, reviews).
O binário do Typeless não foi descompilado: os termos de uso dele proíbem. O Prosa
implementa as mesmas funções com nome, visual, textos, prompts e código próprios.

Legenda: ✔ mesma função · ★ o Prosa vai além · — fora do escopo (serviço de nuvem deles)

| Área | Comportamento de referência | Prosa |
|---|---|---|
| Ditar | Atalho inicia, atalho encerra; texto revisado entra no campo em foco | ✔ e ★ também segurar para falar |
| Limpeza | Tira vícios e repetições, respeita autocorreções, monta listas e parágrafos | ✔ ★ níveis: literal, leve, completo |
| Tom por app | Ajusta o tom ao aplicativo ativo | ✔ ★ regra manual por app |
| Traduzir | Atalho próprio; vários idiomas-alvo, troca durante a gravação | ✔ |
| Perguntar: editar | Com seleção editável, a instrução falada substitui o trecho | ✔ também com fatos buscados na web; a busca não vê o trecho |
| Perguntar: sobre a seleção | Responde em cartão e preserva o original | ✔ |
| Perguntar: rápida | Sem seleção, responde em cartão; busca na web quando preciso | ✔ |
| Perguntar: ação | Abre site com a busca já preenchida (Google, YouTube, Amazon, GitHub) | ✔ ★ sites configuráveis; já vêm também Gmail, Agenda, Drive, Maps e Wikipédia |
| Perguntar: redigir | Com o cursor num campo, escreve o rascunho direto nele | ✔ |
| Idiomas | 100+ com detecção automática; variantes regionais | ✔ conforme o modelo escolhido |
| Dicionário | Manual, CSV, automático por correção; busca, edição, exclusão em lote | ✔ ★ avisa e permite desfazer |
| Personalização | Aprende o estilo; pode ser desligada | ✔ perfil local e legível |
| Histórico | Filtros, copiar, repetir com o mesmo áudio, baixar áudio, apagar | ✔ ★ busca, app de origem, bruto × revisado |
| Retenção | Sempre, 1 ano, 1 mês, 1 semana, 24 h, nunca | ✔ |
| Início | Palavras, tempo poupado, ppm, sequência, mapa de atividade, cartão | ✔ ★ fórmula do tempo poupado visível |
| Áudio | Escolha de microfone, medidor, sons, silenciar outros apps | ✔ |
| Geral | Claro/escuro/sistema, iniciar no login, bandeja | ✔ |
| Atalhos | Remapeáveis, vários por modo, botões do mouse | ✔ |
| Limite por ditado | 9, 15 ou 25 min conforme o plano; contagem no último minuto; salva no histórico | ✔ ★ limite configurável |
| Boas-vindas | Permissões, teste de microfone, prática dos três modos | ✔ ★ sem conta |
| Falhas | Microfone indisponível; repetir pelo histórico | ✔ |
| Fala sussurrada | Listada, sem explicação pública | ✔ ganho automático |
| Processamento | Só em nuvem | ★ transcrição com chave ou Whisper integrado. Revisão com chave, assinatura ou local |
| Sincronização, equipes, SSO, cobrança | Serviço deles | — |

## Queixas públicas que viraram requisito
1. Reescrita excessiva: nível de correção por app e texto bruto a um clique.
2. Só nuvem: o Prosa baixa o modelo e transcreve enquanto você fala, na placa ou no processador.
   A faixa larga, opcional, indica onde o áudio é tratado e pode mostrar o texto provisório.
3. No Hyprland: colagem dada como certa sem ter chegado, janela que rouba o foco, resposta
   gerada e nunca exibida, captura exclusiva do teclado, queda ao sair pela bandeja.
4. Espaço indevido entre japonês e latim.

## Correções da revisão de lacunas (valem sobre a tabela acima)
- **Cancelar**: Esc, ou o botão da cápsula ou da faixa. Nada é inserido, mas o áudio e um item "descartado" ficam
  no histórico com Repetir, exceto com retenção "nunca" ou com a guarda de áudio desligada.
  Esc só é escutado durante a gravação ou o processamento.
- **Encerrar**: o atalho principal (ditar) encerra qualquer modo.
- **Ação em site**: a busca leva só o assunto, nunca a frase falada inteira
  ("abre o YouTube e procura vídeos de café" busca "vídeos de café").
- **Busca na web**: a tela diz "Pesquisando na web" enquanto pesquisa.
- **Limite de tempo**: contagem no último minuto; no fim, o texto vai para o histórico e é entregue.
- **Erros** (sem fala, rede, tempo esgotado, provedor, microfone): mensagem clara, nada é
  inserido e o áudio fica disponível para Repetir.
- **Campo de senha**: nunca inserir nem ler; mostrar o cartão. Parcial: depende de o programa informar
  o tipo do campo. No Linux, a tabela do que é percebido está em ARQUITETURA.md, "Inserção no Linux".
- **Sem detecção de campo**: o tom usa só o nome do app.
