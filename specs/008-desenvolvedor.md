---
status: done
depends: [001]
---

# 008 — Modo desenvolvedor

Entrega 3.1. O objetivo é ditar um único trecho técnico com resultado previsível. A opção começa desligada. O restante da fase 3 e os ensaios físicos de 2.4 e 2.9 continuam separados.

## Critérios de aceite

- **AC-008-01** Reconhecer uma instrução por ditado com o prefixo explícito “código” ou “code”, categoria e conteúdo. “Código camel case nome do cliente” vira `nomeDoCliente`. Cobrir também snake_case, PascalCase, caminhos, URLs HTTP(S), símbolos e nomes de bibliotecas. Aceitar instruções em português, inglês e espanhol. Preservar zeros, siglas já grafadas quando aplicável e maiúsculas nos caminhos. Uma frase sobre código sem esse formato segue o ditado habitual.
- **AC-008-02** Gerar apenas texto local, sem executar comandos ou abrir endereços. Instruções reconhecidas mas incompletas ou ambíguas preservam a fala. Não mandar essas instruções à revisão nem usá-las para aprender estilo. Manter o bruto no histórico. Aplicar no ditado e ao repetir, respeitar modo literal global ou por app, limite de palavras, privacidade e desativação durante o ditado. Perguntar e Traduzir continuam independentes.
- **AC-008-03** Disponibilizar controle com exemplos e orientações sobre as exceções em Estilo, nos três idiomas. Guardar a escolha, ler configurações anteriores com a opção desligada e permitir voltar ao comportamento anterior sem alterar outras preferências.

## Checklist

- [x] Implementar o formatador e testar acertos, erros e limites.
- [x] Integrar as preferências, o ditado e a repetição. Testar a privacidade e a compatibilidade.
- [x] Verificar interface, idiomas e persistência.
- [x] Conferir regressão, compilação e análise estática, validar com áudio de teste e solicitar revisão independente.
- [x] Registrar resultados, restrições e exemplos nos guias.


## Aceite técnico em 28/12/2026

- **AC-008-01 aprovado.** As 21 instruções de exemplo da interface e as alternativas em português passam no formatador. [Ensaio sintético e limitações](../docs/evidencias/008-desenvolvedor.md#ensaio-de-voz-sintética).
- **AC-008-02 aprovado.** Ditado e repetição exercitados com armazenamento temporário, sem chamadas de revisão para instruções reconhecidas. [Testes e correções da revisão independente](../docs/evidencias/008-desenvolvedor.md#verificações).
- **AC-008-03 aprovado.** Testes com preferências antigas, alternância da opção, exemplos e avisos em três idiomas. [Resultados finais](../docs/evidencias/008-desenvolvedor.md#regressão).

A aprovação é da versão em desenvolvimento. Os testes de microfone adiados não foram executados.
