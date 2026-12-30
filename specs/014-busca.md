---
status: done
depends: []
---

# 014 — Busca local nas fontes do assistente

Item 4.1 do [plano de evolução](../docs/PRD-evolucao-do-prosa.md). A busca recebe uma pergunta ou os assuntos já extraídos pelo cartão do assistente. Entrega até cinco trechos da seleção confirmada na sessão. Verificar afirmações e divergências é responsabilidade do item 4.2.

## Critérios de aceite

- **AC-014-01** Consultar o índice FTS5 da sessão, em memória e sem rede. Conservar a busca por termos próprios do projeto e identificadores, os filtros de leitura, os campos de `Index` e `Hit`, o caminho relativo e as linhas originais. Não acrescentar sinônimos ao texto devolvido.
- **AC-014-02** Reconhecer conceitos de projeto em português, inglês e espanhol com um vocabulário local explícito. Combinar palavras literais e equivalentes na mesma consulta. Por exemplo, “data limite de pagamento do Jacarandá” deve encontrar “Jacarandá payment deadline”. Priorizar a correspondência literal no conteúdo e desempatar de forma estável.
- **AC-014-03** Exigir cobertura de todos os assuntos pesquisados no mesmo trecho. “Prazo de entrega” não deve recuperar apenas “prazo de pagamento”. Uma consulta sem assunto não produz fontes. Limitar o número de termos e de resultados, sem interpretar operadores FTS do usuário. Não tratar coincidência parcial com uma palavra ou com o caminho como prova para uma resposta local.
- **AC-014-04** Medir em pasta temporária com arquivos sintéticos e gabarito de caminho e linhas. Separar consultas literais, com sinônimos e sem resposta. Registrar acerto no primeiro resultado, entre os cinco primeiros e proporção de consultas negativas sem fontes, com comparação lexical no mesmo conjunto. Demonstrar que o teste detecta regressões, documentar lacunas e conferir o isolamento entre sessões.

## Verificação

- [x] Exercitar a seleção e a recuperação com perguntas e fontes sintéticas.
- [x] Comparar com a busca lexical e registrar resultados e limitações.
- [x] Integrar à regressão e à revisão da fase.

[Resultados e reprodução](../docs/evidencias/014-busca.md)
