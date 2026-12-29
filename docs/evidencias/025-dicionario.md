# 5.5 · Efeito do dicionário na transcrição

[Metas](025-metas.md) · [Corpus de 1.6](002-avaliacao.md) · [Contagens e hashes](025-dicionario.json)

**29/12/2026.** Com as dez dicas, Small e Preciso acertaram 16 dos 20
nomes e termos técnicos nas frases sintéticas originais. O objetivo de 95%
exigiria acertar 19. Os dois modelos terminaram a série com menos erros
de palavra que na leitura sem dicas. O Base introduziu termos indevidos em
quatro gravações com a lista completa.

## O que mudou ao ativar as dez dicas

Cada coluna mostra o resultado sem dicas → com todas as dicas. São 52
gravações originais, incluindo 24 humanas, e 52 cópias com ruído. Cada
conjunto tem 257 palavras. Os 12 nomes e os oito termos técnicos foram
ditados por vozes sintéticas, incluindo nomes que soam parecidos.

| Modelo e condição | Erros em 257 palavras | Nomes corretos em 12 | Termos técnicos corretos em 8 | Áudios com termo indevido |
| --- | ---: | ---: | ---: | ---: |
| Base original | 126 → 126 | 6 → 8 | 1 → 3 | 0 → 2 |
| Base com ruído | 174 → 156 | 4 → 7 | 0 → 4 | 0 → 2 |
| Small original | 69 → 61 | 10 → 11 | 2 → 5 | 0 → 0 |
| Small com ruído | 113 → 104 | 6 → 10 | 1 → 5 | 0 → 0 |
| Preciso original | 54 → 47 | 8 → 11 | 3 → 5 | 0 → 0 |
| Preciso com ruído | 92 → 81 | 5 → 8 | 3 → 4 | 0 → 0 |

Contamos um áudio como afetado quando surgiu pelo menos uma das dez
palavras que não constava na referência. Uma frase pode acertar o termo e
ter erros nas demais palavras. Os valores medem o efeito das dicas dentro
do mesmo motor. A meta de redução de erros entre versões exige outra
comparação.

## Listas menores

Também repetimos o lote com apenas os seis nomes e depois com apenas
os quatro termos técnicos. A lista foi fixada antes de cada série inteira.
Não usamos a referência para escolher a dica de cada gravação.

- O Preciso teve 51 erros com os nomes e 48 com os termos técnicos nos
  originais, frente a 47 com todos. Nas cópias com ruído, a lista técnica
  acertou cinco de oito termos dessa categoria, frente a quatro com todos.
- O Small teve 61 erros nos originais em cada uma das três listas ativas.
  Com ruído, acertou seis de oito termos técnicos com a lista específica
  e cinco com todos.
- O Base teve 137 erros nos originais com a lista de nomes e 130 com
  a técnica, frente a 126 sem dicas e 126 com todos.

As listas reduzidas não deram um ganho consistente. Mantivemos o
dicionário configurável. Não há troca automática de modelo ou de lista
com base neste ensaio.

## Contexto em português

Em 29/12/2026, repetimos o lote de 105 arquivos e acrescentamos os
[32 controles de falas curtas e ruído](025-omissoes.md#controles-independentes).
As cinco configurações extras somaram 685 leituras em Metal. O idioma
continuou fixado em português. Mantivemos a lista original. Somando originais e cópias com ruído,
ela teve menos erros de palavra do que as alternativas com introdução.

| Modelo e dicas | Erros nos originais | Erros com ruído | Termos corretos nos originais | Áudios com termo indevido nos originais |
| --- | ---: | ---: | ---: | ---: |
| Preciso, dez termos da R4 | 47 | 81 | 16/20 | 0 |
| Preciso, indicação de idioma sem lista | 51 | 87 | 12/20 | 0 |
| Preciso, lista com introdução | 47 | 88 | 16/20 | 0 |
| Preciso, idioma e lista | 45 | 87 | 15/20 | 0 |
| Small, dez termos da R4 | 61 | 104 | 16/20 | 0 |
| Small, lista com introdução | 63 | 112 | 15/20 | 1 |
| Small, idioma e lista | 62 | 109 | 14/20 | 1 |

A indicação de idioma foi `Transcrição em português do Brasil.`.
Na lista com introdução, usamos `Nomes e termos em português: ` e
os dez termos na mesma ordem, separados por vírgulas. Na última opção,
usamos a indicação de idioma, espaço e os termos separados por ponto
e vírgula e espaço. O avaliador entrega essas strings em `--palavras`.
Em todas as variações, os 17 áudios sem fala ficaram vazios.
Os 16 ditados adicionais não entram na tabela. Suas contagens estão
nos [resultados com hashes](025-contexto.json).

## Como repetir

Usamos Apple M2 com Metal e os três modelos Q8_0. Cada série teve 105 WAVs
na ordem do manifesto, incluindo um controle de silêncio que ficou vazio em
todos os casos. Foram 1.260 transcrições por passagem. A primeira série
teve as contagens conferidas por uma segunda implementação. Na repetição
pelo comando abaixo, as contagens e os hashes dos textos coincidiram nas
12 combinações de modelo e lista. A avaliação usa o
arquivo inteiro em português, sem revisão por IA, correções aprendidas ou
colagem. Os resultados não descrevem o desempenho do microfone pessoal.

Prepare os arquivos e confira os hashes de [1.6](002-avaliacao.md#reprodução).
Compile o exemplo com `cargo build --locked --release -p prosa-local --example avaliar`.
A opção `--backend metal` substitui a edição temporária do avaliador
usada no [primeiro ensaio](preciso.md#reprodução). Sem a opção, o exemplo usa CPU. Use
`casos` para a pasta que contém `casos.json`, `avaliador` para o executável
e `modelos` para a pasta dos três modelos.

```sh
python3 -B scripts/avaliar-precisao.py teste
for nome in base small large-v3-turbo; do
  python3 -B scripts/avaliar-precisao.py "$casos" --comparar-dicas "$avaliador" --backend metal \
    --modelo "$modelos/ggml-$nome-q8_0.bin"
done
```

O [roteiro](../../scripts/avaliar-precisao.py) confere os WAVs antes de
cada lista, exige uma saída por arquivo na ordem correta e informa o
SHA-256 dos textos em UTF-8, cada um seguido de LF. O resultado agregado
não inclui as transcrições. O vocabulário de avaliação é o mesmo para
as quatro listas, inclusive a lista vazia.
