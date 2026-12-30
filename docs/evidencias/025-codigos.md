# Códigos ditados em português na R5

A [R6](025-releitura.md) repetiu a medição com os mesmos arquivos e a releitura automática. Esta página preserva a referência anterior.

[Metas da fase 5](025-metas.md) · [Resultados e hashes](025-codigos.json) · [Referências e transcrições sintéticas](../../crates/prosa-core/tests/codigos-sinteticos.jsonl)

**O Preciso entregou 938 de 1.000 códigos no formato esperado (93,8%).**
Para atingir 99,5%, seriam necessários 995. A amostra cobre códigos
sintéticos de quatro algarismos. Datas, valores monetários e gravações
de microfone ficam fora desta medição.

| Grupo | Casos | Corretos | Duplicados | Listas | Perda de um dígito repetido | Perda só de zeros iniciais | Outros dígitos divergentes | Outro formato | Vazios |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Começam com zero | 500 | 478 | 14 | 0 | 4 | 0 | 1 | 3 | 0 |
| Começam com outro algarismo | 500 | 460 | 8 | 6 | 4 | 0 | 15 | 7 | 0 |
| Total | 1000 | 938 | 22 | 6 | 8 | 0 | 16 | 10 | 0 |

- Um código deve aparecer uma vez e na ordem certa. Aceitamos os quatro
  algarismos, os nomes individuais ou uma combinação, com espaços opcionais
  entre algarismos. A palavra “código” é opcional. Ignoramos a caixa e a
  pontuação final. Nenhum texto é corrigido antes da contagem.
  Entre os acertos, 922 traziam o código em algarismos contíguos e 16
  usavam espaços ou o nome individual de um algarismo.
- `0603` saiu duas vezes na mesma resposta. Em `0811`, o resultado foi
  `081`. Listas como “5, 6, 4, 9” preservam a sequência e estão separadas
  do formato único. Se também aceitássemos listas, seriam 944 acertos.
  Se aceitássemos ainda dois códigos separados por hífens, seriam 946.
  Classificamos a perda exclusiva de zeros iniciais antes das demais repetições.
  As classes descrevem a saída observada, sem inferir a causa.
- Testamos o [filtro de revisão](../../crates/prosa-core/tests/precisao_numerica.rs)
  com as saídas brutas registradas. Em Leve e em Completa, as 1.000
  cópias intactas passaram. O filtro recusou a troca do último algarismo
  em 998 textos e a inserção de um código nos dois sem algarismos
  (referências 8988 e 9199). O filtro só pode proteger o que foi
  reconhecido. Ele não conhece a referência do áudio. A prova usa respostas
  controladas e não chama uma IA externa nem cola em um editor.

## O que acontece ao usar Repetir

Selecionamos os 22 arquivos cujo código apareceu duas vezes apesar de ter
sido dito uma vez. Fizemos um controle para cada arquivo, concatenando o
PCM original, 160 ms de silêncio e uma segunda cópia do mesmo PCM. Nesse
controle, a transcrição correta precisa conter duas ocorrências. Lemos
os dois conjuntos com o mesmo modelo em Metal, sem dicas, usando o
[avaliador](../../crates/prosa-local/examples/avaliar.rs) com e sem
`--repetir`. Comparamos as palavras e os dígitos, ignorando caixa e
pontuação, e exigimos a quantidade exata de ocorrências.

| Ocorrências no áudio | Janela normal | Janela completa de Repetir |
| --- | ---: | ---: |
| Uma | 0/22 | 22/22 |
| Duas | 6/22 | 22/22 |

A janela completa corrigiu as 22 duplicações e manteve as repetições
intencionais nesses controles. A janela normal criou uma terceira ou
quarta ocorrência em 16 dos controles. Os [88 textos](025-repetir.json)
são de casos selecionados após observar o erro. O ensaio não estima o
ganho para outros ditados nem substitui o resultado dos 1.000 arquivos.
Na R5, mantivemos a releitura manual. Apagar repetições apenas pelo texto
poderia descartar um segundo código dito de propósito.

## Como medimos

Em 29/12/2026, no Apple M2, macOS 26.5.2, sintetizamos a palavra “Código”
seguida de quatro algarismos por extenso. Semente 42, 1.000 referências
distintas, 500 com a voz Luciana e 500 com Joana. Cada voz leu 250 com
zero inicial e 250 sem. Ritmos de 150, 165, 180 e 195 palavras por minuto.
O primeiro bloco de 500 começa com zero. As vozes leram códigos distintos.
Os resultados não isolam o efeito da voz ou da velocidade.

Cada WAV PCM mono de 16 kHz e 16 bits foi lido individualmente em português
pelo Large V3 Turbo Q8_0, sem dicas, com Metal e a janela normal. Foram
dez lotes de 100 arquivos. Conferimos os hashes de cada lote antes e depois
da leitura e a correspondência de cada saída com o manifesto final. A
geração e a transcrição ocorreram em paralelo, sem medir latência.
Os hashes agregados usam listas JSON compactas em UTF-8, na ordem
do manifesto. Os arquivos de áudio e o modelo ficam fora do pacote.

## Reprodução

Para reproduzir os resultados desta página, use o código da R5. O código atual já inclui a releitura seletiva.

No macOS, use uma pasta nova em `pasta` e o [modelo Preciso](preciso.md#reprodução)
em `modelo`. A geração escreve em arquivo e dispensa o microfone. O sistema
de síntese e a versão das vozes podem mudar os hashes. A opção
`--registros` só cria um arquivo novo e pode ser omitida.

```sh
cargo build --locked --release -p prosa-local --example avaliar
python3 -B scripts/avaliar-codigos.py "$pasta" --gerar \
  --avaliador target/release/examples/avaliar --backend metal \
  --modelo "$modelo" --registros "$pasta/saidas.jsonl"
```

Para recalcular as contagens publicadas e testar o filtro sem sintetizar
nem transcrever de novo, execute os dois comandos abaixo na raiz do projeto.

```sh
python3 -B scripts/avaliar-codigos.py teste
cargo test --locked -p prosa-core --test precisao_numerica
```
