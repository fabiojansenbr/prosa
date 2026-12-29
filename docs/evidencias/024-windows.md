# 5.1 e 5.4 · Windows x64

[Critérios de instalação](../../specs/024-pacotes.md) · [Matriz](021-plataformas.md) · [Inspeção offline](../../scripts/ensaio-pacotes-windows.py) · [Ensaio nativo](../../scripts/ensaio-pacotes-windows.ps1)

A [R14](032-windows.md) reúne os dois instaladores e gera a configuração no computador de destino, sem exigir Python no Windows.

## Resultado em 28/12/2026

No macOS arm64, inspecionei as duas distribuições Windows disponíveis localmente. A versão 0.3.1 é a base publicada do projeto. Os pacotes não incluem as mudanças locais das fases 1 a 5.

| Distribuição | SHA-256 do instalador NSIS | Prosa extraído em memória |
| --- | --- | --- |
| 0.3.0 | `b5a688bd1a39f45aee1ff12f7516b0695959f7c6f2bdcae5cf120109f5de17a7` | 70.125.568 bytes, x64, versão 0.3.0 |
| 0.3.1 | `7f32f13403070850d588a3c8fba28b47a601365402f9e71d6ed3d7788be9a03e` | 70.128.128 bytes, x64, versão 0.3.1 |

- Conferi o instalador e o manifesto contra as somas de cada distribuição, a URL de `windows-x86_64` e a correspondência da assinatura no manifesto com o arquivo de assinatura. O verificador local de distribuição, baseado em `minisign-verify`, validou os dois pacotes e a versão assinada com a chave pública do [atualizador](../../crates/prosa/tauri.conf.json). O roteiro novo usa os SHA-256 já conferidos para restringir a entrada às duas versões acima.
- O iniciador NSIS é PE32. A descompressão LZMA em memória permitiu conferir o executável PE x64 interno pelo cabeçalho e pelo campo FileVersion. As licenças de Prosa, terceiros e whisper.cpp conferiram byte a byte com a árvore atual.
- A geração da configuração de teste passou em pasta com espaços, acento e `&`. O XML expôs apenas as quatro entradas necessárias em pasta de leitura, sem rede, área de transferência, entrada de áudio ou vídeo. No PowerShell 7.6.5, a conferência das entradas válidas passou. Controles negativos recusaram execução fora do ambiente descartável, versões invertidas, falta de uma licença na lista e troca de um byte no instalador. Tanto o Python quanto o PowerShell detectaram a alteração do pacote. Todos os controles usaram cópias temporárias.
- **Regressão corrigida.** Após a geração da pasta, a troca conjunta de um byte do instalador e de sua soma no JSON passava na conferência do PowerShell. O gerador agora grava no roteiro a soma do manifesto produzido a partir dos dois NSIS conhecidos. O roteiro confere os mesmos bytes antes de ler o JSON. Com o roteiro original preservado, a troca conjunta passou a encerrar com código 1. A proteção depende da integridade do próprio roteiro.
- **Simulação de arquivos no Mac.** Os [controles em PowerShell](../../scripts/ensaio-pacotes-windows-controles.ps1) copiaram os executáveis e as licenças extraídos dos dois NSIS na sequência 0.3.0 → 0.3.1 → 0.3.0. Os quatro marcadores de perfil permaneceram íntegros. Os validadores recusaram 12 alterações isoladas nos quatro arquivos de distribuição, quatro marcadores, três campos do registro e na presença do desinstalador. Recusaram também a troca do instalador com e sem ajuste da soma. Registro e desinstalador foram simulados. Os arquivos foram copiados pelo teste e nenhum executável Windows foi iniciado.
- Não havia um Windows vinculado, emulador ou máquina virtual Windows disponível. Nenhum instalador foi executado no Mac. A execução nativa abaixo continua pendente, inclusive o registro do NSIS, o caminho efetivo da instalação, a atualização, o retorno à versão anterior e a preservação do perfil. O [ensaio de armazenamento](022-estabilidade.md) usa SQLite e mede migração em separado.

## Desinstalador e registro em 29/12/2026

O ensaio anterior aprovou um `uninstall.exe` vazio e aceitou caminhos com uma aspa ausente em `InstallLocation` e `UninstallString`. Agora o roteiro compara o conteúdo do desinstalador com o esperado para cada pacote. Também rejeita aspas incompletas ou repetidas e exige aspas quando o caminho do comando de desinstalação inclui espaços.

O Python reconstruiu os dois desinstaladores em memória a partir do iniciador, da tabela de ícones e do bloco final de cada instalador conhecido. Os dois CRCs internos conferiram. O manifesto inclui o SHA-256 desses bytes, sem depender da versão declarada pela ferramenta de instalação.

| NSIS | Tamanho de `uninstall.exe` | SHA-256 esperado |
| --- | ---: | --- |
| 0.3.0 | 82.308 bytes | `29a796c73af0efcb0859fb6956e61193f5d470162908f6e686465df39226736a` |
| 0.3.1 | 82.308 bytes | `9c75154bcbd6efbe8e8c147e47100f8d779aa5f2ebc7ff79b7b939461cdc1bef` |

Na revisão, o PowerShell aceitou a inserção de U+00AD, U+200B ou U+2060 em cada um dos três campos do registro. A comparação linguística ignorou esses caracteres. A comparação ordinal agora exige a versão exata e permite diferenças de maiúsculas e minúsculas nos caminhos. O controle falhou com o verificador anterior. Após a correção, o roteiro recusou as nove inserções e aceitou os caminhos em maiúsculas.

No Mac com PowerShell 7.6.5, a simulação 0.3.0 → 0.3.1 → 0.3.0 preservou os quatro marcadores e recusou 34 alterações. Foram dois desinstaladores da versão anterior à troca, 19 alterações do registro, nove de arquivos e marcadores, desinstalador vazio ou ausente e duas alterações do instalador. A conferência de entradas passou e o roteiro recusou a instalação fora da sandbox. Os dois [testes de reconstrução](../../scripts/test_ensaio_pacotes_windows.py) passaram com dados sintéticos, inclusive CRC inválido e tabela de ícones incorreta.

A simulação ainda usa cópias dos arquivos e um registro em memória. Falta confirmar no Windows x64 os bytes que o instalador efetivamente grava, as entradas no registro e as operações com os pacotes finais.

## Preservação do perfil em 29/12/2026

Repetimos a simulação no macOS arm64 com PowerShell 7.6.5. Os quatro marcadores permaneceram íntegros na atualização para 0.3.1 e no retorno a 0.3.0. Os [controles](../../scripts/ensaio-pacotes-windows-controles.ps1) recusaram **37 alterações**, incluindo três que o verificador anterior aceitava.

| Alteração simulada | Por que passava | Como o ensaio agora detecta a perda |
| --- | --- | --- |
| Redefinir `atalhos.json` para `[]` | O marcador inicial já era uma lista vazia. | O perfil começa com um [atalho de texto](../../crates/prosa/src/snippets.rs) preenchido. Apagá-lo muda a soma do arquivo. |
| Trocar `atalhos.json` por um link simbólico para o arquivo original | A leitura seguia o link e encontrava os mesmos bytes. | O verificador confere o tipo do arquivo antes de calcular a soma. |
| Trocar a pasta `audio` por um link para a pasta original | O marcador de áudio permanecia acessível pelo mesmo caminho. | O verificador recusa o redirecionamento da pasta, em conformidade com a [verificação do Prosa](../../crates/prosa-core/src/store.rs). |

Os dois testes Python de reconstrução passaram. Em três cópias temporárias do roteiro, retiramos uma correção por vez. Em cada rodada o controle correspondente falhou com código 1. Após restaurar o roteiro, a conferência das entradas passou.

Na simulação em Windows, o controle de pasta usa uma junção e o de link simbólico de arquivo é omitido porque pode exigir privilégios. A verificação dos arquivos continua ativa no roteiro nativo. A contagem de 37 corresponde ao Mac. A junção e o ciclo dos instaladores no Windows x64 ainda precisam de validação. Nenhum NSIS foi executado nesta rodada.

## R11 · Biblioteca e modelos

O [banco do Assistente](../../crates/prosa/src/assistant/library.rs) fica em `assistant/library.sqlite3`. O aplicativo usa a pasta `modelos` para os [arquivos do Whisper](../../crates/prosa-local/src/model.rs). Os quatro marcadores anteriores podiam sobreviver mesmo se uma atualização apagasse essas pastas.

Em 29/12/2026 atualizamos o roteiro para criar também uma biblioteca e um arquivo `modelos/ggml-base-q8_0.bin` com conteúdo sintético. Em PowerShell 7 no Mac, os **seis marcadores** permaneceram iguais após as duas trocas. O controle recusou **43 alterações**. As seis adicionais cobrem, para cada arquivo novo, modificação, remoção e redirecionamento da pasta. Em duas cópias temporárias, omitimos a verificação do arquivo do Assistente ou do modelo. Cada cópia deixou passar a remoção e fez a suíte falhar.

O ensaio de instalação confere caminhos e conteúdo sem abrir o aplicativo. A leitura do banco, a carga de um modelo e a reversão de uma migração precisam de provas próprias. O ensaio do [executável Windows da R11](021-editor-windows.md) usa outra pasta descartável.

## Como repetir

Com Python 3.10 ou posterior, na raiz do projeto, utilize as pastas que contêm os dois instaladores originais `Prosa_0.3.0_x64-setup.exe` e `Prosa_0.3.1_x64-setup.exe`. Para repetir apenas a inspeção em memória, omita `--sandbox`. O comando não baixa arquivos.

```powershell
python scripts/ensaio-pacotes-windows.py C:\pacotes\0.3.0 C:\pacotes\0.3.1 --sandbox C:\ProsaEnsaio
powershell.exe -NoProfile -File C:\ProsaEnsaio\entradas\ensaio.ps1 -ConferirEntradas
```

Para repetir a simulação sem abrir a sandbox, use o PowerShell 7 (`pwsh`) no PATH e execute o comando abaixo. Substitua os caminhos pelas pastas locais das distribuições. O teste usa uma pasta temporária e não altera os originais.

```sh
python3 -B -m unittest scripts/test_ensaio_pacotes_windows.py
python3 -B scripts/ensaio-pacotes-windows.py /pacotes/0.3.0 /pacotes/0.3.1 --controles
```

Na saída, confira os seis marcadores nas duas últimas etapas e a mensagem `OK redefinição dos atalhos e troca de caminhos do perfil recusadas.` O processo deve terminar com código 0 após os controles do instalador. Para testar a detecção de perda dos atalhos em uma cópia temporária dos scripts, troque o conteúdo inicial de `atalhos.json` em `New-ProsaMarkers` por `[]` e repita `--controles`. A simulação deve falhar.

Para a etapa nativa, gere a pasta **no computador Windows x64**, com Windows Sandbox disponível. A pasta de saída deve ser nova. Abra o arquivo `prosa.wsb` gerado e acompanhe o PowerShell dentro da sessão descartável. A preparação usa o caminho absoluto local das entradas. Não transfira o XML gerado em outro sistema. A sessão precisa permitir o script local e ter o WebView2 necessário ao instalador, pois a rede permanece desligada. Uma restrição de execução ou a ausência do runtime impede esta validação.

O roteiro exige a conta da sandbox e recusa instalações existentes. O ciclo silencioso 0.3.0 → 0.3.1 → 0.3.0 confere o SHA-256 do executável, das três licenças e do desinstalador. No registro, compara a versão, o caminho da instalação e o comando de desinstalação. Depois da primeira instalação, cria marcadores nas pastas de preferências e de dados do usuário descartável. A atualização e a reversão devem preservar os seis marcadores. A etapa só passa se a mensagem final confirmar as três operações. A reversão é a reinstalação direta da versão anterior. Se o instalador recusá-la, registre a falha. Feche a sandbox ao final. Nenhum marcador contém histórico ou áudio real, e o ensaio não valida a leitura de um banco migrado pelo aplicativo antigo.
