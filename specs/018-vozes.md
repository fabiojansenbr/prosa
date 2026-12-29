---
status: done
depends: []
---

# 018 — Vozes do sistema e revisão dos rótulos

Item 4.5. O agrupamento experimental é opcional e local. Cada fala confirmada do sistema recebe no máximo um rótulo da sessão. O agrupamento não identifica pessoas e não separa o áudio em canais. Em caso de dúvida, manter a fala completa como Sistema, disponível para correção.

## Critérios de aceite

- **AC-018-01** Reutilizar o mesmo grupo para repetições com pequenas variações e distinguir fontes separáveis. Manter até oito grupos por sessão. Ignorar silêncio, ruído sem periodicidade suficiente e trechos curtos. Não guardar características acústicas na biblioteca.
- **AC-018-02** Comparar as mesmas entradas antes e depois. Contar acertos, trocas, grupos espúrios e abstenções em falas isoladas e com interferência parcial. Em misturas equilibradas, medir atribuições indevidas a uma voz só. Aproveitar trechos limpos de uma fala dominante e evitar que uma mistura ambígua crie ou desloque grupos. Duas falas equilibradas de 13 quadros de 40 ms cada, a 125 e 250 Hz, devem manter o trecho sem grupo nas duas ordens. Registrar limitações em áudio público.
- **AC-018-03** Na revisão com agrupamento ativo, permitir escolher entre as oito vozes ou remover o rótulo de uma fala do sistema, inclusive após ordenar e filtrar. Distinguir a correção individual da alteração de nome para todas as ocorrências da voz. Permitir limpar o nome. Recusar índices inválidos, microfone e pausas. Preservar texto, traduções e referências. Reler a transcrição ao confirmar uma correção e bloquear a exportação até receber os dados atualizados, inclusive se a releitura falhar. Descartar respostas antigas.
- **AC-018-04** Conferir persistência pelos campos existentes da sessão, exportação e textos em português, inglês e espanhol. No SRT, mostrar falas simultâneas e suas traduções juntas até o próximo horário distinto ou o fim da sessão, com limite de oito segundos. Usar sinais sintéticos e os WAVs públicos do repositório, sem dispositivos, serviços externos ou dados pessoais.

## Checklist

- [x] Medidas comparáveis e testes de regressão do agrupamento.
- [x] Revisão, validação dos limites, persistência e exportação.
- [x] Traduções, condições do ensaio e limitações.
- [x] Verificação integrada e revisão independente.

[Resultados e reprodução](../docs/evidencias/018-vozes.md)
