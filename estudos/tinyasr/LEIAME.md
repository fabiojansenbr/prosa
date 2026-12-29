# tinyasr no Prosa: diagnóstico

Estudo de 29/12/2026 sobre a biblioteca [tinyasr](https://github.com/dkaraush/tinyasr), feito na branch `estudo/tinyasr` a partir de `release/0.4.0` (`10e8922`). Nada do aplicativo muda aqui: tudo fica nesta pasta, fora do workspace do Cargo.

## Resposta curta

**Vale a pena, como segundo motor local, e não no lugar do Whisper.** O ganho é real em dois pontos e não existe em um terceiro.

1. **Assistente: ganho claro.** O texto aparece 0,9 s depois que a pessoa começa a falar, contra 1,9 s hoje, e se atualiza cerca de 115 vezes por minuto, contra 20. As frases saem inteiras e pontuadas, em vez de cortadas pela janela de 8 s. No áudio contínuo ele errou 8,3% das palavras, contra 11,4% do Whisper small no mesmo caminho. Só o turbo errou menos (5,5%).
2. **Computador sem placa de vídeo: ganho claro.** Com um modelo de 32 MB ele erra menos que o small, que é o modelo que o Prosa indica para esse caso (6,9% contra 7,9% em português), gastando um vigésimo do processador. Contra o base, indicado para computador antigo, erra a metade (14,1%).
3. **Ditado com placa de vídeo: não adianta.** O turbo erra 4,2% em português contra 6,9%, e o atraso do fim da fala ao texto já é baixo nos dois (340 ms e 173 ms). Trocar pioraria o texto sem ganho perceptível.

Há três problemas que impedem adotar agora como motor principal:

- **O dicionário não funciona nele.** O reforço de termos do tinyasr não mudou nenhuma das 28 frases do teste. Com o Whisper, os termos técnicos certos sobem de 2–3 para 5 em 8.
- **Não há confiança por palavra na API**, então a revisão de palavras incertas (spec 013) ficaria sem dados.
- **O projeto tem sete semanas**, um mantenedor, nenhuma versão marcada, e a única versão no crates.io ainda é GPL-3.0. A licença Apache-2.0 entrou no GitHub no dia deste estudo.

![Quatro medidas: erro por palavra, primeiro texto ao vivo, processador e tamanho do modelo](resultados/grafico.svg)

## Recomendação

1. **Fazer um piloto só no Assistente**, atrás de uma opção experimental ("Legendas instantâneas"), com o tinyasr gerando o texto ao vivo. A releitura com o Whisper, que já existe, continua disponível para quem quer o melhor texto ao final.
2. **Depois do piloto, oferecer como modelo "Leve" para máquina sem placa**, ao lado do base e do small, marcado como experimental enquanto o dicionário não funcionar.
3. **Não mexer no ditado de quem usa o turbo.**
4. **Antes de publicar**: fixar o commit `c2e03f2` (Apache-2.0) ou esperar uma versão no crates.io com a licença nova, e fixar a revisão dos modelos no Hugging Face com soma SHA-256, como o Prosa já faz com os do Whisper.

## O que é o tinyasr

| | |
| --- | --- |
| Código | Rust (edição 2024), sem nenhuma dependência, 32 mil linhas. Motor próprio de inferência com rotinas para ARM (NEON, dotprod, i8mm), x86-64 (AVX, AVX2, AVX-VNNI, AVX-512 VNNI) e WebAssembly. Só processador. |
| Modelos | Zipformer (transdutor) em 4 bits. O pacote `en-es-it-pt.tzf.gz` tem 32,2 MB e cobre os três idiomas do Prosa. Há mais 37 pacotes para outros idiomas. |
| Extras | Silero VAD (1,9 MB), detecção de idioma `tinylid` (3,9 MB), quebra em parágrafos `tinypar` (0,7 MB). |
| Saída | Texto com pontuação e maiúsculas, horário de início e fim por palavra, texto provisório e definitivo, sinal de fim de turno. |
| Modos | `Session`: áudio ao vivo, com texto a cada 0,32 s e releitura da frase aberta. `Transcription`: gravação inteira. |
| Licença | Apache-2.0 no GitHub desde 29/12/2026 (`ded454f`), código e modelos. O `0.1.0` do crates.io, de 16/12, é GPL-3.0-or-later. Modelos treinados no YODAS v3 (CC BY 3.0, áudio do YouTube). Silero VAD é MIT. |
| Projeto | Criado em 09/11/2026. 94 commits, 90 do mesmo autor (da equipe do Telegram; os modelos ficam em `TelegramMessenger/TinyASR`). 4.988 estrelas, 35 pendências abertas, nenhuma tag. O formato do modelo está na versão 10. |

## Como foi medido

- **Máquina**: Apple M2 (4 núcleos rápidos e 4 econômicos), 24 GB, macOS 26.5.2, Rust 1.95.0.
- **Whisper**: o `prosa-local` desta branch (whisper.cpp 1.9.6 com as mudanças do Prosa), modelos `base-q8_0`, `small-q8_0` e `large-v3-turbo-q8_0` do catálogo, conferidos pela soma. Na placa (Metal), salvo onde diz "processador".
- **tinyasr**: commit `c2e03f2`, pacote `en-es-it-pt` (SHA-256 `7f2dcfcf…8b2e20` no `.gz`), uma thread e feixe 4, salvo onde diz outra coisa.
- **Mesmo áudio e mesma régua para todos.** A [bancada](bancada/src/main.rs) chama os dois motores no mesmo processo. O Whisper passa pelas funções que o app usa: `Engine::transcribe`, `Engine::start_stream` e a janela `prosa_local::window::Window` do Assistente.
- **Erro por palavra**: distância de edição em palavras sobre as palavras da referência, depois de minúsculas e de tirar pontuação, com acentos. O intervalo é de 95%, por reamostragem das falas.

| Conjunto | O que é |
| --- | --- |
| Português | As 919 falas de teste do [FLEURS](https://huggingface.co/datasets/google/fleurs) `pt_br` (CC BY 4.0), 3,2 h |
| Inglês e espanhol | 300 falas sorteadas de `en_us` e de `es_419` |
| Ruído | 200 das falas em português com ruído gaussiano a 15 dB |
| Vozes do projeto | As 20 gravações do Common Voice de [`amostras-precisao.py`](../../scripts/amostras-precisao.py) e as 4 de `crates/prosa-local/tests/audio`, com sotaques do Brasil e de Portugal |
| Contínuo | 29 falas em português emendadas com pausas de 0,3 a 3 s, 6 min, falado ao motor em tempo real |
| Ditado | 40 falas em português de até 9 s, cada uma falada em tempo real |
| Dicionário | As 14 frases de nomes e termos técnicos de [`avaliar-precisao.py`](../../scripts/avaliar-precisao.py), nas vozes Luciana e Joana do macOS |
| Sem fala | 30 s de silêncio, de ruído branco e dos sons de aviso do macOS |

O inglês do FLEURS tem 229 das 300 falas gravadas perto de −60 dBFS, nível em que o Prosa ouve silêncio. Elas foram amplificadas para −25 dBFS no original em ponto flutuante. Português e espanhol não precisaram.

Os números completos estão em [resultados/tabelas.md](resultados/tabelas.md) e [resultados/resumo.json](resultados/resumo.json).

## Resultados

### 1. Precisão

Erro por palavra em %, arquivo inteiro. Menos é melhor.

| Conjunto | tinyasr | Whisper base | Whisper small | Whisper turbo |
| --- | ---: | ---: | ---: | ---: |
| Português, 919 falas | **6,9** [6,4 a 7,6] | 14,1 | 7,9 | **4,2** [3,8 a 4,7] |
| Português com ruído, 200 | 8,8 | 20,7 | 10,7 | 4,7 |
| Espanhol, 300 | 6,0 | 12,2 | 6,6 | 3,8 |
| Inglês, 300 | 9,5 | 9,9 | 6,8 | 5,4 |
| Vozes do projeto, 24 falas | 14,5 [7,0 a 23,2] | 40,0 | 25,5 | 18,2 [8,3 a 29,4] |

- **Português e espanhol**: o tinyasr fica um pouco à frente do small (1,0 ponto em português, intervalo de 0,6 a 1,4) e muito à frente do base. O turbo ganha por 2,7 pontos em português e 2,2 em espanhol.
- **Inglês**: é o idioma fraco dele. Empata com o base e perde 2,7 pontos para o small.
- **Ruído**: aguenta melhor que o small (sobe 1,9 ponto; o small sobe 2,8) e muito melhor que o base.
- **Vozes do projeto**: ficou à frente até do turbo, mas com 165 palavras o intervalo é largo demais para afirmar. O benchmark do autor mostra o mesmo sentido no Common Voice em português (9,1% contra 13,6% do turbo, 400 falas).
- **Confere com o que o autor publica**: ele anuncia 6,5% em português no FLEURS (400 falas); aqui deu 6,9% em 919.
- **Números**: os dois escrevem algarismos quando a referência tem algarismos (184 de 187 falas no tinyasr, 186 no turbo). Em inglês o tinyasr escreve por extenso com mais frequência (43 de 63).
- **Feixe**: com feixe 1 o erro em português sobe de 6,9% para 7,2%, e a velocidade vai de 71 para 78 vezes o tempo real. Não compensa.

### 2. Custo: processador, memória e tamanho

Só processador, 60 falas em português (12,5 min de áudio).

| Motor | Vezes o tempo real | Processador por segundo de áudio | Pico de memória | Arquivo |
| --- | ---: | ---: | ---: | ---: |
| tinyasr, 1 thread | 70 | 1,4% de um núcleo | 222 MB | 32 MB |
| tinyasr, 4 threads | 150 | 2,3% | 260 MB | 32 MB |
| Whisper base | 45 | 8,0% | 388 MB | 82 MB |
| Whisper small | 14 | 26,6% | 745 MB | 264 MB |
| Whisper turbo | 4 | 93,5% | 1.468 MB | 874 MB |

- Sem placa, o tinyasr é 5 vezes mais rápido que o small e 17 vezes mais rápido que o turbo. O texto é idêntico com 1 ou 4 threads.
- Na placa do M2 o Whisper fez 57 (base), 26 (small) e 12 (turbo) vezes o tempo real, com 283 MB, 572 MB e 1.186 MB. O tinyasr em um núcleo é mais rápido que os três.
- **Memória**: o autor anuncia cerca de 120 MiB. Aqui o processo ficou entre 180 e 230 MB em uso normal, com picos de 350 MB ao vivo com feixe 4.
- **Abrir o modelo** levou de 0,1 a 0,4 s. O Whisper levou de 0,2 s (base, já em cache) a 7,5 s (small na primeira abertura na placa).

### 3. Ao vivo, pelo caminho do Assistente

Seis minutos de áudio contínuo com 29 falas, entregues em tempo real. O Whisper usa a janela do Assistente como o app: corte nas pausas e prévia a cada 2 s. Atrasos em segundos: mediana / percentil 90 / pior.

| Motor | Do começo da fala ao primeiro texto | Dentro de 3 s | Do fim da fala à fala inteira na tela | Do fim da fala ao texto definitivo | Atualizações por minuto | Processador | Pico de memória | Erro por palavra |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| tinyasr | 0,9 / 1,2 / 2,3 | 29/29 | 0,1 / 0,8 / 0,9 | 0,7 / 0,9 / 3,3 | 115 | 30% | 350 MB | 8,3% |
| tinyasr, modo econômico | 0,9 / 1,1 / 2,0 | 29/29 | 0,4 / 0,8 / 0,8 | 0,8 / 0,9 / 3,3 | 73 | 18% | 253 MB | 8,4% |
| Whisper base, placa | 1,9 / 2,1 / 3,9 | 28/29 | 0,5 / 1,2 / 1,3 | 0,8 / 1,3 / 1,4 | 20 | 4% | 248 MB | 20,5% |
| Whisper small, placa | 1,9 / 2,2 / 3,8 | 28/29 | 0,6 / 1,3 / 1,4 | 0,9 / 1,4 / 1,4 | 20 | 5% | 544 MB | 11,4% |
| Whisper small, processador | 2,0 / 2,3 / 3,9 | 28/29 | 0,6 / 1,4 / 1,4 | 1,0 / 1,4 / 1,5 | 20 | 50% | 579 MB | 11,7% |
| Whisper small, prévia de 0,9 s | 0,9 / 1,1 / 2,7 | 29/29 | 0,2 / 0,5 / 0,5 | 0,9 / 1,3 / 1,4 | 47 | 8% | 549 MB | 11,4% |
| Whisper turbo, placa | 2,1 / 2,3 / 4,0 | 28/29 | 0,7 / 1,3 / 1,5 | 1,1 / 1,5 / 1,6 | 21 | 4% | 1.157 MB | 5,5% |
| Whisper small, janela de reunião (12 s) | 1,9 / 2,2 / 3,8 | 28/29 | 0,9 / 1,1 / 1,3 | 1,1 / 1,4 / 1,7 | 20 | 4% | 553 MB | 9,4% |
| Whisper turbo, janela de reunião (12 s) | 2,1 / 10,4 / 12,8 | 21/29 | 1,2 / 2,1 / 2,3 | 1,5 / 2,3 / 2,4 | 15 | 3% | 1.175 MB | 5,5% |

"Processador" é a porcentagem de um núcleo e não conta o trabalho da placa de vídeo.

- **O texto chega mais cedo e anda junto com a fala.** O primeiro texto sai em 0,9 s contra 1,9 s, e a frase inteira está na tela 0,1 s depois de terminar, contra 0,6 s. A meta do piloto (primeira parcial em até 3 s em 95% dos casos) fecha em 29 de 29; o caminho atual fecha em 28 de 29.
- **A prévia rápida do Whisper encosta no atraso, não no texto.** Com a prévia de 0,9 s (a que o app liga com tradução local), o primeiro texto do small também sai em 0,9 s. Mas ele continua relendo o trecho aberto do começo a cada prévia e continua cortando frases.
- **O ganho de texto vem dos cortes.** O Whisper entregou 51 trechos definitivos para 29 falas, alguns no meio da frase ("…com o objetivo questionar." / "alertar e explicar…"). O tinyasr entregou 37, que são frases. Nas mesmas 29 falas em arquivo inteiro o small erra 8,8% e o tinyasr 7,8%; ao vivo o small vai a 11,4% e o tinyasr a 8,3%. O caminho ao vivo custa 2,6 pontos ao small e 0,5 ao tinyasr.
- **O turbo continua com o melhor texto** (5,5%), com 1,2 GB e a placa ocupada.
- **A janela de reunião ajuda o small e atrapalha o turbo.** Com a janela de 12 s o small corta menos (30 trechos em vez de 51) e cai de 11,4% para 9,4%, ainda acima do tinyasr. No turbo, 11 das 120 leituras passaram de 1,4 s, e a regra do app desliga a prévia quando isso acontece: só 21 das 29 falas tiveram texto em até 3 s, com esperas de até 12,8 s.
- **Custo**: 30% de um núcleo, ou 18% no modo econômico com o mesmo erro e texto atualizando 73 vezes por minuto. O small sem placa gasta 50% de um núcleo para um texto pior.
- **A placa fica livre.** Com o tinyasr no processador, o modelo de texto local (Ollama) não divide a placa nem a memória dela com a transcrição.
- **Texto definitivo mais lento em alguns casos**: 6 das 37 frases levaram de 2 a 3,8 s depois da última palavra para virar definitivas, porque ele espera ouvir o começo da frase seguinte antes de fechar a anterior. O texto provisório já estava na tela.

### 4. Ditado

Quarenta falas curtas faladas em tempo real, pelo fluxo de ditado (`start_stream` no Whisper, `Session` no tinyasr).

| Motor | Do fim da fala ao texto, mediana | Percentil 95 | Pior | Primeiro texto na tela | Processador durante a fala | Erro por palavra |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| tinyasr | 173 ms | 337 ms | 347 ms | 1,13 s | 31% | 5,4% |
| Whisper base, placa | 78 ms | 140 ms | 147 ms | 1,47 s | 10% | 14,0% |
| Whisper small, placa | 138 ms | 232 ms | 247 ms | 1,52 s | 12% | 7,6% |
| Whisper small, processador | 245 ms | 372 ms | 380 ms | 1,81 s | 171% | 7,8% |
| Whisper turbo, placa | 340 ms | 418 ms | 775 ms | 1,65 s | 8% | 2,5% |

- Todos entregam o texto em menos de meio segundo na mediana. A diferença de atraso não se percebe.
- Com placa, o turbo erra menos da metade (2,5% contra 5,4%). É o motivo para não trocar.
- Sem placa, o tinyasr erra menos que o small (5,4% contra 7,8%) com um quinto do processador.

### 5. Dicionário

Vinte e oito falas sintéticas, com os dez termos no dicionário em todas.

| Motor | Nomes certos | Termos técnicos certos | Falas com termo que ninguém disse |
| --- | ---: | ---: | ---: |
| tinyasr sem dicionário | 8/12 | 2/8 | 0 |
| tinyasr com dicionário, reforço padrão (1,3) | 8/12 | 2/8 | 0 |
| tinyasr com dicionário, reforço 3 | 8/12 | 2/8 | 0 |
| tinyasr com dicionário, reforço 6 | 6/12 | 2/8 | 3 |
| Whisper small sem / com dicionário | 10/12 → 11/12 | 2/8 → 5/8 | 0 |
| Whisper turbo sem / com dicionário | 8/12 → 11/12 | 3/8 → 5/8 | 0 |

- O reforço de termos do tinyasr (`set_context_phrases`) **não mudou nenhuma frase** no padrão nem com reforço 3. Com reforço 6 piorou: trocou "Mariana" por "Marina" duas vezes e escreveu "Marina o do quê?" onde a fala era "Reinicie o Docker".
- Ele escreveu "Doker", "Post GriSQL" e "Sarah". O Whisper com dicionário acertou "Docker", "PostgreSQL" e "Sara".
- A voz é sintética e o teste é pequeno, mas o sentido é claro: **o dicionário do Prosa hoje depende do Whisper.** As grafias confirmadas por aplicativo (`text/spelling.rs`) continuam valendo, porque agem sobre o texto depois da transcrição.

### 6. Idioma

O tinyasr reconhece em um idioma por sessão e recusa uma lista. Para escolher, roda-se antes o `tinylid`. Entre português, inglês e espanhol:

| Áudio ouvido | Português | Inglês | Espanhol | Tempo |
| --- | ---: | ---: | ---: | ---: |
| 3 s | 876/919 (95,3%) | 299/300 | 289/300 | 12 ms |
| 5 s | 912/919 (99,2%) | 300/300 | 300/300 | 22 ms |
| 10 s | 918/919 | 300/300 | 300/300 | 48 ms |

Com 5 s de fala a escolha é confiável e custa 22 ms. Num ditado de 2 s com mais de um idioma configurado, 1 em 20 cairia no idioma errado. Quem fixa um idioma não tem esse problema.

### 7. Áudio sem fala

Trinta segundos de silêncio, de ruído branco a −30 dBFS e dos 14 sons de aviso do macOS, pelo caminho ao vivo. **Nenhum dos quatro motores escreveu uma palavra**, nem provisória. O tinyasr gasta 5% de um núcleo em silêncio e 9% com os avisos, porque a passagem ao vivo roda sobre todo o áudio. O Whisper do Prosa gasta 1 a 3%.

### 8. Sessão longa e duas pistas

O mesmo áudio de 6 minutos passou dez vezes seguidas pela sessão ao vivo do tinyasr, sem pausa entre as voltas: 61 minutos de fala.

| Rodada | Sessões ao mesmo tempo | Memória ao fim de cada volta, MB | Pico | Palavras por volta | Velocidade por sessão |
| --- | ---: | --- | ---: | ---: | ---: |
| Uma pista | 1 | 155 254 219 175 125 179 182 143 167 159 | 352 MB | 596 a 602 | 3,7 vezes o tempo real |
| Duas pistas, um modelo carregado | 2 | 193 171 152 161 167 153 155 143 157 165 | 478 MB | 596 a 602 | 2,6 vezes o tempo real |

- **A memória não cresce** em uma hora de sessão. Ela oscila entre 125 e 254 MB e volta.
- **O texto se repete** de uma volta para a outra: 596 a 602 palavras em cada uma, e 5.991 e 5.990 palavras nas duas pistas.
- **Duas pistas cabem em um modelo.** O microfone e o som do sistema podem ter uma sessão cada, sobre o mesmo modelo carregado, com pico de 478 MB e folga de 2,6 vezes sobre o tempo real em cada uma. O Whisper do Prosa lê as duas pistas em fila, com um motor só.
- Não medido: sessão de várias horas e uso junto com o modelo de texto local.

### 9. Plataformas

- Compila sem ajustes para `x86_64-apple-darwin`, `x86_64-pc-windows-msvc` e `x86_64-pc-windows-gnu`, além do `aarch64-apple-darwin` do ensaio. Não usa CMake nem compilador de C.
- O binário para Intel, rodando sob Rosetta, devolveu o mesmo texto do Apple Silicon em 30 falas. A velocidade sob Rosetta (11 vezes o tempo real) não vale como medida de um Intel de verdade.
- Um programa mínimo com a biblioteca inteira tem 1,0 MB. O acréscimo ao Prosa fica abaixo disso.
- **Não medido**: Linux e Windows em máquina real, e processadores x86 sem AVX2. O autor anuncia de 80 a 120 vezes o tempo real em x86-64.

## O que o Prosa ganha e o que perde

| Recurso | Com o Whisper, hoje | Com o tinyasr |
| --- | --- | --- |
| Texto ao vivo | Prévia a cada 2 s, relendo o trecho aberto | A cada 0,32 s, com texto provisório e definitivo separados |
| Fim de frase | Corte por pausa e por limite de 8 ou 12 s | Frase inteira; o modelo diz quando a pessoa terminou |
| Horário | Por trecho | Por palavra |
| Sistema e microfone juntos | Uma fila para um motor | Duas sessões em paralelo sobre o mesmo modelo |
| Placa de vídeo | Necessária para o turbo | Não usa; fica para o modelo de texto |
| Download | 82 a 874 MB | 32 MB, mais 2 MB do VAD e 4 MB do detector de idioma |
| Melhor texto possível | Turbo: 4,2% em português | 6,9% |
| Dicionário | Funciona | Não funcionou |
| Palavras incertas (spec 013) | Probabilidade por token | A API pública não expõe confiança |
| Vários idiomas | Lista limita a escolha | Um por sessão; `tinylid` escolhe antes |
| Áudio sem fala | Não escreve | Não escreve |
| Outros idiomas | Cerca de 100 no mesmo modelo | 75, em 38 pacotes separados |

## Como entraria no código

O caminho mais curto é o Assistente, e só ele.

1. **Motor**: um módulo novo em `prosa-local` (ou uma crate `prosa-tiny`) que abre o modelo e devolve sessões. A [bancada](bancada/src/main.rs) já tem essa cola em `Tiny::open`, `Tiny::session` e nos modos `aovivo` e `longo`.
2. **Assistente**: em [`assistant/transcribe.rs`](../../crates/prosa/src/assistant/transcribe.rs), `drain` mantém hoje duas `Window` e chama `read` por trecho. Com o tinyasr, cada pista teria uma `Session`: `Event::Partial` vai para `preview_caption` e `Event::Commit` vira uma linha em `content.lines`, com o horário da primeira palavra. O filtro de eco, as vozes, a detecção de pergunta e a tradução continuam recebendo o mesmo texto.
3. **Releitura**: `refine` continua com o Whisper. Quem tem placa fica com legenda instantânea ao vivo e o texto do turbo no fim.
4. **Catálogo e download**: uma entrada nova em [`model.rs`](../../crates/prosa-local/src/model.rs) com a URL do Hugging Face em revisão fixa (`0b8ad96` na data do estudo) e a soma SHA-256. Os arquivos vêm em `.gz`; o `flate2` já está no `Cargo.lock` do Prosa.
5. **Idioma**: com um idioma fixo, nada a fazer. Com vários, rodar o `tinylid` nos primeiros 5 s e abrir a sessão no idioma escolhido.
6. **Licenças**: incluir Apache-2.0 do tinyasr, MIT do Silero VAD e a atribuição do YODAS em `LICENCAS-DE-TERCEIROS.txt` (`scripts/licencas`).
7. **Interface**: `Speech::apply` hoje exige um modelo Whisper instalado; precisa aceitar o motor novo. Textos em português, inglês e espanhol.

O que fica de fora do piloto: dicionário, palavras incertas e o ditado.

## Riscos

- **Dependência jovem.** Sete semanas, um mantenedor, formato do modelo na versão 10 e uma mudança incompatível de API em 23/12. Fixar o commit e os arquivos de modelo, e tratar atualização como trabalho, como já se faz com o `whisper.cpp` em `vendor/`.
- **Licença.** Usar só o commit Apache-2.0 ou posterior. A versão GPL do crates.io não serve para o Prosa, que é MIT.
- **Origem dos dados de treino.** YODAS é áudio do YouTube sob Creative Commons, com atribuição por fonte. Os modelos são distribuídos como Apache-2.0 pelo autor.
- **Sem medida em x86 real nem em Linux e Windows.** É onde está a maior parte das máquinas sem placa. Precisa de um ensaio antes de prometer o ganho do item 2.
- **Processador durante a escuta.** 18 a 30% de um núcleo, contínuo, em reuniões longas, e 5% em silêncio. Num notebook isso pesa na bateria mais que o Whisper na placa.
- **Inglês mais fraco** que o small. Quem usa o Assistente em reuniões em inglês perde texto em relação ao small.

## Limites deste estudo

- Uma máquina só, Apple Silicon.
- Fala lida (FLEURS) e voz sintética no dicionário. Não há conversa espontânea, sobreposição de vozes nem jargão misturado de reunião real.
- O áudio contínuo emenda gravações de pessoas e microfones diferentes, com ruído baixo nas pausas.
- O atraso ao vivo é medido pelo horário em que o texto ficaria disponível, sem a interface.
- A etapa de precisão rodou enquanto eu preparava outras medidas; a velocidade na placa pode estar subestimada em alguns por cento. As tabelas de processador, ditado e ao vivo rodaram com a máquina parada.

## Como reproduzir

Precisa de Rust, Python 3.10 ou posterior, CMake, ffmpeg e, para a etapa `termos`, das vozes do macOS. Cerca de 4 GB em uma pasta temporária e três horas, a maior parte em tempo real.

```sh
T=$(mktemp -d)                       # áudios, modelos e resultados ficam fora do repositório
# 1. FLEURS: test.tsv e audio/test.tar.gz de pt_br, en_us e es_419, extraídos em $T/fleurs/<idioma>/
# 2. Modelos Whisper do catálogo do Prosa em $T/modelos/
# 3. tinyasr: models/en-es-it-pt.tzf.gz, silero_vad.onnx.gz e tinylid.bin.gz, sem o .gz, em $T/tiny/
python3 estudos/tinyasr/scripts/preparar.py "$T/fleurs" "$T/audios"
(mkdir "$T/cv" && cd "$T/cv" && python3 "$OLDPWD/scripts/amostras-precisao.py")
python3 estudos/tinyasr/scripts/preparar.py --vozes "$T/cv" "$T/audios"
python3 estudos/tinyasr/scripts/termos.py "$T/audios"
python3 estudos/tinyasr/scripts/sem-fala.py "$T/audios"
export AUDIOS="$T/audios" MODELOS="$T/modelos" TINY="$T/tiny" SAIDA="$T/resultados"
for etapa in precisao vozes termos idioma cpu ditado aovivo semfala longo; do
    sh estudos/tinyasr/scripts/rodar.sh "$etapa"
done
python3 estudos/tinyasr/scripts/pontuar.py "$T/audios" "$T/resultados" resumo.json > tabelas.md
python3 estudos/tinyasr/scripts/grafico.py resumo.json grafico.svg
```

| Arquivo | Para quê |
| --- | --- |
| [bancada/](bancada/) | Programa que fala o mesmo áudio aos dois motores e mede |
| [scripts/preparar.py](scripts/preparar.py) | Monta os conjuntos a partir do FLEURS |
| [scripts/termos.py](scripts/termos.py), [scripts/sem-fala.py](scripts/sem-fala.py) | Falas sintéticas do dicionário e áudios sem fala |
| [scripts/rodar.sh](scripts/rodar.sh) | Roda cada etapa |
| [scripts/pontuar.py](scripts/pontuar.py), [scripts/grafico.py](scripts/grafico.py) | Tabelas, resumo e gráfico |
| [resultados/](resultados/) | Tabelas completas, resumo em JSON, gráfico e, em `rodadas.tar.gz`, as transcrições de cada rodada |
