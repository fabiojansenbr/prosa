# Em desenvolvimento

Estas notas descrevem o código em desenvolvimento. A disponibilidade nos instaladores e os resultados dos testes por plataforma ainda precisam ser confirmados.

**Antes de testar**, encerre o Prosa e copie as [pastas de preferências e dados](../INSTALACAO.md#privacidade). Proteja a cópia, que pode conter áudio e texto sem criptografia. Para voltar à versão anterior, feche o app, preserve o perfil de teste à parte e restaure a cópia feita antes da migração.

## Ditado e edição

- Se a revisão trocar um dígito de “código zero sete” ou retirar o símbolo de “10 %”, o Prosa [preserva o ditado original](../evidencias/033-revisao.md). A revisão completa pode escrever “07”. Tanto a leve quanto a completa podem ajustar o espaço em “10%”.

- No Mac, se outra cópia for detectada antes da colagem ou se um formato da cópia anterior estiver indisponível, o Prosa [interrompe a colagem](../evidencias/031-colagem.md). O ditado fica disponível no cartão.

- Se você falar mais alto depois de um ditado em voz baixa, o Prosa [reduz o reforço](../evidencias/030-ganho.md) nos picos. Quando o ganho aprendido poderia distorcer o som, o Prosa volta à gravação original para concluir o texto. Essa etapa pode levar mais tempo.

- No Windows, o Prosa usa uma janela invisível para gravar o texto na área de transferência. Se identificar outra cópia antes do atalho, interrompe a colagem. Antes de restaurar o texto anterior, verifica novamente se a cópia é a sua. A [verificação em Windows](../evidencias/029-windows.md) ainda está pendente.

- O motor local distingue [uma leitura interrompida de uma falha no cálculo seguinte](../evidencias/028-cancelamento.md). Isso evita que um problema do dispositivo logo após um cancelamento passe despercebido.

- Se você começar a falar enquanto o modelo local abre na CPU, o Prosa pode [antecipar o primeiro ditado](../evidencias/026-primeiro-ditado.md). Quando o aquecimento é abreviado, a sugestão de trocar para um modelo mais leve por lentidão fica indisponível até a próxima abertura completa.

- Se o **Preciso** reconhecer o mesmo código várias vezes em um trecho curto, ele pode voltar ao áudio para conferir quantas vezes você o disse. A [releitura](../evidencias/025-releitura.md) só se aplica a trechos formados por “código” e os mesmos quatro a seis algarismos. Essa etapa leva tempo e pode ser pulada sob carga. Confira os números antes de usá-los.

- No Linux, o Prosa libera os recursos do Vulkan antes de encerrar o processo. A mudança trata uma falha ao sair observada com uma RTX 5070 Laptop.
- No Sway e no Hyprland, o Prosa confere o texto da área de transferência antes de colar. Se outro aplicativo tiver trocado a cópia, o Prosa interrompe a colagem.
- Em **Dicionário → Pacotes de vocabulário**, confira os termos por área e idioma. **Instalar** habilita a lista local. Os provedores configurados podem receber os termos ativos. **Desinstalar** preserva suas palavras e correções.
- Selecione uma frase, use **Perguntar** e diga “Editar texto, substituir hoje por amanhã”. Consulte **Estilo → Edição por voz** para apagar trechos, criar listas e abrir parágrafos. Para desfazer a última edição, selecione todo o resultado na mesma posição, no mesmo campo e na mesma janela em até dois minutos e use **Perguntar** com “Editar texto, desfazer”.
- Em **Estilo → Atalhos de texto**, salve uma assinatura. Use **Ditar** e diga “inserir meu atalho de texto assinatura”. A expansão insere texto simples fora de terminais e respeita o modo Literal e o limite de **Entregar sem a IA**. Se a transcrição começar com “inserir meu atalho de” e errar o restante do comando, a frase permanece literal e não segue para a revisão por IA.
- No **Histórico**, clique numa palavra sublinhada pelo Whisper local. Confira se quer ensinar a correção ao dicionário antes de escolher a grafia. O texto já colado fica intacto. Use **Desfazer correção** antes de outras alterações.

No Linux, Windows e macOS, os recursos de acessibilidade precisam identificar o campo e a posição do cursor ou da seleção. O processamento é local após a transcrição. **Repetir** não executa esses comandos. O provedor de áudio e a retenção do histórico continuam valendo. Se o prefixo for transcrito incorretamente, **Perguntar** pode enviar o trecho selecionado ao modelo. Confira os [requisitos da seleção e os exemplos de uso](../INSTALACAO.md#ditado-e-edição-em-desenvolvimento).

## Assistente

- Ao desligar o microfone durante uma reunião, o Prosa conclui a última fala já recebida sem esperar o fim da sessão. O áudio do sistema continua ativo. Se você optou por guardar o áudio, o último trecho aceito do microfone também segue para a gravação.

- No macOS 13+, **Ouvir apenas um aplicativo** abrange todas as abas e janelas dele. Linux e Windows capturam a saída escolhida por inteiro. Avise os participantes e obtenha autorização. O microfone é independente do mudo da chamada.
- Com o microfone ligado, o Prosa tenta reduzir o eco localmente. O [filtro de reuniões](../evidencias/017-eco-r8.md) usa menos CPU para localizar a cópia da voz do alto-falante. Use fones e confira falas sobrepostas. Se ativou **Agrupar vozes do sistema (experimental)**, use **Transcrição → Corrigir voz** para trocar um rótulo. Renomear a voz afeta todo o grupo na sessão.
- Confirme a pasta e use **Buscar na base** ou **Sugerir resposta**. A busca local reconhece alguns termos equivalentes em português, inglês e espanhol. Em **Ver fontes**, confira as citações de cada afirmação e compare versões divergentes.
- Em **Conversa**, compare decisões com até quatro outras sessões do projeto. **Guardar seleção** mantém referências locais por 7, 30 ou 90 dias, respeitando o prazo das sessões. Perguntar pode enviar trechos à IA. Excluir a memória preserva sessões e conversas.
- Em **Resumo → Próximos passos**, revise a tarefa e as falas que confirmam responsável e prazo. Confira a prévia e salve um arquivo `.ics` por tarefa. A importação é manual.

Veja [como escolher a origem, revisar as fontes e controlar o que fica salvo](../MODO-ASSISTENTE.md).
