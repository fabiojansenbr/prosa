---
status: done
depends: [001]
---

# 002 — Comparação da precisão

Item 1.6 do [plano](../docs/PRD-evolucao-do-prosa.md). Medir o texto bruto sem IA externa usando os mesmos bytes de entrada, idioma, modelo e sugestões por par de execuções. A precisão da revisão e as metas do piloto exigem ensaios distintos.

## Critérios de aceite

- **AC-002-01:** Dado um WAV PCM mono de 16 kHz, cada binário otimizado gera exatamente uma transcrição associada ao arquivo, inclusive se não houver fala. Rejeitar formato inválido e resultados incompletos.
- **AC-002-02:** Incluir falantes com origem documentada, originais e cópias com ruído reproduzível, falas curtas, termos técnicos e nomes próximos. Separar fala humana de sintética e registrar a procedência.
- **AC-002-03:** Para cada versão e grupo, registrar erros por palavra, acertos de termos, alterações entre versões e limitações. Um par ausente ou fora de ordem deve interromper o relatório.

## Tasks

- [x] **TASK-002-01** Testar e implementar o leitor em `crates/prosa-local/examples/avaliar.rs`.
- [x] **TASK-002-02** Preparar o ensaio em `scripts/avaliar-precisao.py` e `scripts/amostras-precisao.py` e verificar contagem, cobertura, pareamento e ruído.
- [x] **TASK-002-03** Rodar base e versão atual, conferir resultados e vincular `docs/evidencias/002-avaliacao.md` no plano.

## Validação

Até duas rodadas completas. Exigir saída zero e revisão independente.

```sh
cargo test --locked -p prosa-local --example avaliar
python3 scripts/avaliar-precisao.py teste
```

## Execução

| AC | Veredito | Prova |
|---|---|---|
| AC-002-01 | pass | Dois builds otimizados, 105 WAVs únicos por modelo, 420 transcrições alinhadas e quatro respostas vazias no silêncio. Três testes Rust cobrem formato inválido, truncamento e ausência de fala. |
| AC-002-02 | pass | Conferi hashes, cinco grupos de quatro falantes documentados, quatro gravações do projeto, 28 falas sintéticas e 52 cópias com ruído entre 14,89 e 15,06 dB. |
| AC-002-03 | pass | Os 25 grupos por modelo conferem com os resultados, sem alterações em 210 pares. O comparador rejeitou listas incompletas, invertidas e com duplicatas. O relatório registra as limitações. |

| Data | Evento/decisão |
|---|---|
| 2026-12-28 | Despacho: base 4b1c99e |
| 2026-12-28 | Testes do leitor WAV e do comparador aprovados (3 Rust, 4 Python, saídas 0). O teste de pareamento recusa arquivos faltantes, extras ou fora de ordem. |
| 2026-12-28 | Reprodução pública verificou as mesmas 20 amostras em duas coletas. Comparação de 105 WAVs por modelo e versão em CPU, 420 transcrições, 210 pares com o mesmo texto. [Relatório](../docs/evidencias/002-avaliacao.md). |
| 2026-12-28 | `cargo test --locked -p prosa-local --example avaliar` retornou 0. `test result: ok. 3 passed; 0 failed`. |
| 2026-12-28 | `python3 scripts/avaliar-precisao.py teste` retornou 0. `Ran 4 tests`, `OK`. |
| 2026-12-28 | Verify rodada 1: APROVADO |
