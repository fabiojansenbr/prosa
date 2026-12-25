# Como ligar o `prosa-local` ao Prosa

A crate transcreve com o Whisper dentro do próprio processo, na placa de vídeo quando há uma, e
enquanto a pessoa fala. Ela não depende do resto do Prosa.

O lado Rust dos passos 1 a 5 já está escrito em `integracao.patch`, feito sobre o commit `fae79f4`.
Aplicado numa cópia limpa com os comandos abaixo, passou no clippy e nos testes de toda a área de
trabalho, num Mac. A interface (passo 6) e os pacotes (passo 7) estão só descritos.

    cp -R CAMINHO/prosa-local crates/
    mv crates/prosa-local/integracao.patch /tmp/ && rm crates/prosa-local/Cargo.lock
    perl -0pi -e 's/# Área de trabalho própria.*?\[workspace\]\n\n//s; s/\n\[profile\.release\].*//s' \
      crates/prosa-local/Cargo.toml
    git apply --3way /tmp/integracao.patch
    cargo test --locked --workspace

## 1. Área de trabalho

- Copie a pasta para `crates/prosa-local` e apague do `Cargo.toml` dela as seções `[workspace]` e
  `[profile.release]`: as da raiz já valem. Apague também o `Cargo.lock` dela.
- Na raiz, inclua `crates/prosa-local` em `members` e `prosa-local = { path = "crates/prosa-local" }`
  em `[workspace.dependencies]`. `prosa-core` e `prosa` passam a depender dela.
- `vendor/whisper.cpp` é a versão 1.9.6 com quatro mudanças pequenas, explicadas em
  `vendor/whisper.cpp/PROSA.md`. Para atualizar, refaça-as sobre a versão nova.
- Para desenvolver sem placa nem Vulkan: `cargo build -p prosa-local --no-default-features`. O recurso
  `cuda` é opcional, só para um pacote à parte: exige o CUDA Toolkit e não foi compilado nem testado.

## 2. `prosa-core`: o motor e o `stt`

Arquivo novo `src/local.rs`. Ele guarda um motor só para o app inteiro e o abre de novo quando muda o
modelo, o aparelho ou o tempo de descanso.

| Função | Para quê |
|---|---|
| `set_dir(pasta)` | uma vez, ao abrir o app: `paths::data_dir().join("modelos")` |
| `chosen(&cfg)` | modelo que será usado: o escolhido ou, sem ele, o mais preciso já baixado |
| `engine(&cfg)` | o motor pronto; bloqueia enquanto o modelo abre |
| `release()` | devolve a memória |
| `Live::start(&cfg, palavras, parcial)` | transcrição que acompanha a gravação |

`SttConfig` ganha dois campos, e `Config` um. Todos têm valor padrão, então arquivos antigos continuam
valendo.

| Campo | Padrão | Significado |
|---|---|---|
| `stt.model` (já existe) | vazio | `id` do catálogo quando `kind` é `local` |
| `stt.local_model_path` (já existe) | vazio | arquivo próprio, para quem já tem um |
| `stt.local_device` | vazio | `id` do aparelho; vazio escolhe o melhor, `cpu` não usa a placa |
| `stt.local_idle_minutes` | 30 | minutos sem uso até sair da memória; 0 mantém sempre |
| `live_text` | falso | texto na faixa durante a fala |

Em `stt.rs`, `local()` passa a chamar o motor com o WAV inteiro. É o caminho de repetir um item do
histórico, de `test_stt` e da reserva quando a transcrição ao vivo falha. `finish_live()` é o final do
caminho ao vivo. O patch tira o que era só do programa externo: `run_cli`, `ask_server`,
`local_server`, `is_whisper_server`, `TempFile` e os testes deles.

O dicionário entra pelas `words` da crate, que monta o texto de contexto. Não passe por
`whisper_prompt`. Só cabem uns 140 tokens de palavras: mande as mais importantes primeiro.

## 3. `capture.rs`: áudio durante a gravação

- `Shared.samples` vira `Heard { pcm, feeder, closed }`. `Shared::push` continua igual e, no fim,
  entrega o bloco novo ao `feeder`, com o mesmo cadeado que já segura.
- `Capture::tap()` devolve um `Tap`. `Tap::attach(feeder)` manda de uma vez o que já foi gravado e liga
  o ouvinte. Assim o microfone abre na hora, mesmo que o modelo ainda esteja abrindo, e nada se perde,
  nem se a pessoa soltar a tecla antes disso.
- `Feeder::push` só copia o bloco para uma fila. Medido nos 197 ditados da seção 8, o pior bloco
  de cada um levou 72 µs na mediana e 0,5 ms em 95% deles. Um único passou disso de longe (49 ms), com o
  computador ocupado; a thread de áudio do sistema tem prioridade maior que a do teste.

## 4. `engine.rs` e `pipeline.rs`: do começo ao fim do ditado

1. `Engine::start`: logo depois de `Capture::start`, `pipeline::listen(&app, &cfg, capture.tap())` cria
   uma thread que abre o motor (se preciso), começa a transcrição e liga o `Tap`. Na nuvem devolve `None`.
2. `Recording.live` guarda essa thread. Largar o valor cancela, então `discard` não muda.
3. `compose` espera a thread e chama `stt::finish_live`. `Cancelled` e `NoSpeech` são a resposta final.
   Qualquer outro erro, ou `None`, cai na transcrição do WAV inteiro.
4. `TAIL` (150 ms) pode ficar. O motor adianta o texto a partir de 60 ms de silêncio, então essa espera
   não se soma inteira à do Whisper.

`audio::speech` continua valendo para a decisão de "não ouvi nada" e para o WAV do histórico. O motor
recebe o áudio cru e cuida do próprio ganho e silêncio.

## 5. App: abrir, trocar e baixar

- `App::open_local()` abre e aquece o modelo numa thread. Chame ao iniciar e quando `stt` mudar. Se a
  transcrição passou para a nuvem, ela solta a memória.
- Comandos novos em `commands.rs`, `main.rs`, `build.rs` e `capabilities/principal.json`:

| Comando | Devolve |
|---|---|
| `local_status` | `{ models: [{ id, name, note, size, memory, licence, installed, recommended, chosen }], devices: [{ id, name }], device }` |
| `local_download({ id })` | volta quando terminou; o progresso vem no evento `download` |
| `local_download_cancel` | para e guarda o que já chegou |
| `local_delete({ id })` | apaga o arquivo |

- Eventos: `download` `{ id, done, total }` em bytes, e `partial` `{ text }` com o texto até agora.
- O download só dá o nome final ao arquivo depois de conferir o SHA-256, e continua de onde parou.
  Antes de começar, avise se faltar espaço: a crate só descobre ao gravar.

## 6. Interface

**`lib/api.ts`**: os três campos novos em `Config`, os quatro comandos em `Commands`, os eventos
`download` e `partial`, e os mesmos em `mock.ts`.

**Modelos (`Provedor.svelte`, trecho `p.kind === 'local'`)**. No lugar dos campos de arquivo e de
`whisper-server`:

- a lista de `local_status().models`, com nome, frase, tamanho e memória. O recomendado vem marcado.
  Cada linha tem Baixar, a barra com Cancelar, ou Usar e Apagar;
- "Rodando em Apple M2" ou "Rodando no processador", por `device`;
- um seletor "Onde rodar": Automático, cada aparelho, Só o processador;
- "Soltar a memória depois de": 5, 30 ou 60 minutos, ou nunca;
- a chave "Mostrar o texto enquanto falo" (`live_text`);
- "Usar um arquivo meu", recolhido, para `local_model_path`;
- o aviso de idioma continua, com outro motivo: fixar o idioma evita erro em frases curtas.

Ao escolher um modelo, grave `stt.model` com o `id`.

**Boas-vindas, passo Transcrição**: a opção local vem primeiro, com um botão só: "Baixar o modelo
recomendado (874 MB)". O download segue em segundo plano e não prende o passo seguinte. O passo
Prática só libera quando o modelo estiver pronto. Se `Engine::warm_up()` devolver mais de 700 ms em
`five_seconds`, ofereça `Model::lighter()`.

**Faixa**: com `live_text`, ouça `partial` e mostre o fim do texto no lugar da onda, numa linha só,
cortado à esquerda (`direction: rtl` não serve, por causa da pontuação: use `justify-content: flex-end`
com `overflow: hidden`). Limpe no evento `state` seguinte. O texto parcial muda: o motor relê trechos
com mais contexto. Por isso ele é só visual, nunca é colado, e não deve ser anunciado por leitor de
tela. Dê à janela `faixa` a permissão de ouvir eventos, que ela já tem.

**`providers.ts` e textos**: "Neste computador" deixa de pedir programa instalado. Tire as menções a
`whisper-cli` e `whisper-server` da interface e do guia.

## 7. Pacotes

| Sistema | Para compilar | Para usar |
|---|---|---|
| Arch | `cmake clang` (já estão), `shaderc vulkan-headers spirv-headers` | nada obrigatório; com placa, `vulkan-icd-loader` e o driver |
| Windows | CMake e Visual C++ (já estão), Vulkan SDK 1.4 | nada; `vulkan-1.dll` vem com o driver de vídeo |
| macOS | CMake e as ferramentas do Xcode | nada |

O programa não é ligado ao Vulkan: procura a biblioteca ao abrir e, sem ela, usa o processador. Não
ponha `vulkan-icd-loader` em `depends`.

**`packaging/aur/PKGBUILD`**

    makedepends=(cargo clang cmake nodejs npm shaderc spirv-headers vulkan-headers)
    optdepends: tire 'whisper-cpp' e inclua
      'vulkan-icd-loader: transcrição local na placa de vídeo'
      'vulkan-radeon: o mesmo, para placas AMD'
      'vulkan-intel: o mesmo, para vídeo Intel'
      'nvidia-utils: o mesmo, para placas NVIDIA'

O `options=(!lto)` que já existe também é necessário aqui.

**`.github/workflows/pacotes.yml`**

- `linux`: nada a mudar, os pacotes saem do PKGBUILD. A primeira compilação dos programas da placa é
  demorada.
- `windows`: antes de "Testar", o SDK oficial, com a soma conferida:

      - name: Instalar o Vulkan SDK
        shell: pwsh
        env:
          VERSAO: 1.4.370.0
          SOMA: 05b984f7279c82b5e4cee9db326ade1f759230fa07a37f5f1f486f158f3a4102
        run: |
          $exe = "$env:RUNNER_TEMP\vulkan-sdk.exe"
          curl.exe -fsSL -o $exe "https://sdk.lunarg.com/sdk/download/$env:VERSAO/windows/vulkansdk-windows-X64-$env:VERSAO.exe"
          if ((Get-FileHash $exe -Algorithm SHA256).Hash -ne $env:SOMA) { throw "soma do Vulkan SDK não confere" }
          & $exe --accept-licenses --default-answer --confirm-command install | Out-Default
          Add-Content $env:GITHUB_ENV "VULKAN_SDK=C:\VulkanSDK\$env:VERSAO"

- `macos`: nada a instalar se a imagem tiver o CMake; confira com `cmake --version` e, se faltar,
  `brew install cmake`. O alvo mínimo é o macOS 11. Se o Tauri definir `MACOSX_DEPLOYMENT_TARGET`,
  vale o dele.

**Licenças**: inclua no pacote a de `vendor/whisper.cpp/LICENSE` (MIT). Os modelos também são MIT.

## 8. O que foi medido

Num Mac mini M2 (24 GB, GPU de 10 núcleos), com outros programas usando a máquina: carga média de 2,2 a
10,5 durante as medidas. Os áudios são de pessoas lendo em português. Para repetir:

    cargo run --release --example medir -- MODELO.bin AUDIO.wav --soltar 0 --vezes 3

**Do fim da fala ao texto final**, em milissegundos, soltando a tecla na última palavra (mediana / pior):

| Modelo | Aparelho | 5 s | 10 s | 30 s | 120 s |
|---|---|---|---|---|---|
| turbo q8_0 | placa do M2 | 293 / 320 | 516 / 563 | 390 / 492 | 627 / 628 |
| turbo q5_0 | placa do M2 | 325 / 346 | 564 / 630 | 437 / 533 | 688 / 695 |
| small q8_0 | placa do M2 | 167 / 256 | 291 / 322 | 220 / 348 | |
| small q8_0 | processador, 4 threads | 197 / 248 | 430 / 437 | 329 / 458 | 624 / 640 |
| small q5_1 | processador, 4 threads | 194 / 255 | 421 / 536 | 342 / 422 | |
| base q8_0 | processador, 4 threads | 74 / 81 | 126 / 142 | 111 / 169 | |
| turbo q5_0 | processador, 4 threads | 1031 / 1196 | 2132 / 2488 | 1066 / 1109 | |

São três áudios por coluna (um na de 120 s), duas ou três vezes cada (uma na última linha). Na de 10 s
são dois: o terceiro já estava pronto ao soltar a tecla, e deu 0. Com a tecla solta 150 ms depois da
última palavra, a espera que resta depois de soltar cai: turbo q8_0 216 / 257 (5 s), 436 / 487 (10 s) e
253 / 410 (30 s); small no processador 113 / 184, 293 / 342 e 225 / 379.

A meta de 300 ms na placa foi cumprida com o turbo só nos ditados de até uns 5 s, e na mediana. Nos mais
longos ela falha: o que resta depois da última pausa ainda tem vários segundos de fala. Placas mais
fortes que a do M2 não foram medidas. A meta
de 700 ms no processador foi cumprida com o `small` e o `base`, nunca com o turbo. O processador do M2
é rápido: num notebook com x86 os números serão outros.

**Erro de palavras** em 434 áudios (FLEURS, Common Voice e Multilingual LibriSpeech):

| Modelo | Enquanto fala | Áudio inteiro | `whisper_full` original |
|---|---|---|---|
| turbo q8_0 | 5,93% | 5,45% | |
| turbo q5_0 | 5,89% | 5,45% | 5,10% |
| small q8_0 | 11,48% | 10,58% | |
| small q5_1 | 11,81% | 10,78% | |
| base q8_0 | 20,13% | 19,11% | |

Enquanto a pessoa fala, a pontuação também erra um pouco mais (acerto de 74% contra 82%). A IA que revisa
depois conserta isso.

**O que não é fala**: 137 gravações (100 de ambiente, 24 de música, 13 de silêncio e ruído constante).
Deram algum texto: turbo q8_0 3, turbo q5_0 2, small 1, base 2. Nenhuma de música, silêncio ou ruído
constante.

**Abrir e memória**

| Modelo | Aparelho | Abrir | Aquecer | Memória |
|---|---|---|---|---|
| turbo q8_0 | placa | 1,5 s | 0,75 s | 1,2 GB |
| turbo q5_0 | placa | 1,5 s | 0,8 s | 0,84 GB |
| small q8_0 | placa | 0,4 s | 0,4 s | 0,53 GB |
| small q8_0 | processador | 1,1 s | 0,5 s | 0,84 GB |
| small q5_1 | processador | 0,8 s | 0,6 s | 0,73 GB |
| base q8_0 | processador | 0,3 s | 0,2 s | 0,42 GB |

**Por que a recomendação é essa**: turbo q8_0 na placa (mesmo acerto do q5_0 e uns 12% mais rápido), q5_0
quando a memória é pouca, small q8_0 no processador e em vídeo integrado de PC. O vídeo integrado de PC
não foi medido: se `warm_up` for rápido nele, vale oferecer o turbo.

### Ajustes e de onde saíram

- **Janela reduzida do codificador** (`MARGIN`, `FLOOR` em `decode.rs`): ler só o áudio que existe, e não
  30 s, é o que mais acelera. Sozinha, ela fazia o Whisper repetir a frase em 37 de 40 áudios. O conserto
  é mostrar ao decodificador um silêncio já codificado no ponto em que a frase pode ter acabado: 0 de 40.
- **Trechos** (`segment.rs`): cada pausa fecha um trecho, que é lido na hora. Quando a pessoa volta a
  falar, o motor relê os trechos juntos e troca o texto. Isso baixou o erro de 6,55% para 5,60% em 142
  áudios.
- **Palpite**: com 60 ms de silêncio o trecho aberto já é lido. Se a pessoa continua, a leitura é
  abandonada.
- **Segunda leitura**: se o resultado parece ruim, o trecho é relido com uma janela maior. Acontece no
  último trecho de 14% das frases curtas do Common Voice e de 4,5% das do FLEURS, e custa uns 0,5 s no turbo (1,1 s
  numa palavra solta).
- **Nota de fala** (`speech_score`): os pesos saíram de uma regressão sobre 580 trechos de fala e de
  ruído. Mudou o modelo, confira de novo.

## 9. Limites e riscos

- Quando falta memória na placa, ao abrir ou no meio, o motor passa para o processador sem perder o
  ditado. Simulado com 36 limites de memória diferentes no Vulkan: nenhum derrubou o programa.
- Um driver com defeito ainda pode derrubar o Prosa inteiro, porque o motor roda dentro dele. A saída
  para a pessoa é `stt.local_device = "cpu"`, que nem carrega o driver. Sugestão: se o app caiu com a
  placa em uso, abra da próxima vez no processador e avise.
- Processador x86 sem AVX2 (antes de 2013) não roda o motor: `Engine::load` devolve
  `Error::OldProcessor`, com a frase para mostrar.
- Em Mac com Intel o motor usa só o processador.
- O tempo do primeiro uso numa placa nova inclui preparar os programas dela. `warm_up` faz isso ao abrir.
- Vulkan emulado (llvmpipe, SwiftShader) é ignorado.
- **Não testado**: placa AMD, Intel ou NVIDIA de verdade, o programa rodando no Windows, a compilação
  com o Visual C++, Mac com Intel e CUDA. No Vulkan, o teste foi num M2, por cima do Metal. No Windows,
  só a compilação com o MinGW.
- Num som que não é fala mas parece voz (choro de bebê, latido), ainda sai texto às vezes: 3 de 137
  gravações no turbo.
- Palavra solta de menos de 1 s falha mais, sobretudo no `small`.
