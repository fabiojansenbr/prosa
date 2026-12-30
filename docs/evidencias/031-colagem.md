# R13 · Colagem no Mac e reversão no Arch ARM

[Plano](../PRD-evolucao-do-prosa.md) · [Critérios de plataforma](../../specs/021-plataformas.md) · [Critérios de instalação](../../specs/024-pacotes.md)

## O que mudou em 29/12/2026

- **Outra cópia durante o ditado** → Antes de enviar Cmd+V, o [Prosa no Mac](../../crates/prosa-platform/src/macos.rs) volta a conferir a área de transferência após verificar o foco. Uma cópia nova pode ter o mesmo texto. Por isso, o Prosa verifica também o contador de mudanças do sistema.
- **Um aplicativo acrescenta conteúdo sem alterar o contador** → A cópia provisória precisa ter um único item com o texto esperado e apenas os dois marcadores vazios do Prosa além do texto. Um segundo item, texto diferente ou uma alternativa HTML interrompem a colagem.
- **Um formato da cópia anterior está indisponível** → O Prosa interrompe a operação antes de limpar a área. No fluxo normal de ditado, o [cartão](../../crates/prosa/src/pipeline.rs) permite recuperar o texto.
- **Outra cópia chega durante a restauração** → O Prosa confere o conteúdo novamente antes de limpar a área e a cada nova tentativa de gravação. Se perceber uma troca, deixa a nova cópia no lugar.

## Como verificamos

Usamos um Mac M2 com macOS 26.5.2, janelas invisíveis e uma área de transferência privada. O [ensaio AppKit](../../scripts/testes-macos/editor.rs) executa a função de entrega do aplicativo. As consultas de Acessibilidade, monitoramento e envio de eventos retornaram falso para o processo de teste.

| Verificação | Resultado |
| --- | --- |
| Nova cópia durante a segunda consulta de foco | A R12 chegou à função de colagem com texto diferente e também com texto idêntico, em execuções separadas. A R13 bloqueou ambas e preservou o novo conteúdo, os dois editores e a seleção. |
| HTML acrescentado ao mesmo item | O contador, o texto simples e a quantidade de itens permaneceram iguais. O primeiro protótipo chamou a colagem. A correção recusou a entrega e preservou o HTML. |
| Formato declarado sem dados | A R12 falhou no teste de recusa. A R13 interrompeu a operação antes da colagem e manteve o texto anterior e o contador. |
| Controles positivos e negativos | Dez execuções independentes passaram. Incluem seleção com emoji, campo protegido, mudança de campo e de seleção, cancelamento, cópias concorrentes, formato indisponível, colagem normal, restauração e desfazer. |

Para repetir em sessão gráfica com dependências locais, execute na raiz do projeto.

```sh
scripts/testes-macos/editor.sh
cargo test --locked --offline -p prosa-platform --lib
cargo clippy --locked --offline -p prosa-platform --tests --no-deps -- -D warnings
cargo test --locked --offline --workspace --features prosa/ensaio-microfones
```

A leitura do conteúdo e o envio de Cmd+V são operações separadas. Outra cópia ainda pode ocorrer depois da última conferência e antes de o editor ler o texto. Ao guardar a cópia original, a conferência do contador e da lista de formatos também não detecta toda troca de bytes no mesmo formato. A restauração depende de o sistema aceitar a gravação. O [ensaio original](021-editor-mac.md) explica os limites do foco local. Falta validar atalhos, Acessibilidade e colagem entre aplicativos em sessão real. O item 5.1 continua aberto.

## Troca e reversão no Arch ARM

O [roteiro](../../scripts/ensaio-arch-arm-local) rodou duas vezes em contêiner descartável, sem rede, com pacotes montados apenas para leitura. Repetimos o ciclo uma terceira vez com o pacote separado para a R13, idêntico ao da R12. As três execuções produziram o mesmo [relatório de oito etapas](031-arch-arm.json). Os [controles](031-controles-arm.json) registram o comando, a imagem local, as somas e as falhas provocadas.

- As duas instalações limpas, a troca manual da R10 pela R12 e a reversão para a R10 mantiveram os arquivos esperados. Em cada etapa foram conferidos 34 caminhos, 16 arquivos por SHA-256 e dois executáveis AArch64.
- O instalador recusou soma incorreta, outra compilação com o mesmo número, repetição e retorno automático. Os seis marcadores do perfil sintético permaneceram intactos nas seis etapas posteriores à sua criação.
- O roteiro também detectou pacotes idênticos, divergência no manifesto e alteração provocada em um marcador de perfil.

As duas compilações usam a versão 0.3.1-1. O teste comprova a troca explícita pelo pacman. A execução se limitou à consulta de versão dos binários. Não houve migração de banco de dados. O item 5.4 continua aberto para instalação e reversão em Windows e conferência dos pacotes finais.

## Verificações no Mac

A suíte do projeto com o comparador de microfones habilitado passou em 537 testes, com zero falhas e 39 ignorados. Esse total inclui os 193 do aplicativo e os 55 de plataforma. Um teste que modifica o volume do sistema ficou desativado. Entre os demais ignorados há ensaios com modelos, serviços externos, cofre do sistema e medições isoladas. Clippy para a plataforma com avisos tratados como erros, formatação, verificação das traduções e licenças passaram.

O [ensaio de distribuição](../../scripts/ensaio-pacotes) verificou as assinaturas e somas publicadas de 0.3.0 e 0.3.1. Passaram a atualização, a reversão, a instalação do DMG local e o retorno à versão anterior em pastas temporárias, nas duas arquiteturas. Conferimos as licenças, a assinatura ad hoc, a arquitetura, a versão pela linha de comando e as somas dos arquivos. O executável Intel rodou via Rosetta no M2.

Em um segundo ciclo, substituímos a R12 pela R13 e depois restauramos a R12. Em cada arquitetura, conferimos os arquivos do aplicativo, a assinatura e a versão e preservamos os seis arquivos sintéticos de perfil. Os arquivos e modos das duas cópias usadas para a R13 coincidiram com os dos respectivos pacotes finais de teste.

A R13 mantém o número 0.3.1 e não foi publicada nem notarizada. O aplicativo do Mac foi recompilado para os dois destinos. O pacote Arch de cada arquitetura, o comparador de microfones e o diagnóstico do Windows foram reaproveitados da R12. A única mudança de código do aplicativo nesta rodada está no módulo do macOS.

## Testes adicionais com Small

Dos 39 testes ignorados na execução geral, rodamos os 15 de `prosa-local/tests/modelo.rs` separadamente na CPU com Small Q8_0. Passaram os 15 em 196,01 segundos na compilação otimizada. A contagem combinada é de 552 testes aprovados e 24 sem execução nesta rodada. O ensaio parcial em modo de depuração foi interrompido e ficou fora da contagem.

```sh
PROSA_TEST_MODEL=/caminho/ggml-small-q8_0.bin PROSA_TEST_DEVICE=cpu \
  cargo test --locked --offline --release -p prosa-local --test modelo -- --ignored --test-threads 1
```

O [ensaio](../../crates/prosa-local/tests/modelo.rs) usa gravações do projeto e sinais sintéticos. Cobriu cancelamento, recuperação após falhas, isolamento de vocabulário, releitura, encerramento, prévias e ausência de fala. A execução em CPU não valida a recuperação de uma GPU real nem substitui os testes com microfones. A soma SHA-256 do modelo usado foi `49c8fb02b65e6049d5fa6c04f81f53b867b5ec9540406812c643f177317f779f`.
