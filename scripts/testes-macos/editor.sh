#!/bin/bash
# Executa em uma sessão gráfica do macOS. Não pede permissões.
set -euo pipefail
if [[ $(uname -s) != Darwin ]]; then
    echo 'Este ensaio requer AppKit no macOS.' >&2
    exit 1
fi
cd "$(dirname "$0")/../.."
if ! command -v cargo >/dev/null; then
    export PATH="$HOME/.cargo/bin:$PATH"
fi

# Compilar o ensaio junto das funções privadas do backend sem mudar a API instalada.
tmp=$(mktemp -d "${TMPDIR:-/tmp}/prosa-editor.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT
cp Cargo.toml Cargo.lock "$tmp/"
mkdir "$tmp/crates"
for sibling in prosa prosa-core prosa-i18n prosa-local vendor; do
    ln -s "$PWD/crates/$sibling" "$tmp/crates/$sibling"
done
cp -R crates/prosa-platform "$tmp/crates/"
src="$tmp/crates/prosa-platform/src"
mkdir -p "$src/bin"
{
    echo '#![allow(dead_code)]'
    cat "$src/macos.rs"
    echo '#[path = "../keys.rs"] mod keys;'
    cat scripts/testes-macos/editor.rs
} >"$src/bin/editor.rs"
cargo run --manifest-path "$tmp/Cargo.toml" --offline --locked -p prosa-platform --bin editor
