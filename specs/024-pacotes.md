---
status: in-progress
depends: []
---

# 024 — Instalação, atualização e reversão de pacotes

Item [5.4 do PRD](../docs/PRD-evolucao-do-prosa.md). Ensaiar as operações de distribuição com versões distinguíveis e dados sintéticos. Separar os resultados do gerenciador de pacotes, da troca manual do aplicativo e do atualizador experimental. A decisão de publicar fica fora do ensaio.

## Critérios de aceite

- **AC-024-01** Partir de uma instalação vazia, comprovar a versão e os arquivos instalados, personalizar o perfil, atualizar e voltar à primeira versão. Conferir o conteúdo do perfil depois de cada transição. Nunca usar o perfil do operador.
- **AC-024-02** No Arch, executar a montagem do pacote e o instalador do projeto em ambiente descartável. Uma soma incorreta, uma repetição e uma tentativa de retrocesso pelo instalador devem falhar sem substituir a versão ativa. Testar a reversão explícita pelo gerenciador.
- **AC-024-03** No macOS, conferir o conteúdo do aplicativo e do arquivo de atualização, a integridade após a troca e a restauração do aplicativo anterior. Rejeitar um arquivo danificado antes da troca.
- **AC-024-04** Distinguir execução nativa, emulação, substitutos e verificações de metadados. Registrar os comandos, os limites por plataforma e os casos pendentes, incluindo Windows. Sem rede externa, elevação no host, interface, áudio, publicação ou uso de chaves reais.

## Checklist

- [x] Definir resultados observáveis, erros e limites.
- [x] Executar a sequência e os controles negativos com pacotes de teste no Arch e macOS.
- [x] Conferir a restauração do Assistente e o manifesto de atualização com dados sintéticos.
- [x] Repetir [troca e reversão no Arch ARM](../docs/evidencias/031-colagem.md) com dois pacotes locais da mesma versão, conferindo o conteúdo instalado e os marcadores de perfil.
- [x] Comparar os pacotes publicados com as somas e a chave pública do projeto. Repetir o ciclo com os executáveis 0.3.0 e 0.3.1 no Arch emulado e no macOS.
- [x] Inspecionar os dois NSIS e preparar a automação em ambiente Windows descartável.
- [x] Incluir biblioteca e modelo no [perfil simulado](../docs/evidencias/024-windows.md), testar perda, alteração e redirecionamento das pastas.
- [x] Reunir os dois NSIS, o manifesto e o [preparador portátil do Sandbox](../docs/evidencias/032-windows.md). Conferir os arquivos e o XML sem iniciar os instaladores.
- [ ] Executar os NSIS no Windows e validar os artefatos finais da próxima versão nos sistemas de destino.
- [x] Registrar versões, comandos, resultados e lacunas por plataforma.
- [x] Conferir a integração e revisar de forma independente.

[Resultados e limites](../docs/evidencias/024-pacotes.md)
