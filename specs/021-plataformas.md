---
status: in_progress
depends: [005, 007, 011, 016, 017]
---

# 021 · Matriz de plataformas

[Resultados de 5.1](../docs/evidencias/021-plataformas.md)

- [x] Identificar ambientes disponíveis, arquitetura e limites de cada ensaio.
- [x] Distinguir hardware detectado, simulação, compilação cruzada e execução nativa.
- [ ] Repetir o [ensaio de voz](../docs/evidencias/ensaio-microfones.md) em cada plataforma. Registrar a última sílaba, o perfil da entrada e o cancelamento.
- [x] Conferir CPU e Metal no M2 e CPU e as duas GPUs Vulkan no Omarchy. Registrar escolha efetiva e retorno à CPU.
- [x] Reproduzir a falha de encerramento ao abrir Vulkan e repetir os dois testes de saída na CPU, Intel e NVIDIA do Omarchy.
- [x] Preparar o [comparador offline de CPU e GPUs](../docs/evidencias/032-windows.md) e conferir a recusa quando o motor muda da GPU para a CPU durante a leitura.
- [ ] Repetir a mesma entrada em CPU e GPUs disponíveis no Windows nativo.
- [x] Verificar edição, desfazer, troca de foco e de campo, atalhos e recusa no terminal em sessão Linux descartável.
- [x] Conferir seleção, substituição por ditado, arquivo salvo, Ctrl+Z, cancelamento e troca de janela no [Writer em sessão isolada](../docs/evidencias/025-wayland.md#libreoffice-writer).
- [x] Conferir o [pacote R9 no Writer e no GTK 4](../docs/evidencias/027-editores.md) com troca de seleção, campo de senha, F8 e desfazer nativo em perfis virtuais.
- [x] Comparar o [registro da bandeja da R10](../docs/evidencias/028-cancelamento.md) com e sem observador D-Bus no Sway virtual do Omarchy. Conferir o cancelamento e a igualdade entre arquivo e fluxo nas GPUs Intel e NVIDIA.
- [x] Testar [seleção, foco e desfazer no AppKit](../docs/evidencias/021-editor-mac.md) em janela invisível com área de transferência privada.
- [x] Interromper a [colagem no Mac](../docs/evidencias/031-colagem.md) se uma nova cópia for detectada. Preservar a cópia mesmo com texto idêntico e recusar o empréstimo se faltar um formato.
- [x] Compilar o [Prosa completo e o editor para Windows x64](../docs/evidencias/029-windows.md) e simular cancelamento, cópia concorrente e falha de gravação.
- [x] Compilar o [diagnóstico isolado do editor Windows](../docs/evidencias/021-editor-windows.md) e conferir o gerador da configuração do Windows Sandbox.
- [ ] Executar o diagnóstico no Windows e comparar a entrega do aplicativo completo com o resultado do controle.
- [ ] Em editores de teste, confirmar atalho, seleção, colagem e desfazer. Trocar de campo e de janela durante a fala e verificar que não há entrega. Recusar campos protegidos e terminais para comandos locais.
- [ ] Com duas fontes distintas, validar isolamento onde houver suporte, interrupção do aplicativo, pausa e eco com caixa de som.
