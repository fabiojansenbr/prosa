# 4.1 · Busca local nas fontes do assistente

[Critérios de aceite](../../specs/014-busca.md) · [Corpus e gabarito](../../crates/prosa-core/src/assistant/search_tests.rs) · [Consulta](../../crates/prosa-core/src/assistant/search.rs) · [Vocabulário](../../crates/prosa-core/src/assistant/concepts.rs)

## Como a busca decide

“Prazo de entrega” podia trazer uma passagem sobre prazo de pagamento e outra sobre custo de entrega. Agora todos os assuntos da pergunta precisam coincidir no mesmo trecho. A busca tenta primeiro as palavras literais do conteúdo. Depois permite equivalências por conceito, inclusive expressões como “data limite”, “deadline” e “fecha límite”. O nome de um projeto continua sendo um termo obrigatório. “Data limite de pagamento do Jacarandá” encontra a seção com “Jacarandá payment deadline” nas linhas 2 a 3. A seção que menciona o custo da entrega, nas linhas 4 a 5 do mesmo arquivo, fica fora.

Para localizar identificadores e arquivos, a busca também consulta prefixos literais no código e no caminho relativo. Cada etapa usa BM25 do SQLite FTS5 com desempate pelo identificador da linha no índice. A combinação conserva até cinco trechos distintos por caminho e linha inicial. A resposta local exige os conceitos em uma linha de prosa, comentário ou título seguido de prosa. Ela cita o texto original. O nome do arquivo e o prefixo de um identificador, sozinhos, não autorizam uma resposta.

A expansão usa um vocabulário fixo em português, inglês e espanhol. O índice em memória permanece limitado ao conteúdo filtrado da seleção confirmada. O vocabulário é compartilhado e imutável, sem dados da sessão. A consulta não baixa modelos, não usa rede nem grava outro índice. A autorização de envio posterior de trechos a um provedor continua sob controle do aplicativo.

## Medição

Em 28/12/2026, Apple M2 com 24 GiB, macOS 26.5.2 arm64, Rust 1.95.0, Prosa 0.3.1 em desenvolvimento, perfil de testes sem otimizações. Onze arquivos sintéticos Markdown, texto e Rust em uma pasta temporária. O teste remove a pasta após construir o índice. Os dois métodos fazem as mesmas 28 consultas à mesma base. O controle reproduz a expressão anterior com até 14 palavras, prefixos e operador OR. Ambas as consultas usam o mesmo desempate explícito.

Uma consulta positiva conta como acerto quando caminho, linha inicial e linha final coincidem com o gabarito. Nas negativas contamos apenas buscas que devolvem lista vazia. Os resultados medem recuperação de fontes, sem analisar texto gerado.

| Grupo | Controle lexical | Busca híbrida |
| --- | ---: | ---: |
| Termos literais, primeira fonte | 6/6 | 6/6 |
| Termos literais, entre as cinco primeiras | 6/6 | 6/6 |
| Sinônimos, primeira fonte | 3/12 | 12/12 |
| Sinônimos, entre as cinco primeiras | 6/12 | 12/12 |
| Perguntas sem resposta, lista vazia | 3/10 | 10/10 |

O controle errou a primeira fonte de nove perguntas com sinônimos e trouxe falsos candidatos em sete negativas. O teste exige melhora nesses dois grupos e confere cada total da busca híbrida. Uma consulta em espanhol sobre “inicio de sesión” recuperou o comentário em português sobre autenticação. A pergunta sobre prazo de entrega não recebeu fontes, embora as duas palavras existam no corpus em trechos separados.

## Correção após a revisão de integração

O índice usava a chave “copia seguranca” para recuperar o conceito “cópia de segurança”. Ao reconstruir a consulta literal, inseria “de” até no nome `copia_seguranca`. Com `fn copia_seguranca() {}` em um arquivo Rust e “O backup é manual” em outro, o teste encontrou apenas o segundo. Em outro conjunto, `copia_de_seguranca` ficou à frente do identificador solicitado.

A busca agora confere primeiro a grafia original de identificadores com sublinhado no conteúdo. O FTS5 trata o sublinhado como separador. Por isso, a busca confere também os limites do identificador no trecho antes de aplicar o máximo de cinco fontes. Essa etapa conserva números e palavras curtas internas. Os demais assuntos da pergunta continuam obrigatórios. A expansão ainda pode trazer “backup” depois da fonte literal. Se o cartão já retirou o sublinhado, a busca aceita os termos contíguos “copia seguranca” sem acrescentar “de”.

Os dois testes de regressão falharam antes da correção. O primeiro confere a ordem dos dois arquivos, inclusive com pergunta completa e tópicos já separados. O segundo confronta o nome exato com variantes de grafia, prefixos, sufixos e mais candidatos do que o limite de resultados. Também verifica `copia_2_seguranca` e `copia_com_seguranca`. Esses casos são adicionais às 28 perguntas da tabela.

## Verificação do item

- [x] A primeira execução focada terminou com nove testes aprovados, zero falhas e zero ignorados. O filtro deixou 209 testes de outros módulos de fora. A formatação seletiva e os links locais foram conferidos.
- [x] Após a correção, os 11 testes passaram em execução isolada com `rustc --test`, usando o módulo do assistente, as funções `fold` e `mentions` do projeto e as dependências já compiladas. Nenhuma falha ou teste ignorado. Os resultados das 28 consultas da tabela se mantiveram. A compilação isolada avisou que o campo `Index.files` não tinha leitor nesse recorte.
- [x] Os testes cobrem a ordem das fontes, a eliminação de duplicatas, o limite de cinco resultados, o descarte de consultas longas, operadores do FTS tratados como texto, isolamento entre sessões e exclusão de arquivos e linhas filtrados. As 12 perguntas com sinônimos também recuperaram uma citação original pelo caminho do cartão sem modelo.
- [x] O controle lexical demonstra perdas de cobertura e falsos candidatos no mesmo gabarito. O índice é temporário e mantém o esquema existente. Não há migração nem mudança na interface pública ou em traduções.
- [x] Regressão completa, verificações estáticas, compilação e revisão independente.

## Limites

A semântica cobre os grupos enumerados. Não há interpretação contextual de ambiguidades, negação ou relações entre frases. Variações ausentes do vocabulário, perguntas com palavras adicionais e respostas espalhadas por trechos diferentes podem passar despercebidas. Termos com menos de três caracteres ficam fora da extração de assuntos. Uma pergunta vazia ou com mais de 14 assuntos distintos retorna uma lista vazia. Prefixos no código ou no caminho podem trazer candidatos que não respondem à pergunta.

O conjunto é pequeno, sintético e elaborado junto com o vocabulário. Os resultados não estimam o acerto em projetos desconhecidos, a precisão da fala, a latência no limite de volume ou a correção de afirmações da IA. O ensaio não envolve dados pessoais, microfone, interface ou provedor. A conferência de afirmações e divergências é tratada no item 4.2.

## Reprodução

Na raiz do repositório, com as dependências já disponíveis localmente, execute

```sh
CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=2 cargo test --locked -p prosa-core --lib assistant:: -- --nocapture
rustfmt --edition 2021 --config skip_children=true --check crates/prosa-core/src/assistant.rs crates/prosa-core/src/assistant/{concepts,search,search_tests}.rs
```

[Resultados da integração e verificações pendentes](fases-3-a-5.md)
