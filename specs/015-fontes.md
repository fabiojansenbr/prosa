---
status: done
---

# 015 — Fontes por afirmação

Item 4.2. O cartão de escuta e a conversa da revisão devem permitir conferir cada afirmação na evidência recebida naquela consulta.

## Critérios de aceite

- **AC-015-01** A IA devolve afirmações curtas separadas, cada uma com o número de uma fonte e uma citação literal. Resolver a origem localmente e preservar a ordem das afirmações, inclusive ao reutilizar uma fonte. Exibir o trecho com caminho e linhas ou com sessão e horário. Exemplo válido é uma data na fala 2 seguida de um prazo no arquivo 1.
- **AC-015-02** Se faltar evidência, usar o aviso de ausência. Descartar a resposta inteira se qualquer afirmação não tiver fonte, se o número não existir, se a citação não estiver no trecho indicado ou se o texto ultrapassar o limite. Nenhum caminho, horário ou texto avulso da IA pode virar uma referência.
- **AC-015-03** Para divergência, exigir ao menos duas evidências diferentes e mostrar as versões com aviso, sem eleger uma delas. Sem IA, manter a busca local da revisão e a extração literal no cartão. Sinalizar alternativas distintas encontradas pela extração local.
- **AC-015-04** Manter os campos de resposta e fontes, ler conversas antigas e preservar a navegação até a fala. Cobrir sucesso, erro, limites, reabertura e apresentação nos idiomas da interface com dados sintéticos. Manter as autorizações e o ciclo de vida da consulta.

O teste de correspondência literal não comprova que a interpretação da IA está correta nem que a busca recuperou todas as evidências. A revisão humana continua necessária.

## Verificação

- [x] Validar origem, citação, números, ausência e divergência nas duas rotas.
- [x] Reabrir dados antigos e conferir a associação das novas fontes.
- [x] Renderizar cartão e conversa com dados sintéticos e conferir traduções.
- [x] Concluir a regressão integrada e a revisão independente da fase.

[Evidências](../docs/evidencias/015-fontes.md)
