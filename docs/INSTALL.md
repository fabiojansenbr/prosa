**English** · [Português (Brasil)](INSTALACAO.md) · [Español](INSTALACION.md)

# Installation and use

**Test status on December 26, 2026**

- **Omarchy**. The maintainer installed 0.1.0-6 on a PC with an RTX 5070 and a USB microphone. Dictation, translation, questions, web search, the pill, the glow and the tray worked on that setup.
- **Linux**. The [end-to-end suite](evidencias/e2e-linux/README.md) runs in a container.
- **macOS**. The app opened and responded to commands. Recording, shortcuts, permissions and pasting have not been tested manually. No one has manually tested Prosa on **Windows**.
- **API providers** returned authentication errors for a fake key. No one has tested a real key or Antigravity.

**Contents**

- [Install on Omarchy](#install-on-omarchy)
- [Windows and macOS](#windows-and-macos)
- [Other Linux desktops](#other-linux-desktops)
- [Local dictation](#local-dictation)
- [API keys](#api-keys)
- [Subscriptions](#subscriptions)
- [Shortcuts and daily use](#shortcuts-and-daily-use)
- [Back up before updating](#back-up-before-updating)
- [Dictation and editing](#dictation-and-editing)
- [Assistant mode](#assistant-mode)
- [Privacy](#privacy)
- [Troubleshooting](#troubleshooting)
- [Updates and removal](#updates-and-removal)
- [Build from source](#build-from-source)

## Install on Omarchy

Check `omarchy version` for 4.5 or later. Prosa is not in the AUR. Download `prosa-0.4.1-1-x86_64.pkg.tar.zst` only from [Prosa releases](https://github.com/fabiojansenbr/prosa/releases/latest) or [build one](#build-from-source). Download `SHA256SUMS` too. It lists packages for all systems. In the download folder, run `sha256sum --ignore-missing -c SHA256SUMS`. Look for `OK` next to the package you downloaded before installing it.

From the folder containing the x86_64 package, run these commands. Only the first needs `sudo`.

```bash
sudo pacman -U ./prosa-0.4.1-1-x86_64.pkg.tar.zst
omarchy-install-dictation-prosa
prosa
```

In **Transcription**, choose **On this computer** and download the recommended model. Turn off AI cleanup during setup and wait for the download to finish. Later, check **Style > Cleanup > Verbatim** and any app-specific overrides. Click in an editor, hold **Right Alt**, speak and release.

The second command creates `~/.config/prosa/shortcuts.lua` if missing, selects Prosa and reloads Hyprland. Check that `omarchy default dictation` prints `prosa`. Closing the window leaves Prosa in the tray.

Prosa follows your system language. Choose English, Portuguese or Spanish in **Settings > Appearance and startup > Prosa language**.

Changing the interface language leaves your spoken languages unchanged. Translation targets follow the interface language as long as you keep the default list in **Settings**.

## Windows and macOS

Download the installer and `SHA256SUMS` only from [Prosa releases](https://github.com/fabiojansenbr/prosa/releases/latest). Before opening the installer, compare the checksum from the command below with the one for that filename in the list. Ignore differences in letter case.

### Windows (x64)

1. Download `Prosa_0.4.1_x64-setup.exe`. In PowerShell, go to the download folder and run `(Get-FileHash .\Prosa_0.4.1_x64-setup.exe -Algorithm SHA256).Hash`. If the checksum matches, open the installer.
2. The installer is unsigned. If SmartScreen says “Windows protected your PC”, check the download source, then choose **More info > Run anyway**.
3. Install [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) if missing. Finish setup and allow desktop apps to use the microphone. Test in an editor running without administrator privileges.

### macOS 13 or later

1. Download `Prosa_0.4.1_aarch64.dmg` for Apple Silicon or `Prosa_0.4.1_x64.dmg` for Intel. In Terminal, go to the download folder and run `shasum -a 256 Prosa_0.4.1_aarch64.dmg`. On Intel, replace `aarch64` with `x64`.
2. Open the disk image, drag Prosa to **Applications** and try to open it once.
3. Prosa has no paid developer certificate or Apple notarization. If macOS can’t verify the developer, check the download source, then go to **System Settings > Privacy & Security > Open Anyway** and confirm.
4. Allow **Microphone** for recording and **Accessibility** for shortcuts and pasting.

Look in the menu bar. If Fn opens emoji, change its action in Keyboard settings.

[SmartScreen guidance](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/publish-first-app) · [Apple’s guide to opening an app from an unknown developer](https://support.apple.com/en-us/guide/mac-help/mh40616/mac)

Then [download a model](#local-dictation) and try the [shortcuts](#shortcuts-and-daily-use).

## Other Linux desktops

On Arch with Hyprland 0.57+ **without Omarchy**, install the package and add this line to `~/.config/hypr/hyprland.lua`.

```lua
dofile("/usr/share/prosa/omarchy/hyprland.lua")
```

On Sway or X11, bind the [commands](#shortcuts-and-daily-use) yourself, including cancel. Pasting needs `wtype` on Sway or `xclip` and `xdotool` on X11. On X11, **Ask** ignores selected text and shows answers on a card. Commands to open websites still work. On GNOME and KDE under Wayland, copy the text from the card.

## Local dictation

1. In **Models > Transcription > On this computer**, download one Whisper model. Allow about 1 GB for the largest, plus space for recordings. Prosa checks the download from Hugging Face. If interrupted, start the download again to resume.
2. Select the downloaded model. In **Style > Cleanup**, choose **Verbatim** to dictate offline. App rules override this setting. Check each one. **Light** and **Full** can send text for cleanup.
3. Regular questions in **Ask** and translations in **Translate** need a text model. To process text locally too, install Ollama and select it in **Models > Cleanup**. Keep its address local. These commands install and start the service on Arch and download several GB.

```bash
sudo pacman -S ollama
sudo systemctl enable --now ollama
ollama pull gemma4:e4b
```

For a first try, download just the recommended model. If transcription is slow, try a smaller model. The five download sizes are 874, 574, 264, 190 and 82 MB. After 30 minutes of inactivity by default, Prosa releases the model from memory. The next dictation loads it again. To preview text as you speak, enable live text and select the bar in **Settings > Appearance and startup**.

**Hardware**. The local engine needs AVX2, FMA, F16C and BMI2 on x86_64, or dotprod and FP16 on Linux aarch64. Apple Silicon uses Metal. Intel Macs use the CPU. On Windows, Vulkan comes with the graphics driver. On Arch, GPU acceleration needs `vulkan-icd-loader` and the matching driver.

| AMD | Intel | NVIDIA |
| --- | --- | --- |
| `vulkan-radeon` | `vulkan-intel` | `nvidia-utils` |

## API keys

Choose each stage separately in **Models**. For example, you can transcribe locally and send only text for cleanup.

- **Transcription**
  (Groq, OpenAI, Mistral, Deepgram, ElevenLabs, Gemini, OpenRouter).
- **Cleanup**
  (Anthropic, OpenAI, Gemini, Groq, OpenRouter).

On Linux, saving keys requires an installed and unlocked Secret Service provider such as GNOME Keyring. Create a key with the provider, paste it into Prosa, save it and run the test. Transcription tests use a bundled audio sample. Providers may charge for API calls, including tests. [ChatGPT and API billing are separate](https://help.openai.com/en/articles/8156019).

**Your own server** accepts an OpenAI-compatible endpoint. Use HTTPS for remote servers. Plain HTTP exposes audio, text and keys in transit.

## Subscriptions

**None of these subscriptions covers transcription in Prosa.** For text only, Prosa calls the provider's official command-line app using your existing sign-in. Review the terms and plan limits before you install it. Sign in with the command below, then select the app in **Models > Cleanup** and test it.

- **Claude** · [Claude Code](https://code.claude.com/docs/en/setup) · `claude`
  - Anthropic does not explicitly authorize this use. Its [rules](https://code.claude.com/docs/en/legal-and-compliance) restrict third-party use of subscription credentials. Using the official app does not guarantee permission. You risk account restrictions. If unsure, use an API key.
- **ChatGPT** · [Codex](https://learn.chatgpt.com/docs/codex/cli) · `codex login`
  - Codex accepts ChatGPT sign-in. OpenAI [recommends API keys](https://learn.chatgpt.com/docs/auth) for automated use.
- **Google AI** · [Antigravity](https://antigravity.google) · `agy`
  - Untested. Read [Google's terms](https://antigravity.google/terms). Data may be used to improve products and reviewed by people. Check your data settings and avoid confidential material. Prosa can ask Antigravity to avoid web searches but cannot disable them. Deleting Prosa history leaves any Antigravity copies intact.

## Shortcuts and daily use

| | Omarchy | Windows | macOS |
| --- | --- | --- | --- |
| Dictate | Hold Right Alt or tap Alt+Space | Right Alt | Fn |
| Ask | Alt+Shift+Space | Right Alt+Space | Fn+Space |
| Translate | Ctrl+Alt+Space | Right Alt+Shift | Fn+Shift |
| Cancel | Esc | Esc | Esc |

Tap once to start and again to finish. On Omarchy, hold and release works only for dictation. Hold AltGr alone briefly on layouts that use it. Change shortcuts in **Settings > Shortcuts**. Omarchy controls both default dictation shortcuts.

**Faster AltGr on Omarchy (optional)**. If your layout uses AltGr (`ISO_Level3_Shift`), append `dofile("/usr/share/prosa/omarchy/altgr.lua")(180)` to `~/.config/prosa/shortcuts.lua` and run `hyprctl reload config-only`. This replaces the binding for that key and disables the pill animation. Pressing another key within 180 ms cancels dictation before it starts. Increase the delay to 250 ms if typing symbols triggers dictation. To restore the default, remove the line and reload. The keyboard repeat delay stays the same.

- In **Ask**, select text and say “make this more formal” to replace it. Ask “what does this mean?” to get a card instead. Web search depends on the provider and settings.
- **Translate** uses the first target language in **Settings**. Use the bar or hover over the pill to switch languages while recording.
- To move the pill, choose **Free** under **Settings > Appearance and startup > Pill position** and drag it while recording. On Wayland without layer-shell, you can move the pill, but its position is not saved. On Hyprland you can also use a glow around the screen.
- Add names to **Dictionary**. Use **History** to recover text or retry a recording if you kept the audio. The recording limit defaults to 15 minutes and can be raised to 60.

**Linux commands**. Run one toggle command at a time. Repeat it to finish.

```bash
prosa toggle dictate
prosa toggle ask
prosa toggle translate es
```

The code must be one of the target languages in **Settings**. Omit it to use the first one. Changing the Prosa language also changes the target languages, unless you have edited them. Use `prosa stop` to finish, `prosa cancel` to discard, `prosa status --json` to inspect state and `prosa show` to open the window.

## Back up before updating

Before installing [version 0.4.0](novidades/0.4.0.md), quit Prosa and back up the preferences and data folders listed under [Privacy](#privacy). Protect the backup, which may contain audio, transcripts, shortcuts and the Assistant library. Migration is automatic. To return to 0.3.1, quit the app, keep the 0.4.0 profile separate and restore the backup you made before migration.

## Per-app corrections

Prosa prioritizes dictionary entries mentioned in the window title when app context is enabled, followed by words corrected frequently in that app. Only existing entries appear in this list. If the window takes too long to identify, live transcription uses the global dictionary.

With **Learn from my corrections** and history enabled, the dictionary stores the previous spelling, corrected word, app and count locally. After the same correction in two dictations in the same app, Prosa can use it before cleanup. Conflicting spellings prevent substitution. Verbatim mode and short dictations that skip AI do not apply these substitutions. If cleanup changes protected data such as leading zeros in a code, Prosa can return the original transcript. Check important details before sending.

Turning off learning or setting history to **Never** suspends creating and using associations. Dictionary words remain available. Associations belong to the dictionary and do not expire with history. Edit or delete a word to remove its associations. You can undo a new entry from the notification. In terminals and apps without field access, add words manually.

## Dictation performance

In **Home → Diagnostics**, see the last 100 dictations pasted this session. The median is the middle value. The p95 is the time at or below which 95% of measurements fall. Total time runs from the stop request until paste returns. Revision counts only when used. Correction counts depend on word learning and whether edits could be observed. Clearing measurements keeps history and the dictionary.

Under **Models**, the light Whisper model uses Base and the balanced model uses Small. **Transcription profile** is separate. Fast spends less time on uncertain passages, Balanced preserves the previous behavior and Maximum accuracy allows more work. Replay still reads the full recording.

Use **Calibrate** when the engine is idle. It uses local synthetic audio to compare installed models or your own file, CPU, available GPUs and thread counts. The first result was fastest in this test. Check accuracy before applying it. Cancellation can wait for the current operation. Early memory release respects the manual limit and is disabled at zero.

In **Style**, **Skip AI for finished sentences** applies to simple punctuated sentences with light revision. In **Settings**, **Adapt to my voice** uses pace and pauses and only raises volume when boost is on. Select each microphone by name to keep separate profiles. The system default counts as a single input. Resetting, disabling or quitting clears voice measurements. Both options start off.

## Project vocabulary

1. In **Dictionary → Project vocabulary**, click **Choose folder**. Prosa scans the folder once on your computer. It keeps no link to the folder and saves neither its name nor its path in the database.
2. Search the suggestions or filter by identifier or library. Check individual terms or use **Select visible terms**. Review any selected terms hidden by the filters, too.
3. Uncheck any sensitive information the filters missed. Imported terms go into the general dictionary and may be sent to your transcription and cleanup providers depending on your settings. Click **Import selection** to add the terms or **Cancel** to leave without saving.

To edit a word, filter by **From projects** and click the word. To undo an import, expand the list of folder imports, click **Remove** and confirm. Prosa keeps words you already had and any terms you edited.

## Developer mode

Turn on **Style → Code → Developer mode** and dictate one snippet at a time. It starts off. With Light or Full cleanup, say “code camel case last payment date” to get `lastPaymentDate`. You can also use snake case and Pascal case. Verbatim and app overrides still apply. To try every example, choose **no dictations** under **Skip AI for**. Otherwise short dictations remain unformatted. Removing the limit also allows normal AI cleanup of ordinary short phrases.

Try “code path src slash main dot rs” for `src/main.rs`, “code URL example dot com” for `https://example.com`, “code symbol arrow” for `=>` or “code library react” for `React`. Save custom library spellings in the dictionary. Check the result for transcription mistakes.

Prosa produces text without opening links, reading folders or executing code. Formatting runs locally after transcription, including when retrying a history entry. A recognized prefix and category skip AI cleanup even if the instruction is incomplete. Unrecognized speech follows normal cleanup settings. Your audio transcription provider remains unchanged.

## Dictation and editing

**Dictionary → Vocabulary packs**. Choose Portuguese, English or Spanish independently of the interface language. Expand Technology, Medicine, Law or Engineering to review the terms before clicking **Install**. Packs are off by default. Active terms may go to your transcription and editing providers. **Uninstall** keeps your words and corrections. CSV exports exclude packs.

**Style → Voice editing**. Select a sentence in an editable field, use **Ask** and say “Prosa edit replace Friday with Monday”. Keep the window and selection unchanged until Prosa pastes. Name a phrase that appears only once, as in “Prosa edit delete yesterday” or “Prosa edit new paragraph before next”. For “Prosa edit make a list”, separate items with semicolons or line breaks. See **Show editing commands** for examples. To undo, select **the entire result** at the same position in the same field and window within two minutes and use **Ask** with “Prosa edit undo”.

**Dictate** writes the words of the command. If the prefix is mistranscribed, **Ask** may send the selection to the AI as part of a regular request.

**Style → Text shortcuts**. Use **New text shortcut** to save your text under “signature”. Use **Dictate** and say only “insert my saved text shortcut signature”. Choose **Light** or **Full** editing for the target app and use more words than the **Skip AI for** limit. Keep focus in a field outside a terminal. Shortcuts insert plain text without opening links. **Delete** removes the shortcut and keeps earlier dictations.

On Linux, Windows and macOS, editing and text shortcuts require accessibility services to identify the field and the cursor position or selection range. On Mac, allow Accessibility access. These commands are unavailable in terminals and through **Retry**. Prosa processes them locally after transcription. Your audio provider stays the same. History retention also applies to selected and inserted text.

**History**. Open a local Whisper dictation and choose **Cleaned up** if both versions appear. Click an underlined word. To change only the history copy, clear **Teach this correction to the dictionary**. Then pick a suggestion or type 2 to 40 letters and click **Edit**. The raw transcript and pasted text stay intact. Use **Undo correction** before other changes are saved. Entries without confidence data or with ambiguous words may have no highlights.

## Assistant mode

1. Choose local Whisper in **Models** and install a model. For notes, summaries and suggestions, choose **Local Ollama** or the AI configured in **Models**. Select **No text AI** to use only transcription, bookmarks and local search.
2. Open **Assistant** in the main window or tray. Pick **Video or lecture** or **Meeting** and the output playing the audio. Linux uses a PipeWire/PulseAudio monitor, Windows uses shared-mode WASAPI, and macOS 13+ asks for ScreenCaptureKit permission to capture system audio. On Mac, you can [choose a single app](#capture-and-sources).
3. To consult a project, choose a folder, review the list and confirm the files. Avoid sensitive data. Filtering cannot detect every secret. Select the folder again before a session to refresh changed files.
   When choosing another provider, authorize sending the transcript, summary and questions for this session. Sharing project excerpts and file paths requires separate permission. Without that permission, project searches stay on this computer. While listening, if text AI is unavailable for the project, Prosa looks for a direct answer in documentation and code comments. Open **View sources** to check the excerpts. Providers may retain text and charge per request. Pausing cannot undo previous sends.
4. Inform participants and obtain permission. Other apps and notifications can be heard. The optional meeting microphone is independent of call mute. Use headphones. Discreet mode hides text in the indicator, but screen sharing may reveal the main window.
5. Click **Start listening**. The configurable shortcut in Settings or `prosa assistant` opens the panel or toggles pause and resume. Pause before dictating. Closing the panel keeps the assistant listening. Stop from the indicator or tray.
6. Under **Summary and chat**, **Local summary and chat** uses Gemma 3 4B when installed or the first available local model. When you stop, the Assistant analyzes consecutive sections and combines the results. Review decisions, tasks and open questions for meetings or concepts and flashcards for lectures. Click a timestamp to check the original speech. Without AI you can use transcripts, manual notes and local search.

**Improve accuracy** downloads a Whisper model for the Assistant. GPU selection is automatic and independent of dictation and Ollama. Check the device used under **Transcription** after the first utterance. Use **Advanced options** to specify the spoken language and expected names. For translation, open **Translation and suggestions**.

To transcribe again, enable audio retention before starting. Under **Transcription**, choose **Transcribe again from saved audio**. The new copy keeps notes and the original retention period. Audio, summary and chat stay in the previous session. Without audio, use **Edit text**. Run the analysis again to include corrections.

The next session starts with the options from the last one: type, output, languages, models, microphone, voices, discreet mode, suggestions, retention and audio. Check the microphone before starting. The title, expected terms and permission to send text apply to one session only. If the output was disconnected, **Automatic** is used. On Mac, **Listen to one app only** also stays checked. If the app was closed, select it again.

### Capture and sources

- On macOS 13+, check **Listen to one app only** and select an open app before starting. Capture includes all its tabs and windows. If the app closes or restarts, listening stops without switching to system audio. Select the app again. Linux and Windows capture the entire selected output.
- In **Meeting**, **Include my microphone** enables local echo reduction using the output as a reference. Echo may remain and overlapping speech may be lost. Optional recordings keep the original audio.
- After confirming a folder, enter a question and use **Search sources** or **Suggest answer**. Local search combines exact terms with some Portuguese, English and Spanish equivalents such as “deadline” and “prazo”. Open **View sources** on the card. In **Chat**, check each claim against the file and lines or the session and timestamp. Check the originals if evidence is missing or conflicts. Even a literal quote can be misinterpreted.

### Library and review

**New session** saves text locally until deleted. You can also choose 7, 30 or 90 days or a **Temporary session**. Expiration runs from the start and is checked on library access or when starting a new saved session. The Assistant database is separate from dictation and unencrypted. Audio starts unchecked and is required for excerpt playback. Experimental voice grouping can confuse speakers and overlapping speech. Correct labels in the transcript. Grouping features stay in memory.

In **Library**, search titles, projects, notes or speech. **Open** restores saved content after interruptions without starting capture. **Open with AI** lets you select models again and approve a folder. In **Chat**, references point to timestamps or file paths and lines. Check up to four other sessions from the same project per question. Retrieval selects relevant excerpts and may omit context. Replies and citations remain in the current chat even if another session is deleted. Verify the sources. Prosa does not send replies to participants.

To defer translation, choose **Local summary and chat** and leave live translation off. In the transcript tab, choose a language and click **Translate transcript**. This uses the selected translation model and can replace previous translations. You can stop and resume. The original remains visible.

Export Markdown, TXT, PDF (image pages) or SRT (approximate caption times). Exports and copies in other profiles have independent retention.

### Review

- Before listening, enable **Voices and privacy → Group system voices (experimental)**. Under **Transcription → Correct voice**, change or remove a label for one segment. **Name for this voice** applies to the whole group in this session. Save an empty name to remove it. Grouping does not identify people.
- Save sessions under the same **Project**. Under **Chat → Compare with other sessions**, select up to four and use **Compare decisions on this device** to check for possible conflicts. **Save selection** stores only references for 7, 30 or 90 days, capped by each session’s expiration. Use **Select remembered sessions** to reuse them. Asking a question can send excerpts to the selected AI. **Delete project memory** keeps sessions and chats.
- For meetings with **Notes and summaries**, open **Summary → Next steps → Review task**. Check the timestamps, edit the title and include the owner and deadline only if confirmed. After correcting the transcript, use **Redo analysis**. Use **Preview task**, then **Confirm and save .ics**. Each file holds one task for manual import. Prosa sends no invitations and imports nothing automatically.

### Automatic output, captions and translation

On Omarchy, select **Automatic**. While the panel is open, Prosa checks outputs every three seconds. A single playing output such as **Soundcore P30i (Bluetooth)** takes priority. With several playing, Prosa prefers the default if active. With no playback or no `pactl`, it uses the default. If the choice is ambiguous, select an output manually. The source stays fixed during the session. To switch, end and close the session before starting another.

The bar displays the last confirmed speech and the next preview. Click **CC** to hide or show text, or **Suggestion** to review an answer. Enable **Discreet mode** before sharing your screen. The main window still displays the content.

Choose a text AI and set **Translate captions into** before or during the session. Whisper detects the spoken language and the AI translates each confirmed utterance. On the indicator, the current sentence stays in a fixed space and changes once per utterance, and the line below shows what is being said. Latency and cost depend on the model. Exporting the transcript includes completed translations.

### AI by task

Choose translation, notes and summaries, and suggestions separately before listening. Each can be off. **Local translation only** selects Gemma 3 4B if installed or the first available local model and disables both other tasks. Select a target language and use **Test** on the translation row to translate a sample sentence and warm up the model before a call.

For Claude, select Claude Code with your subscription login or Anthropic with an API key in Models. **Ollama + Sonnet** translates locally and uses Sonnet for notes, summaries and suggestions. **Haiku + Sonnet** uses Haiku for captions. Even with local translation, remote summaries send the transcript and remote suggestions send the question and recent speech. Sharing project excerpts requires separate consent. A failed request never switches providers.

On Omarchy, **Install or start Ollama** opens a terminal. If needed, confirm installation via pacman (CUDA with a working NVIDIA driver), service startup and the separate multi-GB Gemma 3 4B download. If the service is already running, choose **Download Gemma 3 4B**. Then click **Refresh models**.

### Separate test version on Omarchy x86_64

If you received the experimental updater, run these commands from the download directory without `sudo`. The first verifies the download against the supplied checksum.

```bash
sha256sum -c atualizar-prosa-omarchy.sh.sha256 &&
bash atualizar-prosa-omarchy.sh
```

Open **Prosa Assistente (teste)** from the menu or run `~/.local/bin/prosa-assistente`. The test version has its own profile, starts with text AI off and includes a lightweight Whisper model. Hyprland shortcuts still control your usual Prosa installation. API keys entered in the test version last until the process exits. CLI subscriptions use your existing account login.

To go back, save and close the session or export temporary work. Run `~/.local/bin/prosa-assistente voltar` to close the test version and open the installed Prosa with your original settings and history. The updater leaves the system package in place. Once you have two test versions, `~/.local/bin/prosa-assistente anterior` switches between them and restores each profile.

## Privacy

Prosa has no account, intermediary server or usage telemetry. Remote services apply their own retention policies.

- **Transcription**. Local Whisper keeps audio on your computer. A remote provider receives audio and may also receive language preferences and up to 100 dictionary entries, including learned words.
- **Cleanup**. A remote model can receive the transcript, dictionary, style profile, app name and window title. Disable app context in **Settings > Privacy**. With style learning enabled by default, up to 20 recent eligible transcripts can go to the model at a time. Turn learning off in **Style**.
- **Ask** can also send selected text to the model. For a separate web search with a selection, Prosa sends your spoken request without the selection. Search engines and sites you open receive search terms. See the [Antigravity limitation](#subscriptions).
- **Learning words**. For up to two minutes after a dictation, Prosa can read the field it typed into, including a selection made there, to notice names you corrected. This stays on your computer, but learned words join the dictionary. Turn it off in **Dictionary**.

**History** keeps text and audio indefinitely by default. Prosa does not encrypt them. Shortening retention deletes expired items immediately. Disable audio storage or choose never to keep history if you can do without retries. Keys use the system credential store.

| | Preferences | Data and models |
| --- | --- | --- |
| Linux | `~/.config/prosa` | `~/.local/share/prosa` |
| macOS | `~/Library/Application Support/prosa` | `~/Library/Application Support/prosa` |
| Windows | `%APPDATA%\prosa` | `%LOCALAPPDATA%\prosa` |

**Never dictate into a password field.** Some apps and terminals cannot identify these fields. Text passes through the clipboard and clipboard managers may save it.

## Troubleshooting

- **Shortcut does nothing**. On Omarchy, open Prosa and try `prosa toggle dictate` twice. If recording works, check `omarchy default dictation` and repeat [setup](#install-on-omarchy). For a conflict, change the shortcut in **Settings**.
- **No audio**. Check microphone permissions and test the input in **Settings**. Wait for the microphone to open before speaking, especially with Bluetooth.
- **Slow or failed transcription**. Check disk space, try a smaller model and switch to CPU if the GPU fails. Check [driver requirements](#local-dictation). For rejected keys, unlock the system keyring, verify the key and check provider limits.
- **Missing text**. Stay in the same window. Prosa can send a paste shortcut without the app accepting it. Check **History**. A focus change or multiple lines in a terminal can send text to a card. Keep multiline terminal pasting off to avoid executing commands. Prosa does not recognize terminals inside editors such as VS Code, so avoid dictating several lines there.

On Linux, run `prosa quit`, then `prosa 2>&1 | tee ~/prosa.log` and reproduce the problem. Review logs locally. Never post secrets, recordings or dictated text.

## Updates and removal

Before updating, [back up your profile](#back-up-before-updating). Version 0.4.0 migrates local databases. Open **Settings → Updates → Check now** and click **Update**.

By default, Prosa **notifies you** when a new version is out. While it is open, it checks GitHub once a day and sends nothing about you. Change this in **Settings > Updates**, where you can also choose **Don't check**.

Prosa verifies the project signature before installing an update. Use the pacman package on Arch or Omarchy, the NSIS installer on Windows or Prosa in Applications on Mac. If you see **Download**, follow the manual installation instructions below.

- **Arch and Omarchy**: click **Update**. Prosa downloads the package, checks the project's signature and uses polkit to ask for your system password. Prosa reopens after installation. If no password prompt appears, open a terminal, run the command shown by Prosa and reopen the app.
- **Windows**: click **Update** or choose **Install automatically**.
- **macOS**: click **Update**. Afterwards, macOS may ask again for the Microphone and Accessibility permissions.

For a manual update, quit Prosa and download the [latest release](https://github.com/fabiojansenbr/prosa/releases/latest). On Windows, run the installer. On macOS, replace Prosa in Applications. On Arch or Omarchy, run the commands below in the download folder, substituting the new filename. Settings and history stay in place.

```bash
prosa quit
sudo pacman -U ./prosa-0.4.1-1-x86_64.pkg.tar.zst
prosa
```

Before removing Prosa, choose another dictation tool in Omarchy, disable autostart in **Settings** and delete any unwanted keys in **Models**. The commands below leave your [local files](#privacy) in place.

```bash
prosa quit
sudo pacman -R prosa
```

## Build from source

**Omarchy / Arch**. Install `base-devel`. From the project root, run as a regular user. This builds your working copy, runs Rust tests and installs the package. Use `makepkg -s` to skip installation.

```bash
cd packaging/aur
makepkg -si
```

**Windows / macOS**. Install [Rust](https://rustup.rs), Node.js 24 and CMake. On macOS run `xcode-select --install`. On Windows install Visual Studio C++ Build Tools and the [Vulkan SDK 1.4 for x64](https://vulkan.lunarg.com/sdk/home). Open a new PowerShell and set `$env:CARGO_TARGET_DIR = 'C:\t'` to keep paths short.

From the root, run the first two lines and the one for your system.

```bash
npm --prefix ui ci
cd crates/prosa
npx @tauri-apps/cli@2.13.1 build --ci --bundles nsis -- --locked           # Windows
CI=true npx @tauri-apps/cli@2.13.1 build --ci --bundles dmg -- --locked    # macOS
```

Find the installer in `C:\t\release\bundle` on Windows or `target/release/bundle` on macOS. See [development and tests](../CONTRIBUTING.md).
