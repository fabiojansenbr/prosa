# 3.4 · Edição por voz

[Critérios](../../specs/011-edicao.md) · [Interpretador e testes](../../crates/prosa/src/edit.rs) · [Entrega](../../crates/prosa/src/pipeline.rs) · [Frases e transcrições](011-audio.json)

- Falar sobre uma ação pode soar como uma ordem → o interpretador local só atua em **Perguntar**, com um prefixo reservado. O modo Ditado preserva a frase como texto. Uma pergunta comum segue o fluxo habitual, que pode incluir IA.
- Selecione o trecho no editor e diga **Editar texto, apagar ontem**, **Editar texto, substituir hoje por amanhã**, **Editar texto, criar lista** ou **Editar texto, nova linha antes de depois**. A variante **Prosa editar** aceita também **abrir parágrafo antes de**. O comando em inglês começa por **Prosa edit**. Há gramática em espanhol.
- Uma mesma frase pode aparecer em dois campos → a confirmação verifica o identificador do campo, a posição, a seleção, a janela e o aplicativo. Recusa terminal, seleção não verificável, texto vazio, mudança de foco, trecho ambíguo, perda de áudio ou comando repetido a partir do histórico. O limite é de 32 KiB por texto.
- Um desfazer genérico poderia alterar outra ação → para **Editar texto, desfazer**, selecione todo o resultado da última edição na mesma posição do mesmo campo em até dois minutos. O Prosa mantém um único registro em memória. O histórico segue a retenção configurada.

## Ensaio em 28/12/2026

No macOS com Apple M2, o comando `say -v Luciana -r 160` produziu voz sintética. A conversão usou `afconvert -f WAVE -d LEI16@16000 -c 1`. O [avaliador](../../crates/prosa-local/examples/avaliar.rs) de produção disponível localmente processou os WAVs inteiros em português, na CPU, com Small Q8_0 e sem vocabulário extra.

O primeiro conjunto com “Prosa editar” perdeu o prefixo exato em 5 de 5 casos. A segunda formulação, com “Editar texto,” e pausa, produziu os cinco comandos esperados. Três frases comuns permaneceram fora da gramática. Houve também mudanças nos exemplos de substituição e parágrafo entre as rodadas. A amostra orienta a escolha dos exemplos, sem estimar acerto geral. As transcrições entram em testes do interpretador. O avaliador não executa a colagem.

O ensaio Linux em barramento D-Bus privado verificou seleção Unicode, cursor e recusa de dados protegidos, mudança de seleção, elemento somente leitura, processo diferente e serviço travado. O Windows recebeu verificação cruzada do código de UI Automation. A interação de ponta a ponta com editores reais segue na [matriz](021-plataformas.md).

## Correções de revisão

- A seleção podia mudar enquanto o Prosa aguardava a liberação de uma tecla → os três adaptadores verificam o campo novamente depois de preparar o clipboard. O teste de recusa tardia e a simulação Linux cobrem essa janela.
- Uma seleção primária antiga podia ser associada a um comando recusado → o histórico aguarda a identificação de uma pergunta comum para guardar uma seleção sem identidade de campo. Em comandos reconhecidos, o resultado só entra no histórico após colagem confirmada.
- O mesmo campo pode ser reaproveitado em outro documento → desfazer exige também o título original. Alterar o título ao salvar o documento pode invalidar o desfazer. Se o aplicativo não distingue documentos com o mesmo título e campo, o Prosa não pode inferir a troca.
- A pontuação da fala podia remover o sinal de “−5” ou o ponto de “.env” → os testes usam “Valores -5 e 5” e “Abra .env ou env” para conferir a ocorrência alterada.

[Resultados da integração e verificações pendentes](fases-3-a-5.md)
