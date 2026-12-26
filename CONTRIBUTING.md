# Contributing to Prosa

Start with the [build instructions](docs/INSTALL.md#build-from-source) for your OS. On Arch, the [PKGBUILD](packaging/aur/PKGBUILD) lists native dependencies. Use stable Rust and Node.js 24. From the project root, run the UI checks and build the assets before Rust embeds them.

```bash
npm --prefix ui ci
npm --prefix ui run check
npm --prefix ui test
npm --prefix ui run build
cargo test --locked --workspace
cargo build --locked -p prosa
```

For manual testing, set `PROSA_HOME` to an absolute temporary directory to isolate settings and history. Use the [test checklist](docs/ROTEIRO-DE-TESTE.md). Include the OS, checks you ran and any untested behavior in your pull request. Keep keys, recordings and personal text out of examples and logs.

## Translating the app

Code comments and internal documents, including the [architecture notes](docs/ARQUITETURA.md), are in Portuguese. Brazilian Portuguese is the source language.

- In Rust, wrap user-facing strings with `t!("texto em português")` from `prosa-i18n`. Update `crates/prosa-i18n/textos/en.json` and `es.json`.
- In the UI, use `t('texto em português')` from `ui/src/lib/texto.ts`. Update the English and Spanish catalogs in `ui/src/textos/`.
- Keep source keys, placeholders and keyboard shortcuts consistent. Switch languages in **Settings > Appearance and startup > Prosa language** and check for untranslated or clipped text. Keep all three README and installation guide versions in sync.
