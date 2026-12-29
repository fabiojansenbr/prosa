# Revisão e perfil de voz · 2.7 e 2.9

[Plano](../PRD-evolucao-do-prosa.md) · [Critérios](../../specs/007-preferencias.md)

## Revisão leve

Em 28/12/2026, o teste `ready_sentence_skips_only_an_opted_in_light_review` contou chamadas de revisão com o limite curto antigo desativado. “Vamos encaminhar o relatório para a equipe.” só dispensou a chamada quando a opção foi ligada em modo leve. Regra por aplicativo, estilo ativo, grafia aprendida, dígitos, repetições, comandos de formatação e sinais de autocorreção mantiveram a chamada. O resultado dispensado é literal e não ensina estilo.

A regra conservadora procura uma inicial maiúscula, de duas a 15 palavras compostas por letras e um único sinal final. Os indícios de hesitação e formatação vêm de uma lista em português, inglês e espanhol. A heurística pode deixar passar uma forma de correção desconhecida. Traduzir e Perguntar têm caminhos próprios. O limite antigo para ditados curtos continua independente.

## Adaptação opcional

- Com a opção desligada, usa-se o comportamento anterior. Com a opção ligada, um ditado colado sem perdas fornece medidas se tiver pelo menos três palavras, um segundo e 20 quadros de voz de 20 ms. Pausas internas de 400 ms ou mais e ritmo abaixo de 1,8 palavra por segundo podem acrescentar 35 ms cada à margem de 150 ms. Silêncio confirmado ainda permite encurtar a espera.
- Os testes simularam entradas “fone” e “mesa”, separando ganho e espera. Exercitaram ausência de fala suficiente, reforço desligado, redefinição e resultado atrasado. A sessão guarda até oito identificadores de entrada e seus ajustes, sem áudio ou transcrições. A entrada padrão do sistema conta como uma só. Para separar microfones é preciso escolhê-los pelo nome.
- Fluxos simulados verificaram ativação explícita, redefinição e desativação. As inspeções de tela em português, inglês e espanhol exercitaram os controles em temas claro e escuro. O teste de contraste inicialmente ignorado passou na segunda execução com os [24 temas do Omarchy](https://github.com/basecamp/omarchy/tree/6975405882b5fd164c356181597c01a80fd20bfa/themes).

**Validação física pendente.** Não houve gravação física em macOS, Windows ou Linux. Em cada sistema comparar as mesmas falas em um fone e um microfone de mesa, com e sem pausas, voz baixa, reforço ligado e desligado. Alternar as entradas e redefinir os perfis. Conferir ganho, clipping, preservação da última palavra e tempo até a colagem. O item 2.9 continua aberto.

## Correções da revisão independente

- Um teste novo falhou com “A reunião será daqui a três dias.” O filtro agora preserva a revisão para números por extenso reconhecidos e instruções de formatação como “Escreva o título todo em maiúsculas.” Há exemplos de chamada obrigatória em português, inglês e espanhol.
- A comparação com três segundos e nove palavras mostrou que a pausa acrescenta 35 ms sem mudar o ritmo. Com quatro palavras, o ritmo lento acrescenta outros 35 ms. As quatro margens esperadas são 150, 185, 185 e 220 ms.
- Quando o microfone escolhido está ausente, o substituto recebe ganho inicial neutro e margem normal. Ele não reutiliza nem atualiza o perfil da entrada ausente. A confirmação tardia também preserva essa proteção. Escolher explicitamente a entrada padrão continua permitindo o perfil dela.

Uma verificação adicional revelou que “Coloque todo o texto em caixa alta.” ainda podia dispensar a revisão. Agrupamos as expressões de edição e formatação por idioma. O teste agora exige chamada de revisão também para caixa alta e baixa, linhas, parênteses e comandos equivalentes em inglês e espanhol. Frases simples como “Vamos encaminhar o relatório para a equipe.” continuam elegíveis quando a pessoa ativa a opção. A lista de expressões é finita e pode deixar passar comandos pouco comuns.
