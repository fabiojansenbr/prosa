# R16 · Porcentagens em português e grafia do dicionário

[Plano](../PRD-evolucao-do-prosa.md) · [Referência da R15](033-revisao.md) · [Critérios de precisão](../../specs/001-precisao.md)

Em 29/12/2026, conferimos duas etapas locais do [ditado](../../crates/prosa/src/pipeline.rs) no Mac. Os ensaios avaliaram o texto depois da transcrição, com respostas simuladas do revisor. A gravação original, o texto bruto do histórico e os modelos de voz permanecem iguais.

## Porcentagens por extenso

A [verificação da revisão](../../crates/prosa-core/src/text/protection.rs) reconhece inteiros de zero a cem seguidos de “por cento”. A revisão completa pode trocar “vinte e sete por cento” por “27%” e “10 por cento” por “10%”. A leve mantém a forma por extenso. Uma troca de valor, a perda da porcentagem ou a inclusão de uma taxa extra fazem o ditado voltar ao texto original.

A R15 já verificava muitos números em algarismos. Quando a frase tinha mais de um indício de quantidade, por exemplo o artigo “um” em “um desconto de dez por cento”, a regra geral podia aceitar “11%”. Testamos 101 variantes sintéticas da frase “O contribuinte ganhará um desconto de … por cento”. Para cada inteiro de 0 a 100, simulamos a conversão correta e uma que somava uma unidade, retornando a zero após cem. Usamos o mesmo código de teste com a função anterior e a nova.

| Resposta simulada na revisão completa | R15 | R16 |
| --- | ---: | ---: |
| Conversões corretas aceitas | 101 de 101 | 101 de 101 |
| Trocas indevidas aceitas | 101 de 101 | 0 de 101 |

A [suíte numérica](../../crates/prosa-core/tests/precisao_numerica.rs) também verifica ordem, perdas, sinais, casas decimais, fronteiras de frases e valores acima de cem. Para “menos cinco por cento”, “dois vírgula cinco por cento” ou “cento e vinte por cento”, a verificação protege a expressão sem tentar convertê-la. O tratamento é conservador e pode rejeitar uma formatação correta fora da gramática. Os casos sintéticos medem a proteção do texto reconhecido. Um erro de audição anterior à revisão ainda pode chegar ao resultado.

## Grafia cadastrada

Quando a revisão aprovada preserva a frase, admitindo mudança na pontuação final, o [ajuste de grafia](../../crates/prosa-core/src/text/spelling.rs) pode recuperar as maiúsculas internas ou iniciais de um termo como “PostgreSQL”. Exige uma palavra inteira com pelo menos quatro letras ASCII, uma única ocorrência e uma grafia inequívoca com transição de minúscula para maiúscula no dicionário. O ajuste não tenta adivinhar o termo a partir de “posto vsql”.

O filtro respeita a edição feita pelo revisor, o modo literal, o limite curto, o terminal e as regras ou o estilo do aplicativo. Há controles para siglas, termos repetidos, URLs, código, instruções de formatação e indícios de comandos ou credenciais. Os indícios não cobrem toda a linguagem natural. A [preferência de entrega sem IA](../../ui/src/pages/Estilo.svelte) continua garantindo a transcrição sem revisão até o limite configurado, inclusive em Repetir.

Reproduzimos o [ensaio de grafia](033-grafia.json) com os 105 WAVs do manifesto, três modelos e quatro listas de dicas. Verificamos os hashes e as contagens com o [avaliador](../../scripts/avaliar-grafia.py). Para cada uma das 1.260 transcrições arquivadas, simulamos uma revisão idêntica à entrada, sem estilo, sem regra de aplicativo e com a lista de dicas da série. Repetimos o ensaio com dois limites.

- **Limite padrão de cinco palavras** — nenhuma mudança no lote. As frases com “postgreSQL” tinham quatro palavras.
- **Revisar todos os ditados** — quatro ajustes de “postgreSQL” para “PostgreSQL”. Dois foram no Small com as dez dicas e os outros dois na lista técnica, um no Small e um no Preciso. No Small com dez dicas, a grafia literal passou de 15 para 16 acertos em 20 nos originais e de 13 para 14 em 20 nas cópias com ruído.

O avaliador confirmou a mesma taxa de erro por palavra, que ignora maiúsculas e minúsculas, e a mesma contagem de termos indevidos. São leituras repetidas do mesmo lote. Esse resultado não confirma um ganho geral de reconhecimento de voz nem comprova como reagiria um revisor externo.

## Testes

No pacote prosa-core, passaram 216 testes de unidade e nove testes de precisão numérica. Onze testes de unidade ficaram fora da execução padrão. Os dois testes novos de integração do ditado passaram na suíte do aplicativo, incluindo o limite padrão, uma alteração intencional do revisor e o retorno ao original quando o valor muda.

```sh
cargo test --locked --offline -p prosa-core --lib --test precisao_numerica -- --test-threads=2
cargo test --locked --offline -p prosa --bin prosa dictionary_case_only_refines_unchanged_reviewed_prose
cargo test --locked --offline -p prosa --bin prosa full_review_protects_spoken_percentages_and_honors_edits_with_default_limits
```
