# Reuso do dicionário · 2.3

[Plano](../PRD-evolucao-do-prosa.md) · [Critérios](../../specs/004-cache.md) · [Corpus e reprodução](002-avaliacao.md)

Em 28/12/2026, no Apple M2 com macOS 26.5.2, o teste `measure_vocabulary_reuse` executou 100 leituras para o mesmo aplicativo após aquecer um banco temporário de 3.000 termos. Inclui produzir a lista ordenada. Sem reuso foram 100 consultas de termos em 405,41 ms. Com reuso foram zero consultas de termos em 37,20 ms. Ainda há consulta da versão do banco. Este ensaio em perfil de teste mede a rotina do dicionário, sem estimar o tempo de um ditado real.

```sh
cargo test --locked -p prosa-core --lib store::
cargo test --locked -p prosa-core --lib measure_vocabulary_reuse -- --ignored --nocapture
cargo test --locked -p prosa-local --lib
```

- O teste de prioridade usa dois títulos e confere a ordem. Os testes de escrita alteram o dicionário na mesma conexão e em outra. A chave contém o aplicativo. O título não fica no cache. Desativar o vínculo troca o contexto consultado.
- O teste de tokens conta chamadas, troca motor e texto e confere a ausência da fala anterior. O teste de limites verifica o espaço para o contexto recente.
- O executável de produção com o cache isolado processou os mesmos WAVs da entrega 002, conferidos por SHA-256. A comparação com a saída da fase 1 deu zero diferenças de texto nos 105 casos de Base Q8_0 e nos 105 de Small Q8_0. CPU, português, mesma lista de termos e silêncio incluído. A comparação exercita o motor de transcrição. A invalidação do SQLite é verificada separadamente.

A alteração não muda o esquema do banco. O cache é reconstruído ao iniciar o programa.
