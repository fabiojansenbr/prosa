# 4.2 · Fontes por afirmação

[Critérios](../../specs/015-fontes.md) · [Cartão e validação](../../crates/prosa/src/assistant/answer.rs) · [Conversa](../../crates/prosa/src/assistant/chat.rs) · [Exibição](../../ui/src/components/AssistantAnswer.svelte)

## Contrato e limites

- A IA recebe apenas as fontes da consulta e o contexto já autorizado. Cada item de `claims` precisa de `id` a partir de 1 e `quote` literal na fonte indicada. Em `supported` também é necessário `text`, com uma frase curta por item. Metadados como caminho, linha, sessão e horário continuam vindo do Prosa. O servidor rejeita o conjunto inteiro se qualquer item falhar. A antiga lista global de IDs continua legível em conversas salvas, mas não vale como resposta nova da IA.
- O máximo é de 12 itens por resposta da IA, 400 caracteres em cada citação e 900 caracteres de resposta no cartão ou 5.000 na revisão. A validação rejeita números recortados no meio dos dígitos, sequências de dígitos ausentes na citação e separadores comuns de frases. Pode recusar abreviações e diferenças de formatação. Não verifica equivalência semântica, sinais, unidades ou a interpretação da IA.
- Na conversa com IA, cada trecho de arquivo tem até 900 caracteres. Se o limite dividir uma palavra ou número, o corte recua até o último espaço em branco. Se não sobrar texto, a fonte é omitida. O modelo e o validador usam o mesmo trecho. A busca sem IA conserva as referências mesmo quando a primeira palavra é maior que o limite. O cartão e as falas da conversa já recebem trechos sem esse corte.
- Em `missing`, erro de formato ou falta de trechos confirmados, o Assistente informa a ausência. O cartão distingue os resultados da busca de uma justificativa. Em `conflict`, exige dois IDs e citações distintas, mostra as versões e descarta conclusões propostas pela IA. A identificação da divergência depende do modelo e das fontes recuperadas. Sem IA, o cartão compara a primeira explicação extraída de cada resultado e mostra alternativas literais distintas. Diferença de redação não prova contradição. A revisão sem IA continua sendo uma busca.
- Nas sessões salvas, `answer` e `sources` continuam disponíveis. O novo campo opcional `evidence` guarda a afirmação e o trecho correspondente à fonte na mesma posição. Uma origem pode se repetir. A conversa conserva o trecho citado mesmo após editar ou excluir a sessão de origem, até excluir a conversa com a sessão atual. A tela avisa sobre a gravação e sinaliza quando a fala consultada mudou. O cartão ao vivo continua temporário. Não há migração de esquema.

## Verificação

Ensaio em macOS 26.5.2 arm64, Cargo 1.95.0 e Node 24.19.0. Entradas sintéticas e respostas JSON simuladas. Sem microfone, envio a provedores ou instalação.

- **Rust** — 51 testes do Assistente passaram, nenhum ignorado e 106 fora do filtro. Os seis testes de cartão e conversa cobrem IDs zero e fora da lista, citação trocada entre fontes, número inventado ou cortado, segunda afirmação sem origem, texto vazio, limites Unicode, ausência, divergência e extração local. Uma conversa antiga é lida sem o novo campo. Uma nova passa por serialização e reabertura em memória, na ordem arquivo, fala e novamente arquivo. O compilador emitiu um aviso de método sem uso para `stop_corrections` em `app.rs`, fora deste item.
- **Interface** — [quatro testes do componente](../../ui/src/components/AssistantAnswer.test.ts) e quatro testes de traduções passaram com Vitest. Antes do ajuste, o teste com uma citação salva sem sua referência falhou porque a tela mostrava apenas o texto antigo. Depois do ajuste a tela informa que as fontes não puderam ser conferidas. Os demais casos cobrem a ordem das fontes, a divergência, os resultados sem confirmação e o histórico antigo. Renderização Svelte em servidor, sem interagir com a janela nativa.
- **Análise estática** — a verificação final do Svelte passou sem erros ou avisos. A formatação dos dois módulos Rust e a checagem de espaços nas alterações passaram.

## Correção após a revisão independente

O teste `file_limit_never_turns_120_into_a_verifiable_12` reproduziu o achado com 888 letras `x` seguidas de ` Prazo de 120 dias.`. O corte anterior aceitava a citação `Prazo de 12`. Com a correção, o trecho termina em `Prazo de` e a resposta é rejeitada. Com 887 letras `á`, o número 120 cabe inteiro no limite de 900 caracteres e é aceito, enquanto 12 continua rejeitado. Uma palavra com 901 caracteres é omitida apenas na rota com IA.

Após os 51 testes da rodada inicial, a correção foi verificada isoladamente com `rustc --test` 1.95.0, usando as funções de preparação e validação extraídas dos módulos e as dependências já compiladas. Antes da correção, falhou a rejeição do número parcial. Depois, passaram os dois testes executados, o de limite e o de reabertura da conversa. A regressão integrada da fase permanece separada.

## Reprodução na raiz

```sh
CARGO_BUILD_JOBS=2 cargo test --locked -p prosa --features cli --bin prosa assistant::
npm --prefix ui test -- src/components/AssistantAnswer.test.ts src/lib/texto.test.ts
npm --prefix ui run check
```

## Checklist

- [x] Definir um resultado observável para cada requisito, com exemplo de sucesso, erro e limite.
- [x] Demonstrar que os testes detectam o defeito que pretendem evitar. Corrigir as falhas e executar novamente.
- [x] Verificar migração e recuperação em dados temporários quando houver mudanças de armazenamento.
- [x] Executar a suíte de regressão, as verificações estáticas e a compilação. Identificar casos ignorados.
- [x] Testar os fluxos afetados com áudio, interface e hardware aplicáveis. Registrar as condições e os limites.
- [x] Solicitar verificação independente, resolver os achados e vincular as evidências ao checklist.
- [x] Atualizar documentação, traduções e restrições conhecidas antes de fechar a entrega.

A integração e a revisão independente estão documentadas no registro conjunto.

[Resultados da integração e verificações pendentes](fases-3-a-5.md)
