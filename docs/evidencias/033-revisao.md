# R15 · Códigos, porcentagens e medição do ditado no Mac

[Plano](../PRD-evolucao-do-prosa.md) · [Precisão](../../specs/001-precisao.md) · [Metas do piloto](025-metas.md)

Em 29/12/2026, o ensaio local usou um Apple M2 com macOS 26.5.2, o modelo Small Q8_0 e arquivos de teste existentes. Os seis itens adiados continuam abertos. O ensaio dispensa o Omarchy, o microfone e o perfil pessoal.

## O que chega ao campo de texto

O [filtro](../../crates/prosa-core/src/text/protection.rs) compara os dados reconhecidos com a revisão. Quando detecta uma mudança indevida, o [fluxo do ditado](../../crates/prosa/src/pipeline.rs) retorna ao texto original e marca o resultado como literal. Esse caminho ocorre quando a configuração permite enviar o ditado à revisão. O limite de palavras para entregar sem IA continua valendo.

| Entrada | Resposta da revisão | O que o Prosa faz |
| --- | --- | --- |
| código zero sete | Código 07. | Aceita na completa. Preserva a fala na leve. |
| código zero 7 | Código 7. | Recusa a perda do zero nas duas modalidades. |
| código 7 dos pedidos | código 72 dos pedidos | Recusa a junção com a preposição. |
| código 7. Um exemplo | código 71. Um exemplo | Respeita o fim de frase. |
| taxa de 10 % | Taxa de 10%. | Aceita o ajuste de espaço. |
| 10 % e 10 | 10 e 10 % | Recusa a transferência entre valores iguais. |
| sete reais | R$ 7,99 | Recusa os centavos acrescentados. |
| sala dois | Sala 2 e 999. | Recusa o número extra. |

A identificação de pares exige um rótulo como “código”, “PIN”, “code” ou “clave”. Quando “dos” é ambíguo, a revisão mantém a sequência. “Clave dos cinco” admite “25”. A verificação de um único valor por extenso cobre de zero a dez e limita os centavos quando a resposta traz símbolo monetário. Quantidades compostas, trocas de unidade e todas as interpretações de horários ainda precisam de validação própria. O filtro não recupera dígitos que faltaram na transcrição.

### Como reproduzir

Na R14, os quatro novos testes de pares e porcentagens falharam, enquanto os dois controles anteriores passaram. O teste de integração também detectou que a resposta correta “10%” era descartada. A revisão independente identificou as ambiguidades em “dos”, “7. Um”, “1, 2 %” e “dez %”. Cada uma ganhou uma regressão.

O [teste de códigos](../../crates/prosa-core/tests/precisao_numerica.rs) cobre os 100 pares de 00 a 99 em três idiomas, com duas palavras ou com algarismo em uma das posições. São 900 entradas de texto. Cada uma verifica a formatação e uma troca em cada posição nos dois níveis de revisão. Esses exemplos são sintéticos e ficam separados das medições de voz.

```sh
cargo test --locked --offline -p prosa-core --test precisao_numerica
cargo test --locked --offline -p prosa-core --lib text::protection
cargo test --locked --offline -p prosa reviewed_codes_and_percentages
```

## Custo do motor local

O [decodificador](../../crates/prosa-local/src/decode.rs) calcula a soma de normalização uma vez por linha de pontuações. A escolha do próximo token e a decisão de encerrar a fala reaproveitam o valor. A máscara continua limitando só a escolha. Três testes comparam os bits das probabilidades, inclusive em empates, máscaras, limites de encerramento e uma linha de 51.865 posições.

[Resultados brutos e hashes](033-motor.json). Compilamos o exemplo `avaliar` em modo de produção em cada revisão e guardamos os dois executáveis. Com Metal e sem dicas, comparamos os mesmos 105 arquivos do [lote anterior](025-dicionario.json), conferindo SHA-256, ordem e dispositivo. Os textos coincidiram nos 52 originais, nas 52 cópias com ruído e no silêncio. Duas falas originais e seis com ruído ficaram vazias nas duas versões. A igualdade indica preservação do comportamento, inclusive de erros anteriores.

Com as dez dicas do dicionário, rodamos o mesmo lote tanto no ditado quanto em **Repetir**. No total foram 630 transcrições e 315 pares com texto idêntico entre R14 e R15. O silêncio ficou vazio nas seis leituras. São 105 áudios distintos, reutilizados em três condições. O avaliador chamou o motor diretamente com `--backend metal`, depois acrescentou `--palavras` com a lista `todos` e, na terceira condição, `--repetir` antes de `--palavras`.

O caminho **Repetir** continua sujeito a trocas de termos nas duas versões. Com as dicas, “Marina” apareceu em duas amostras de “Mariana” e “GitHub” em uma de “Docker” com ruído. O ditado comum com as mesmas dicas não teve inserções indevidas no lote. Os resultados mantêm a releitura sob controle do usuário.

Em CPU, o [medidor](../../scripts/medir-cpu.py) repetiu cinco vezes os quatro áudios públicos em um WAV de 101,4 s. Cada processo carrega e aquece o modelo. Com as threads automáticas, as oito saídas tiveram o mesmo texto. A segunda rodada inverteu a ordem dos executáveis. A primeira coincidiu com o fim de outras compilações.

| Ordem | R14 em s de CPU/min | R15 em s de CPU/min |
| --- | ---: | ---: |
| R14, R15, R15, R14 | 29,35 | 28,98 |
| R15, R14, R14, R15 | 27,76 | 27,81 |
| Média das duas rodadas | 28,55 | 28,39 |

A redução média foi de 0,56%. O sentido da diferença mudou entre rodadas. A medição não demonstra ganho sustentado. A meta de 20% continua aberta e usa a versão 0.3.1 publicada como referência.

```sh
cargo build --release --locked --offline -p prosa-local --example avaliar
python3 -B scripts/medir-cpu.py --antes "$R14" --depois "$R15" --modelo "$PROSA_TEST_MODEL"
python3 -B scripts/medir-cpu.py --antes "$R15" --depois "$R14" --modelo "$PROSA_TEST_MODEL"
```

## Grafia exata

O [avaliador](../../scripts/avaliar-precisao.py) passa a mostrar também a grafia literal de cada termo. Confere maiúsculas, acentos e limites, aceita pontuação ao redor e normaliza caracteres Unicode equivalentes em NFC. A contagem anterior continua disponível. Com as dez dicas, o Small acertou literalmente 15 de 20 termos nos originais e 13 de 20 com ruído. Duas ocorrências de “postgreSQL” e uma de “eco-marina” explicam a diferença em relação à contagem anterior.

O [ensaio de grafia](../../scripts/avaliar-grafia.py) confere o manifesto, os arquivos de áudio, os textos e os indicadores anteriores. Reprocessamos 1.260 transcrições arquivadas de três modelos com quatro listas de dicas. As repetições produziram o mesmo [relatório](033-grafia.json). A métrica mede os textos brutos, antes de qualquer revisão.

```sh
python3 -B scripts/avaliar-precisao.py teste
python3 -B scripts/avaliar-grafia.py teste
python3 -B scripts/avaliar-grafia.py "$MANIFESTO_025" "$PASTA_JSONL_025"
```

O último comando requer o manifesto e as doze saídas originais do ensaio 025. A pasta usa os prefixos `metal-base-`, `metal-small-` e `dicas-preciso-` e os sufixos `sem.jsonl`, `todos.jsonl`, `nomes.jsonl` e `tecnicos.jsonl`. O pacote inclui os resultados agregados. Os testes automáticos usam exemplos internos.

## Checklist da entrega local

- [x] Definir exemplos de revisão aceita, rejeitada e ambígua.
- [x] Verificar as falhas na referência e repetir os controles de regressão após a correção. Os sete testes numéricos passaram, inclusive os 900 casos novos e as duas séries arquivadas de mil códigos.
- [x] Conferir o escopo de armazenamento. Esta revisão não altera o formato dos dados. Os ensaios de instalação usam três arquivos de perfil temporários.
- [x] Compilar os dois pacotes do Mac e conferir testes e verificações estáticas. A suíte Rust passou com 547 aprovações e 39 casos ignorados por padrão. Desses 39, foram executados 18 em separado, todos aprovados. Entre os demais há ensaios de rede, serviços externos, hardware, volume e duração longa. A interface teve 63 aprovações e um teste de temas do Omarchy omitido. Passaram 23 testes Python, Clippy, formatação, Svelte, licenças e conferência de links locais.
- [x] Comparar ditado, dicionário e releitura com áudios conhecidos. Os 15 testes extras com Small em CPU passaram, incluindo cancelamento, silêncio, falhas simuladas e recuperação. As medições não incluem o tempo até a colagem.
- [x] Tratar os achados independentes sobre a preposição “dos”, fronteiras de frases e porcentagem por extenso. A suíte cobre também a preservação do texto original no fluxo do aplicativo.
- [x] Atualizar plano, notas de desenvolvimento, limites e medições. A revisão não acrescentou textos à interface que exijam tradução.

## Pacotes do Mac

Geramos os aplicativos e os DMGs para Apple Silicon e Intel, com versão interna 0.3.1 e macOS mínimo 13. O M2 executou o binário Intel via Rosetta. A [verificação de pacotes](../../scripts/ensaio-pacotes) conferiu assinaturas e somas das distribuições anteriores. Em diretórios temporários isolados, testou a passagem de 0.3.0 para 0.3.1, o retorno, a instalação da compilação local e uma nova reversão. As três amostras de perfil foram preservadas.

O primeiro ensaio arm64 excedeu 180 s ao executar `--version` na distribuição 0.3.0. Uma nova execução em pasta limpa passou com o mesmo limite. Nos dois alvos, conferimos os arquivos contra a compilação, a arquitetura, a integridade dos volumes e a assinatura local ad hoc. O ensaio executou apenas a CLI. A entrega não inclui notarização, instalação no perfil de uso diário ou publicação.

## Verificações adicionais

Na primeira execução paralela, o teste de cancelamento da CLI simulada não encontrou o arquivo de identificação do processo após o prazo de um segundo. Ele passou nas três repetições isoladas e na nova execução da suíte com dois testes simultâneos. O prazo e as asserções permaneceram intactos.

```sh
cargo test --locked --offline --workspace --features prosa/ensaio-microfones --no-fail-fast -- --test-threads=2
cargo fmt --all -- --check
cargo clippy --locked --offline --workspace --all-targets --features prosa/ensaio-microfones -- -D warnings
PROSA_TEST_DEVICE=cpu cargo test --release --locked --offline -p prosa-local --test modelo -- --ignored --test-threads=1
npm --prefix ui run check
npm --prefix ui test -- --maxWorkers 2
scripts/licencas --conferir
git diff --check
```

Para os testes extras, `PROSA_TEST_MODEL` e `PROSA_ASSISTANT_MODEL` apontam para o mesmo arquivo Small Q8_0. Os testes de abertura, primeiro ditado e assistente rodaram individualmente em CPU, com diretórios temporários e WAVs conhecidos.
