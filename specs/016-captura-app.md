---
status: in-progress
depends: []
---

# 016 — Captura por aplicativo

Item 4.3. No macOS 13 ou superior, oferecer a escolha de um aplicativo aberto antes da escuta. Usar o filtro de inclusão do ScreenCaptureKit e entregar ao Assistente somente a saída de áudio. O microfone da reunião continua opcional e independente. Não salvar a lista de processos, os identificadores da fonte ou títulos de janelas.

## Critérios de aceite

- **AC-016-01** Manter a saída completa e a detecção automática de dispositivos. Somente listar aplicativos quando a pessoa escolher o modo por aplicativo. Excluir o Prosa e processos sem identidade verificável. Exigir seleção explícita mesmo com uma única opção.
- **AC-016-02** Abrir e retomar com o mesmo processo e a mesma instância. Restringir o filtro nativo a um único aplicativo compartilhável. Tratar seleção inválida, processo encerrado ou reiniciado e falha de permissão sem passar para a saída completa. Interromper se a fonte desaparecer durante a escuta.
- **AC-016-03** Explicar, em português, inglês e espanhol, o alcance por aplicativo (inclusive outras abas), a permissão e o limite das saídas completas no Linux e Windows. Manter o aviso de consentimento.
- **AC-016-04** Testar com fontes e estados sintéticos, inclusive troca de instância, indisponibilidade e comportamento da detecção automática. Não abrir aplicativos, gravar áudio ou acessar microfone. Reservar a validação de isolamento com reprodução simultânea e permissões para ensaio autorizado.
- **AC-016-05** Revogar o microfone ao desligá-lo e as duas entradas ao encerrar, pausar ou perder a fonte. Rejeitar callbacks tardios e blocos ainda na fila de entrada, mesmo entre duas leituras de uma rodada. Preservar os blocos já aceitos pela gravação e pela transcrição. Desligar o microfone mantém a saída escolhida.

[Resultados e limites](../docs/evidencias/016-captura-app.md)
