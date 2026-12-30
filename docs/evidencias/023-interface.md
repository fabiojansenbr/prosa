# 5.3 · Interface e documentação

[Critérios](../../specs/023-interface.md) · [Notas de desenvolvimento](../novidades/em-desenvolvimento.md) · [Português](../INSTALACAO.md) · [English](../INSTALL.md) · [Español](../INSTALACION.md) · [Assistente](../MODO-ASSISTENTE.md)

## Rodada de 28/12/2026

No macOS arm64, com Chromium automatizado e serviços Tauri simulados, a compilação de produção da interface, a análise Svelte sem avisos, os 64 testes Vitest e os 110 fluxos principais passaram. As rotinas específicas de [memória](019-memoria.md), [vozes](018-vozes.md) e [tarefas](020-tarefas.md) passaram de novo após as correções. A prévia de tarefas foi exercitada nos três idiomas.

O [roteiro de telas](../../ui/scripts/telas.mjs) percorreu 226 estados e tamanhos por idioma em claro e escuro, mais cinco estados por tema em 24 temas do Omarchy em português. Total de 346 verificações em português, 226 em inglês e 226 em espanhol, sem problemas registrados pelo roteiro. A execução de telas usou uma cópia isolada da interface durante a integração. Alterações posteriores no Assistente e no histórico receberam testes próprios. A contagem inclui variações da mesma tela. A ponte simulada não comprova o comportamento das permissões e dos seletores nativos.

Os fluxos incluem navegação por teclado e recusa de entradas inválidas. O axe busca violações detectáveis automaticamente. Ainda cabe revisão humana de leitura com tecnologia assistiva, contraste em temas personalizados e qualidade das traduções. A [matriz](021-plataformas.md) separa os testes do sistema operacional.

## Reprodução

Com as dependências, os navegadores de teste e os temas disponíveis, execute na pasta da interface. A variável TEMAS aponta para a pasta de temas do Omarchy.

```sh
npm run check
npm test
npm run build
npm run fluxos
OMARCHY_THEMES="$TEMAS" LINGUA=pt npm run telas -- "$TMPDIR/prosa-pt"
node scripts/memoria.mjs
node scripts/vozes.mjs
for lingua in pt en es
do
  LINGUA="$lingua" node scripts/tarefas.mjs
done
for lingua in en es
do
  LINGUA="$lingua" npm run telas -- "$TMPDIR/prosa-$lingua"
done
```
