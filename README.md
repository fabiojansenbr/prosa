**English** · [Português (Brasil)](README.pt-BR.md) · [Español](README.es.md)

# Prosa

Open-source voice dictation for Linux, Windows and macOS. Dictate offline with Whisper or use your own API key.

[![Tests](https://github.com/fabiojansenbr/prosa/actions/workflows/testes.yml/badge.svg)](https://github.com/fabiojansenbr/prosa/actions/workflows/testes.yml)
[![Latest release](https://img.shields.io/github/v/release/fabiojansenbr/prosa)](https://github.com/fabiojansenbr/prosa/releases/latest)
[![MIT license](https://img.shields.io/badge/license-MIT-blue)](https://github.com/fabiojansenbr/prosa/blob/main/LICENSE)
[![Linux, Windows and macOS](https://img.shields.io/badge/Linux%20%C2%B7%20Windows%20%C2%B7%20macOS-27344b)](https://github.com/fabiojansenbr/prosa/releases/latest)

<p align="center">
  <a href="docs/videos/prosa-en.mp4"><img src="docs/videos/prosa-en.webp" width="720" alt="Prosa turns a spoken correction from Tuesday to Wednesday into a message for Bea."></a><br>
  <a href="docs/videos/prosa-en.mp4">Watch with sound (1:24)</a> · <a href="#install">Install Prosa</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/en/inicio-dark.png">
  <img src="docs/imagens/en/inicio-light.png" alt="Home with a year of daily activity, recent texts and custom shortcuts">
</picture>

## What you can do

- **Dictate** into the app you’re using. Keep your words as spoken or let a model clean them up.
- **Ask** a question and read the answer on a card. Or select a paragraph and say “make it shorter” to replace it.
- **Translate** as you dictate. Speak in one language and insert text in another.
- **Search History** by text, app or window title. Retry a dictation if you kept the recording.
- **Add names and terms** to your dictionary so Prosa knows how to spell them.
- **Set a style for each app.** Keep chat casual and use a different tone for email.
- **Explore your activity map.** Each square is a day. Stronger colors mean more words.
- **[Assistant](docs/INSTALL.md#assistant-mode)** (experimental). Transcribe videos or meetings, get a summary when you finish and check AI answers against the original transcript.

## Screenshots

<p align="center">
  <img src="docs/imagens/en/faixa-traduzindo-dark.png" width="360" alt="Recording indicator with English selected as the translation language">
</p>
<p align="center">
  <a href="docs/imagens/en/modelos-local-dark.png"><img src="docs/imagens/en/modelos-local-dark.png" width="430" alt="Five local Whisper models with download sizes and memory requirements"></a>
  <a href="docs/imagens/en/cartao-light.png"><img src="docs/imagens/en/cartao-light.png" width="340" alt="An answer card comparing two hosting plans in a table"></a>
</p>

## Install

Download only from [Prosa releases](https://github.com/fabiojansenbr/prosa/releases/latest). The filenames below are for 0.4.0. [See what’s been tested](#test-status). [What’s new in 0.4.0](docs/novidades/0.4.0.md).

### Linux (Omarchy and Arch)

1. Download `prosa-0.4.0-1-x86_64.pkg.tar.zst`. On Omarchy, check for version 4.5 or later with `omarchy version`.
2. In the download folder, run `sudo pacman -U ./prosa-0.4.0-1-x86_64.pkg.tar.zst`.
3. On Omarchy, run `omarchy-install-dictation-prosa` to set up shortcuts. On Arch without Omarchy, follow the [desktop setup guide](docs/INSTALL.md#other-linux-desktops).
4. Run `prosa`.

### Windows (x64)

1. Download and open `Prosa_0.4.0_x64-setup.exe`.
2. The installer is unsigned. If SmartScreen says “Windows protected your PC”, check the download source, then choose **More info > Run anyway**.
3. Finish setup and allow desktop apps to use the microphone.

### macOS 13 or later

1. Download `Prosa_0.4.0_aarch64.dmg` for Apple Silicon or `Prosa_0.4.0_x64.dmg` for Intel.
2. Open the disk image, drag Prosa to **Applications** and try to open it once.
3. Prosa has no paid developer certificate. If macOS can’t verify the developer, check the download source, then go to **System Settings > Privacy & Security > Open Anyway** and confirm.
4. Allow **Microphone** for recording and **Accessibility** for shortcuts and pasting.

## Your first dictation

1. Under **Transcription**, choose **On this computer** and download the recommended Whisper model, or choose a provider and enter your API key.
2. For offline dictation, turn off AI cleanup. To ask questions or translate, choose a text model under **Models > Cleanup**.
3. Click in an editor. Press the dictation shortcut, speak and press it again to finish. On Omarchy you can also hold **Right Alt** while speaking and release to finish. Press **Esc** to cancel.

- **Linux (Omarchy)** · Dictate `Alt+Space` · Ask `Alt+Shift+Space` · Translate `Ctrl+Alt+Space`
- **Windows** · Dictate `Right Alt` · Ask `Right Alt+Space` · Translate `Right Alt+Shift`
- **macOS** · Dictate `Fn` · Ask `Fn+Space` · Translate `Fn+Shift`

[Change shortcuts](docs/INSTALL.md#shortcuts-and-daily-use) · [Troubleshooting](docs/INSTALL.md#troubleshooting)

## Models

Choose one model to transcribe audio and another for cleanup, questions and translation.

| Option | Models and providers |
| --- | --- |
| Audio · local | Whisper on GPU or CPU |
| Audio · [API key](docs/INSTALL.md#api-keys) | Groq, OpenAI, Mistral, Deepgram, ElevenLabs, Gemini, OpenRouter |
| Text · local | Ollama |
| Text · [API key](docs/INSTALL.md#api-keys) | Anthropic, OpenAI, Gemini, Groq, OpenRouter |
| Text · [Subscription](docs/INSTALL.md#subscriptions) | Install and sign in to Claude Code, Codex or Antigravity locally. |

Subscriptions work only for text, through the provider’s command-line app. Anthropic does not explicitly authorize this use of Claude.

## Updating

Before updating, [back up your profile](docs/INSTALL.md#back-up-before-updating). Version 0.4.0 migrates local databases. Open **Settings → Updates → Check now** and click **Update**.

By default, Prosa **notifies you** when a new version is out. While it is open, it checks GitHub once a day and sends nothing about you. Change this in **Settings > Updates**, where you can also choose **Don't check**.

Prosa verifies the project signature before installing an update. Use the pacman package on Arch or Omarchy, the NSIS installer on Windows or Prosa in Applications on Mac. If you see **Download**, follow the manual installation instructions below.

- **Arch and Omarchy**: click **Update**. Prosa downloads the package, checks the project's signature, asks for your system password and reopens in the new version.
- **Windows**: click **Update** or choose **Install automatically**.
- **macOS**: click **Update**. Afterwards, macOS may ask again for the Microphone and Accessibility permissions.

To update manually, quit Prosa and install the [latest release](https://github.com/fabiojansenbr/prosa/releases/latest). On Arch, run `sudo pacman -U ./prosa-0.4.0-1-x86_64.pkg.tar.zst` with the new filename, then restart Prosa.

## Privacy

- Prosa requires no account and collects no usage telemetry. Local Whisper keeps audio on your computer.
- Remote providers can receive audio or text, dictionary entries, window titles and selected text, depending on your settings.
- By default, Prosa keeps recordings and history indefinitely without encryption. [Change what you keep](docs/INSTALL.md#privacy).
- Never dictate into a password field. Clipboard managers can save pasted text.

## Test status

- The maintainer tested the full app (0.1.0-6) on an **Omarchy** PC with an RTX 5070. The [Linux end-to-end suite](docs/evidencias/e2e-linux/README.md) runs in a container.
- On **macOS**, Prosa opens and responds to commands. Recording, shortcuts and pasting haven’t been tested manually. **Windows** hasn’t been tested manually.
- **API providers** have been tested with invalid keys only. Antigravity is untested.

## Development

Prosa uses Rust, Tauri 2 and Svelte 5.

[Build from source](docs/INSTALL.md#build-from-source) · [Contribute](CONTRIBUTING.md) · [Report a security issue privately](SECURITY.md)

## License

[MIT](LICENSE). The local engine includes [whisper.cpp](crates/prosa-local/vendor/whisper.cpp/LICENSE), also MIT.
