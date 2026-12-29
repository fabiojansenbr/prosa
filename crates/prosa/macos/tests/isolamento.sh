#!/bin/bash
# Por padrão, compila os aplicativos e executa somente a prova sintética.
set -euo pipefail
if [[ $# -gt 1 || ( $# -eq 1 && "$1" != --ao-vivo && "$1" != --verificar ) ]]; then
    echo "Uso: bash $0 [--verificar | --ao-vivo]" >&2
    exit 2
fi
cd "$(dirname "$0")"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
flags=(-mmacosx-version-min=13.0 -fobjc-arc -fblocks -Wall -Wextra -Werror -framework AppKit)
a=1000
b=1550
build_app() {
    local name="ProsaTom$1"
    local contents="$out/$name.app/Contents"
    mkdir -p "$contents/MacOS"
    cat > "$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>dev.prosa.test.$name</string>
<key>CFBundleExecutable</key><string>$name</string>
<key>CFBundleName</key><string>$name</string>
<key>CFBundleVersion</key><string>1</string>
<key>CFBundlePackageType</key><string>APPL</string>
</dict></plist>
PLIST
    xcrun clang "${flags[@]}" -framework AVFoundation -DTOM="$2" tom.m -o "$contents/MacOS/$name"
    codesign --force --sign - "$out/$name.app"
    codesign --verify --strict "$out/$name.app"
}
if [[ "${1:-}" != --verificar ]]; then
    for test in escuta ciclo abertura; do
        xcrun clang "${flags[@]}" -framework CoreMedia -framework ScreenCaptureKit \
            -framework CoreGraphics -DTOM_A="$a" -DTOM_B="$b" "$test.m" -o "$out/$test"
        "$out/$test"
    done
    build_app A "$a"
    build_app B "$b"
fi
xcrun clang "${flags[@]}" -framework CoreMedia -framework ScreenCaptureKit -framework CoreGraphics \
    -DTOM_A="$a" -DTOM_B="$b" isolamento.m -o "$out/isolamento"
"$out/isolamento" "$@"
