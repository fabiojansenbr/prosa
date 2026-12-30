# 3.5 · Atalhos de texto

[Plano](../PRD-evolucao-do-prosa.md) · [Critérios](../../specs/012-atalhos.md) · [Atalhos locais](../../crates/prosa/src/snippets.rs) · [Ditado](../../crates/prosa/src/pipeline.rs) · [Estilo](../../ui/src/components/AtalhosTexto.svelte)

## O que mudou

- Repetir assinaturas, endereços, respostas e links exigia ditá-los por inteiro → em **Estilo → Atalhos de texto**, cadastre um nome e o texto correspondente. Para um atalho chamado “assinatura”, diga “inserir meu atalho de texto assinatura”. O conteúdo pode ter várias linhas e links são inseridos como texto simples.
- Dois nomes parecidos poderiam escolher o texto errado → caixa, acentos latinos e espaços repetidos são normalizados. A interface e o núcleo rejeitam duplicatas. A frase precisa coincidir inteira, admitindo pontuação final. Se o motor inserir uma vírgula após o prefixo ou pontuação entre suas palavras, o Prosa mantém a fala local, sem expandir o atalho nem enviar o nome à revisão. Em inglês e espanhol os prefixos são “insert my saved text shortcut” e “insertar mi atajo de texto”.
- Uma expansão pode conter dados privados → o ditado reconhecido dispensa a revisão por IA e não ensina estilo ou correções ao dicionário. O arquivo de atalhos não é usado como vocabulário do motor. A gravação da frase falada segue o provedor de transcrição escolhido. O texto expandido só pode entrar no histórico após a confirmação da colagem, conforme a retenção configurada. Apagar um atalho preserva ditados anteriores.
- Um destino incorreto pode causar uma ação indesejada → a expansão exige um destino identificado fora de terminais. O Prosa confere novamente a identidade do campo, seleção, foco, janela, título, versão dos atalhos e regras de revisão antes de colar. Se o aplicativo não informar o campo com segurança, a expansão não é colada. Perda de áudio, cancelamento, nova versão dos atalhos ou recusa de colagem impedem a entrega do conteúdo privado.
- O motor pode reconhecer “texto” como “testa” → **Ditar** reserva as quatro primeiras palavras de cada comando, “inserir meu atalho de”, “insert my saved text” e “insertar mi atajo de”. Se faltar a próxima palavra ou ela estiver errada, o Prosa mantém a transcrição literal, sem expandir o atalho, chamar o revisor ou aprender correções. A regra vale também para frases comuns que começam exatamente assim. Se houver outra palavra antes ou se o motor errar uma das quatro primeiras, a reserva não se aplica. O provedor de transcrição continua sendo o escolhido nos ajustes.

## Armazenamento e limites

Somente a janela principal tem acesso a `snippets_get` e `snippets_set`. O arquivo de texto simples `atalhos.json` fica na pasta local de dados, inclusive no perfil portátil. Use o cofre apropriado para senhas ou chaves. A gravação usa arquivo temporário no mesmo diretório, sincronização e substituição atômica. Uma falha de gravação preserva a lista em memória. Uma lista ilegível bloqueia edição e não impede a abertura do Prosa. Não há migração do banco de dados.

Limites de 100 atalhos, 64 caracteres no nome e 4.000 no texto. Use letras, números e espaços no nome. O texto aceita quebras de linha e rejeita outros controles. O modo Literal, as regras por aplicativo e o limite de ditados sem revisão têm precedência. Se o comando tiver seis palavras, por exemplo, escolha um limite inferior a seis. Perguntar, Traduzir e Repetir não expandem atalhos.

## Validação

- **Comando mal transcrito** — em dois [ensaios do Linux com PipeWire](021-linux.md), o Small reconheceu “Inserir meu atalho de testa assinatura.” Antes da correção, o revisor simulado recebeu um pedido do terminal e outro do campo GTK. Depois de recompilar o Prosa, as mesmas duas transcrições foram coladas literalmente, sem expandir o atalho. O revisor recebeu **zero pedidos**.
- **Regressão** — o teste unitário falhou na versão anterior para “testa”. Após a correção, os 11 testes focados no macOS passaram. Os casos cobrem também “testo”, omissão, pontuação, plural e separação de uma palavra em duas. Uma frase como “Vou inserir meu atalho de texto assinatura” continua fora da reserva. O histórico desativa **Repetir** para as tentativas reservadas. O filtro de aprendizado de estilo ignora também tentativas de versões anteriores gravadas como revisadas.

- **Rust** — sete testes focados passaram no binário do Prosa pelo Cargo e em uma compilação isolada do módulo e das funções do fluxo de ditado, com pastas temporárias e SQLite. Cobriram colisões, limites, reabertura, dados corrompidos, falha de gravação, versão desatualizada, terminal, foco, repetição, modo Literal e histórico. Uma cópia temporária foi modificada para guardar a expansão antes do resultado da colagem. O teste de cancelamento detectou o vazamento no banco. A versão corrigida só escreve após a confirmação.
- **Pontuação do comando** — a revisão adicional encontrou uma vírgula que deixava o nome do atalho passar para o revisor. No teste isolado com a implementação anterior, “Inserir meu atalho de texto, endereço pessoal.” falhou na verificação do prefixo reservado. Os seis testes do módulo passaram com a correção. O novo teste cobre pontuação em português, inglês e espanhol, pedido longo demais, nome ausente e frases comuns. A verificação exercita a decisão local, sem chamar um provedor externo.
- **Interface** — em Chromium e WebKit, quatro fluxos por navegador cobriram cadastro pelo teclado, edição, cancelamento da exclusão, remoção confirmada, nomes com acentos e colisões. Os fluxos de uso foram repetidos em português, inglês e espanhol. Nove verificações com axe em janela de 420 × 690 cobriram o formulário, a lista e o diálogo nos três idiomas sem violações ou rolagem lateral. O serviço foi simulado.
- **Voz** — no macOS, cinco arquivos sintéticos foram gerados com a voz Luciana a 160 palavras por minuto e convertidos para WAV mono PCM de 16 kHz. O exemplo `avaliar` usou o modelo Small Q8_0 local na CPU, sem vocabulário extra. Os comandos terminados em “assinatura”, “endereço” e “resposta” preservaram a frase exata. O comando terminado em “site” veio como “Inserir meu atalho de testo site.”. A correspondência estrita bloqueia essa grafia. “Vou inserir meu atalho de texto assinatura depois” permaneceu uma frase comum. São três correspondências em quatro comandos sintéticos e um controle negativo. O ensaio cobre a transcrição e o reconhecimento do prefixo, sem microfone nem colagem em um aplicativo real.
- **Compatibilidade** — a interface compilou e os quatro testes de catálogo da interface passaram. Os dois comandos têm permissões geradas pelo Tauri. A regressão e a análise estática do conjunto são registradas na entrega integrada.

## Como repetir

```sh
cargo test --locked -p prosa --features cli --bin prosa -- snippets only_kept_audio_and_known_selections_can_be_repeated literal_dictations_never_teach_the_style --test-threads=1
npm --prefix ui test -- src/lib/texto.test.ts
npm --prefix ui run build
npm --prefix ui run fluxos
```

Para o ensaio de voz, use a frase inteira no comando `say -v Luciana -r 160 -o exemplo.aiff "Inserir meu atalho de texto assinatura"` no macOS. Converta com `afconvert -f WAVE -d LEI16@16000 -c 1 exemplo.aiff exemplo.wav`. Execute `cargo run --release -p prosa-local --example avaliar -- "$PROSA_TEST_MODEL" exemplo.wav` com o modelo Small Q8_0. A versão do sintetizador e do motor pode alterar as grafias reconhecidas.
