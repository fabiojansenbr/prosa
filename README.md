**English** · [Português (Brasil)](README.pt-BR.md) · [Español](README.es.md)

# Prosa

Prosa turns speech into text in the app you're using. It's built for people who write on Omarchy with Hyprland. You can dictate offline after downloading a model.

![Recording bar over a terminal on Hyprland](docs/evidencias/hyprland-1-gravando.png)

- **Dictate** with Right Alt. Keep the transcript or let a model clean it up.
- **Ask** with Alt+Shift+Space. Select text and say “make this shorter” or ask a question to get an answer on a card.
- **Translate** with Ctrl+Alt+Space. Speak in one language and insert the result in another.

**Test status on December 26, 2026**

- **Omarchy**. The maintainer installed 0.1.0-6 on a PC with an RTX 5070 and a USB microphone. Dictation, translation, questions, web search, the pill, the glow and the tray worked on that setup.
- **macOS**. The app opened and responded to commands. No one has manually tested shortcuts, permissions or pasting. No one has manually tested Prosa on **Windows**.
- **API providers** returned authentication errors for a fake key. No one has tested a real key or Antigravity.

## Install on Omarchy

Check for Omarchy 4.5 or later with `omarchy version`. Get the package from a trusted builder or [build it yourself](docs/INSTALL.md#build-from-source).

From the folder containing the x86_64 package, run these commands. Only the first needs `sudo`.

```bash
sudo pacman -U ./prosa-0.1.0-6-x86_64.pkg.tar.zst
omarchy-install-dictation-prosa
prosa
```

In **Transcription**, choose **On this computer** and download the recommended model. Turn off AI cleanup during setup and wait for the download to finish. Later, check **Style > Cleanup > Verbatim** and any app-specific overrides. Click in an editor, hold **Right Alt**, speak and release.

Prosa follows your system language. Choose English, Portuguese or Spanish in **Settings > Appearance and startup > Prosa language**.

[Full guide](docs/INSTALL.md) · [Windows and macOS](docs/INSTALL.md#windows-and-macos) · [Other Linux desktops](docs/INSTALL.md#other-linux-desktops) · [Troubleshooting](docs/INSTALL.md#troubleshooting)

## Before you dictate

**Models** has two choices. Transcription receives audio. Cleanup receives text and can also answer questions and translate. Use [local models](docs/INSTALL.md#local-dictation) or a separately billed API. [Subscriptions](docs/INSTALL.md#subscriptions) only work with the text stage. Anthropic does not explicitly authorize this use of Claude.

By default, Prosa keeps audio and history indefinitely on your computer without encryption. Cloud services may receive dictionary entries, window titles and selected text. [Review privacy settings](docs/INSTALL.md#privacy). Never dictate in a password field.

[Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

## License

[MIT](LICENSE). The local engine includes [whisper.cpp](crates/prosa-local/vendor/whisper.cpp/LICENSE), also MIT.
