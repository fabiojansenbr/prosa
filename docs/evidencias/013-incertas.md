# 3.6 · Revisão de palavras incertas

[Plano](../PRD-evolucao-do-prosa.md) · [Critérios](../../specs/013-incertas.md)

## Uso e efeito

- Uma escolha de baixa probabilidade pode ficar escondida pela média da frase → o [Whisper local](../../crates/prosa-local/src/decode.rs) identifica a grafia inteira que contém o fragmento incerto. O sinal acompanha o resultado final tanto no fluxo em blocos quanto no áudio completo.
- A revisão pode mover palavras → o histórico sublinha somente as grafias que ainda aparecem uma única vez e sem alterações. Grafias repetidas no bruto, mesmo com variação de maiúsculas, não geram duas confirmações no mesmo ditado. Caixas de e-mail, códigos, URLs, números, perguntas, traduções e resultados de comandos de edição ou atalhos ficam fora do fluxo.
- Uma grafia pode já existir no dicionário → ao abrir um ditado, selecione a [palavra sublinhada](../../ui/src/components/Incertas.svelte). Escolha uma das sugestões locais ou digite a grafia correta. A mudança vale para o texto final no histórico. A transcrição bruta, a gravação e o texto já colado continuam intactos.
- Uma correção pode ser pontual → desmarque **Aprender esta correção no dicionário** para mudar apenas o histórico. Com o aprendizado permitido, a escolha registra uma observação e adiciona a palavra se necessário. A regra de substituição automática continua exigindo duas confirmações no aplicativo de origem e respeita grafias concorrentes. O termo cadastrado pode aparecer nas dicas enviadas aos provedores configurados.
- Uma escolha pode ter sido acidental → **Desfazer correção** reverte a última edição e seu aprendizado em uma operação. Se houve outra gravação no banco, a operação é recusada para proteger dados posteriores. O recibo temporário guarda posições, identificadores e contadores. Não armazena texto nem sobrevive ao reinício.

## Limites

Um fragmento alfanumérico depois da abertura é candidato ao destaque quando seu log de probabilidade fica abaixo de −1,20 (cerca de 30%). Esse limiar é experimental. A releitura da fase 1 continua com o limiar anterior de −2,53 (cerca de 8%). O sinal indica dúvida em pelo menos uma leitura local do trecho. Ele não mede a probabilidade de a palavra inteira estar errada. O leitor acompanha até 16 grafias por trecho e 32 por ditado. A [migração 7](../../crates/prosa-core/src/store.rs) guarda só índices na linha do histórico. Itens antigos e transcrições externas recebem uma lista vazia. Com a retenção desativada, os índices não vão para o banco.

A [consulta local](../../crates/prosa-core/src/store/uncertain.rs) oferece até três palavras de 2 a 40 letras entre os primeiros 3 mil termos do vocabulário do aplicativo. Considera a inicial, normaliza acentos e caixa e aceita até duas operações de edição conforme o tamanho. Não há releitura do áudio nem consulta de rede para gerar sugestões. Se nenhuma servir, é possível digitar uma palavra.

## Evidências

- Onze testes com SQLite temporário passaram. Cobrem migração da versão 6, reabertura, ordenação após revisão, offsets UTF-16, termos repetidos, filtros, retenção, atualização da busca, aprendizado desativado, preservação de grafias pessoais, falha transacional, desfazer e escrita concorrente.
- Quatro casos da revisão independente ganharam cobertura. `Hiprland e hiprland` não gera duas confirmações. O sinal de `@alice` não passa para `alice` quando ambas aparecem na frase. `.env` não vira uma palavra editável. Se a revisão transformou `Alfa Beta` em `Alfa Gama`, corrigir `Alfa` para `Beta` não reativa a marca do segundo termo. Desfazer restaura as posições anteriores.
- Os três testes do decodificador passaram. Antes do ajuste, os dois casos novos falharam com o recorte indevido de `@alice` e com a ausência de destaque em um token intermediário. Em uma cópia isolada, forçar o limiar de destaque para −8 voltou a provocar duas falhas. O teste de reaproveitamento do áudio no processamento também passou.
- O fluxo de teclado passou em Chromium e WebKit no macOS. Cobre Enter, Escape, retorno de foco, sugestão, edição manual, rejeição de endereço, edição sem aprendizado, texto bruto e desfazer após trocar de versão. A primeira tentativa de selecionar o controle oculto do texto bruto foi substituída pela interação com seu rótulo visível.
- O axe verificou 12 telas em português, inglês e espanhol, nos dois temas e em larguras de 480 e 1.040 pixels. Nenhuma infração ou rolagem lateral. Os testes da interface usaram dados simulados. Os três comandos ficaram restritos à janela principal.
- Quatro amostras públicas do [conjunto de áudio](../../crates/prosa-local/tests/audio/LEIAME.md) foram lidas no Apple M2 com Small Q8_0 em CPU, duas threads, português brasileiro, sem dicionário. As amostras 1 e 3 passaram pela leitura inteira e as demais pelo fluxo de blocos de 320 amostras. As quatro produziram texto sem marcações de dúvida.
- Em seguida, sobrepusemos a cada clipe a fala do próximo (de 4 para 1 no último caso). Entre as amostras 15.000 e 52.999, usamos 60% do primeiro sinal e 50% ou 80% do segundo, com saturação entre −1 e 1. No limiar de releitura, nenhum dos oito áudios misturados gerou marca. No limiar visual, cinco geraram candidatos. O mecanismo sinalizou “mobra”, “Uber”, “Silhas”, “Mubra”, “do” e “Brasil”. O histórico filtra “do” porque aparece duas vezes.
- A mesma amostra foi usada para escolher e verificar o limiar. Ela não mede a precisão em uso real. “Uber” estava correto e recebeu um aviso. “Silia” passou sem aviso. A interface deixa a decisão com a pessoa e não troca o texto sozinha.

## Repetir

```sh
cargo test --locked -p prosa-core --lib store::uncertain::
cargo test --locked -p prosa-local --lib low_token
npm --prefix ui run check
npm --prefix ui run build
npm --prefix ui run fluxos
LINGUA=pt npm --prefix ui run telas -- /tmp/prosa-013-pt historico-incertas
LINGUA=en npm --prefix ui run telas -- /tmp/prosa-013-en historico-incertas
LINGUA=es npm --prefix ui run telas -- /tmp/prosa-013-es historico-incertas
```
