# Mapa funcional

Internal project notes in Portuguese.

Levantado em 24/12/2026 a partir de páginas públicas (site, ajuda, notas de versão, reviews).
O binário do Typeless não foi descompilado: os termos de uso dele proíbem. O Prosa
tem nome, visual, textos, prompts e código próprios. A tabela compara o que cada um oferece.

Legenda: ✔ mesma função · ★ o Prosa vai além · — fora do escopo (serviço de nuvem deles)

| Área | Comportamento de referência | Prosa |
|---|---|---|
| Ditar | Atalho para começar e parar, texto no campo em foco | Também dá para segurar para falar. No Linux, o atalho integrado depende do Hyprland |
| Colagem | Texto no campo em foco | No GNOME e no KDE com Wayland, o texto fica num cartão para copiar |
| Limpeza | Tira vícios e repetições, respeita autocorreções, monta listas e parágrafos | Níveis literal, leve e completo. Preserva a ordem da fala de propósito. Não reordena ideias por importância |
| Tom por app | Ajusta o tom ao aplicativo ativo | Automático ou por regra manual, quando o sistema identifica o app |
| Traduzir | Atalho próprio e troca do idioma de destino durante a gravação | ✔ A colagem tem os mesmos limites do ditado |
| Perguntar: editar | Com seleção editável, a instrução falada substitui o trecho | Onde o app consegue ler a seleção. A busca na web não recebe o trecho |
| Perguntar: sobre a seleção | Responde em cartão e preserva o original | Onde o app consegue ler a seleção |
| Perguntar: rápida | Sem seleção, responde em cartão; busca na web quando preciso | ✔ |
| Perguntar: ação | Abre site com a busca já preenchida (Google, YouTube, Amazon, GitHub) | ✔ ★ sites configuráveis; já vêm também Gmail, Agenda, Drive, Maps e Wikipédia |
| Perguntar: redigir | Com o cursor num campo, escreve o rascunho direto nele | Quando não dá para verificar a seleção ou colar, o texto vai para o cartão |
| Idiomas | Detecção automática e variantes regionais | 102 idiomas no seletor. A transcrição depende do modelo. A revisão pode ajustar grafia e vocabulário |
| Interface | Idioma independente do ditado | Português do Brasil, inglês ou espanhol, com opção de seguir o sistema |
| Dicionário | Manual, CSV, automático por correção; busca, edição, exclusão em lote | ✔ ★ avisa e permite desfazer |
| Personalização | Aprende o estilo e mostra o progresso | Perfil local por tipo de app, com opção de desligar. Sem relatório com porcentagem |
| Histórico | Filtros, copiar, repetir com o mesmo áudio, baixar áudio, apagar | ✔ ★ busca, app de origem, bruto × revisado |
| Retenção | Sempre, 1 ano, 1 mês, 1 semana, 24 h, nunca | ✔ |
| Início | Palavras, tempo poupado, ppm, sequência, mapa de atividade, cartão | ✔ ★ fórmula do tempo poupado visível |
| Áudio | Escolha de microfone, medidor, sons, silenciar outros apps | ✔ |
| Geral | Claro/escuro/sistema, iniciar no login, bandeja | ✔ |
| Atualizações | Procurar e instalar versões novas | ✔ Avisa e instala conforme o pacote. Nas instalações manuais, abre a página de versões |
| Atalhos | Vários por modo, com teclas e botões do mouse | Configuráveis no macOS, Windows e Hyprland. O Hyprland recusa algumas combinações |
| Limite por ditado | 9, 15 ou 25 min conforme o plano; contagem no último minuto; salva no histórico | ✔ ★ limite configurável |
| Boas-vindas | Permissões, teste de microfone, prática dos três modos | ✔ ★ sem conta |
| Falhas | Microfone indisponível; repetir pelo histórico | ✔ |
| Fala sussurrada | Listada, sem explicação pública | ✔ ganho automático |
| Processamento | Só em nuvem | ★ transcrição com chave ou Whisper integrado. Revisão com chave, assinatura ou local |
| Sincronização, equipes, SSO, cobrança | Serviço deles | — |

## Diferenças conhecidas

- Fora do Hyprland, o Linux exige configurar os atalhos no próprio ambiente para chamar os comandos do Prosa.
  A colagem depende de `wtype` no Sway e de `xclip` e `xdotool` no X11.
- No X11, o Prosa não lê a seleção. No GNOME e no KDE com Wayland, também não identifica
  o app em foco nem cola automaticamente. Nesses casos, Perguntar responde no cartão.
- A revisão não descarta comentários só por parecerem secundários. Sem revisão, inclusive
  no modo literal, a grafia regional depende da transcrição.
- A tela Estilo mostra o perfil de cinco tipos de app e quantos ditados faltam para o primeiro
  perfil de cada tipo. Sem guardar histórico, o Prosa não aprende novos hábitos.

## Queixas públicas que viraram requisito
1. Reescrita excessiva: nível de correção por app e texto bruto a um clique.
2. Só nuvem: o Prosa baixa o modelo e transcreve enquanto você fala, na placa ou no processador.
   A faixa larga, opcional, indica onde o áudio é tratado e pode mostrar o texto provisório.
3. No Hyprland: colagem dada como certa sem ter chegado, janela que rouba o foco, resposta
   gerada e nunca exibida, captura exclusiva do teclado, queda ao sair pela bandeja.
4. Espaço indevido entre japonês e latim.

## Correções da revisão de lacunas (valem sobre a tabela acima)
- **Cancelar**: Esc ou o botão da cápsula ou da faixa. Nada é inserido. Se cancelar a gravação sem falar, não fica nenhum item.
  Se houve fala e o Prosa guardou o áudio, o item aparece como “Descartado” no histórico, com **Repetir**.
  Esc só é escutado durante a gravação ou o processamento.
- **Encerrar**: o atalho principal (ditar) encerra qualquer modo.
- **Ação em site**: a busca leva só o assunto, nunca a frase falada inteira
  ("abre o YouTube e procura vídeos de café" busca "vídeos de café").
- **Busca na web**: a tela mostra “Pesquisando na web” quando o provedor avisa que está pesquisando.
- **Limite de tempo**: contagem no último minuto; no fim, o texto vai para o histórico e é entregue.
- **Erros** (sem fala, rede, tempo esgotado, provedor, microfone): mensagem clara, nada é inserido.
  **Repetir** só aparece se houve gravação e o Prosa guardou o áudio.
- **Campo de senha**: nunca inserir nem ler; mostrar o cartão. Parcial: depende de o programa informar
  o tipo do campo. No Linux, a tabela do que é percebido está em ARQUITETURA.md, "Inserção no Linux".
- **Sem detecção de campo**: com o envio de contexto ligado, o tom automático pode usar o nome do app e o título da janela.
