---
status: done
---

# 019 — Memória opcional do projeto

Item 4.6. Em Conversa, a revisão atual continua disponível. É possível incluir até quatro outras sessões salvas do mesmo projeto por pergunta.

## Critérios de aceite

- **AC-019-01** A consulta começa sem sessões adicionais. O servidor recusa seleção repetida, própria, de outro projeto, inexistente, vencida ou com mais de quatro IDs. Abrir um projeto ou guardar sua seleção nunca autoriza envio à IA.
- **AC-019-02** Guardar explicitamente apenas referências às sessões marcadas no banco privado. Mostrar os títulos e o prazo antes de reutilizar. A memória dura 7, 30 ou 90 dias e cada referência respeita o vencimento anterior de sua sessão. Reutilizar exige ação. A pergunta continua separada, com aviso sobre o provedor e a conversa salva.
- **AC-019-03** Substituir a seleção atomicamente. Excluir a memória de um projeto sem apagar as sessões, a conversa ou a memória de outro projeto. Remover referências ao excluir, vencer ou mover uma sessão. Conferir a migração e reabertura de uma biblioteca temporária.
- **AC-019-04** Por solicitação, apontar localmente possíveis divergências entre decisões de sessões diferentes. Exibir as duas falas da transcrição com sessão, data e posição, sem escolher uma versão. Ignorar pausas, perguntas e referências inválidas. O detector de padrões explícitos em português, inglês e espanhol é limitado. Ausência de pares não prova concordância.
- **AC-019-05** Validar o contrato Tauri com dados sintéticos, seleção e consentimento, expiração, isolamento, recuperação, pares de falas e traduções. Registrar limites e verificações pendentes em [evidências](../docs/evidencias/019-memoria.md).
