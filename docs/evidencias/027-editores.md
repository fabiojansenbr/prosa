# 5.1 · Edição e proteção de campos na R9

[Checklist por sistema](../../specs/021-plataformas.md) · [Resultados e somas](027-editores.json) · [Matriz de plataformas](021-plataformas.md)

Em 29/12/2026, repetimos os testes com os aplicativos da R9, base 0.3.1. O complemento acrescenta testes, evidências e um diagnóstico isolado de Windows. Os aplicativos de Linux e macOS permanecem iguais. Mantivemos o item 5.1 aberto.

- [x] **Writer no Omarchy** → em duas rodadas, o conteúdo dos 12 documentos salvos correspondeu ao esperado, inclusive nas tentativas recusadas.
- [x] **Atalho no GTK 4** → começar em senha ou mudar para ela durante a fala impediu a expansão. O campo protegido permaneceu intacto.
- [x] **Desfazer** → o Writer restaurou o original com um Ctrl+Z. O campo GTK 4 precisou de dois.
- [x] **AppKit no Mac** → em dez repetições, o editor oculto restaurou o texto e a área de transferência privada. O teste forneceu a verificação de foco.
- [x] **Compilação do diagnóstico Win32** → o pacote de validação inclui um editor de teste x64 e um gerador de configuração do Windows Sandbox.
- [ ] Executar o editor e o aplicativo completo no Windows, testar outros aplicativos no Mac com as permissões necessárias e conferir os dispositivos e atalhos físicos.

## LibreOffice Writer

O agente do Omarchy usou LibreOffice 26.8.3.1, GTK 3, Sway 1.12 e PipeWire 1.6.12 em dois contêineres x86_64 sem rede externa, cada um com perfil descartável. O motor Small Q8_0 em CPU usou duas threads. As gravações sintéticas entraram por `PROSA_TEST_WAV`. A segunda rodada desativou a exibição de texto parcial. [O motor ainda pode transcrever durante a gravação](../../crates/prosa/src/pipeline.rs).

| Operação | Texto ao vivo ligado | Desligado | Conteúdo salvo |
| --- | ---: | ---: | --- |
| Substituir “hoje” por “amanhã” | 342,35 ms | 338,96 ms | Vou amanhã |
| Desfazer por voz | 210,90 ms | 256,21 ms | Vou hoje |
| Mudar a janela para o terminal | 85,30 ms | 129,31 ms | Vou hoje |
| Reduzir a seleção para um caractere | 211,55 ms | 84,22 ms | Vou hoje |
| Expandir o atalho de assinatura | 296,58 ms | 340,22 ms | Assinatura confirmada |
| Ctrl+Z no Writer | Sem medição | Sem medição | Vou hoje |

Cada tempo mede uma única espera entre o retorno de `stop` e a observação de `idle`. A leitura do campo via AT-SPI e o salvamento vieram depois. Esses tempos não medem a latência até a colagem.

Na conferência no Mac, validamos as 33 somas do arquivo recebido, comparamos os dois executáveis com os extraídos do pacote e lemos o XML dos 12 documentos FODT. Os dez registros de histórico exportados confirmaram seis entregas e quatro recusas com resultado vazio. O revisor de teste recebeu zero pedidos.

Os dois registros do Prosa mostraram, cada um, dois avisos GTK de `gtk_widget_get_scale_factor` e 13 mensagens `whisper_encode: failed to eval`. O primeiro contém 30 interrupções por `encoder_begin_callback` e o segundo, 29. Não houve divergência nos documentos nem nos resultados finais. A [investigação da R10](028-cancelamento.md) reproduziu os avisos da bandeja em um programa mínimo e separou cancelamento de falha no motor. Os registros da R9 não permitem classificar cada ocorrência individualmente.

## GTK 4 em Sway

Executamos o [roteiro de proteção](../../scripts/e2e-linux/README.md#campo-de-senha-e-desfazer) no pacote Arch x86_64 emulado no M2, com PipeWire 1.6.12, duas threads, Small Q8_0 e um WAV de teste. O primeiro ensaio exigia restauração completa com um Ctrl+Z e falhou. O campo ficou vazio. Passamos a verificar o estado intermediário e a contar as ações de desfazer. O segundo Ctrl+Z restaurou “Ação 🍋 hoje”. Nenhuma mudança no aplicativo foi necessária.

A rodada final passou nos quatro casos. O controle positivo acionou F8 no teclado virtual e expandiu a assinatura. As duas tentativas em senha tiveram a mesma transcrição do controle, erro de destino no histórico e resultado vazio. Conferimos o foco durante a gravação e antes de soltar F8. Um evento de alteração em `Gtk.PasswordEntry` deixaria uma marca persistente. No fim, a digitação de um caractere de teste confirmou que o detector funcionava. O roteiro não leu o conteúdo protegido.

O terminal permaneceu intacto, o conteúdo final da área de transferência coincidiu com o anterior e não houve pedido de revisão válido. O teste não monitora cada estado intermediário da área de transferência. A cobertura se limita ao atalho local nesse campo do GTK. A regressão de [comandos locais](../../scripts/e2e-linux/README.md#comandos-locais-e-edição) passou nos sete casos em outra sessão.

## Limites por sistema

O [ensaio do Mac](021-editor-mac.md) executou a função de entrega dentro de uma janela invisível. Faltam a leitura entre aplicativos e o envio de teclas reais. Para a captura por aplicativo, a consulta de permissão prévia devolveu código 3. Repetimos apenas os testes offline da ponte, dos sete casos de ciclo e dos 23 controles do detector.

O [diagnóstico de Windows](021-editor-windows.md) usa um recorte compilado de forma cruzada. Falta executar o controle em Windows, compilar e testar o aplicativo completo e fazer o [ciclo de instalação](024-windows.md). Os testes de microfone e eco em sala continuam adiados. As [metas do piloto](025-metas.md) continuam separadas da contagem de itens do plano.
