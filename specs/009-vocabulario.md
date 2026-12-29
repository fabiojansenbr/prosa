---
status: done
depends: [001, 004]
---

# 009 — Vocabulário de uma pasta

Item 3.2. Uma leitura local a pedido na página Dicionário. A pasta não fica vinculada ao Prosa. As palavras aprovadas passam ao dicionário geral e seguem as configurações dos provedores, como qualquer termo adicionado manualmente.

## Critérios de aceite

- **AC-009-01** Apenas uma pasta escolhida no seletor nativo. Buscar identificadores de código e bibliotecas em arquivos de texto compatíveis, com limites e filtros de privacidade. Descartar arquivos ocultos, ignorados, binários, segredos comuns, dependências e links. Exibir sugestões únicas, ordenadas e com contagem, sem devolver código, conteúdo de arquivos nem caminhos completos. Cobrir pasta vazia, cancelamento e limites. O filtro é heurístico.
- **AC-009-02** Prévia sem gravação. Permitir busca, filtro por tipo, seleção individual e em grupo e cancelamento. Explicar antes de confirmar que as palavras aprovadas entram no dicionário geral e podem chegar aos provedores configurados. Aceitar apenas a seleção de uma prévia válida e atual, uma vez. Não reler arquivos ao confirmar. A janela principal é a única autorizada.
- **AC-009-03** Importação atômica identificável e removível. Ignorar duplicatas sem adquirir a propriedade de termos anteriores. Ao remover uma importação, excluir apenas o que foi adicionado por ela e continua sem edição. Preservar palavras pessoais, aprendidas, editadas ou recriadas. Atualizar o vocabulário em memória, inclusive após reabrir o banco. Não guardar nome ou caminho da pasta no banco.
- **AC-009-04** Testar compatibilidade do banco, falhas e recuperação em dados temporários, idiomas PT/EN/ES, teclado, persistência, privacidade e fluxos afetados. Manter os ensaios físicos de 2.4 e 2.9 adiados.

## Checklist

- [x] Leitura e extração local com limites e testes de privacidade.
- [x] Persistência por importação, migração, cache e remoção seletiva.
- [x] Prévia vinculada à escolha nativa, confirmação e descarte.
- [x] Dicionário, filtros, seleção, avisos e acessibilidade nos três idiomas.
- [x] Revisão independente, regressão, compilação, documentação e evidências.

[Resultados, limites e comandos para repetir os testes](../docs/evidencias/009-vocabulario.md)
