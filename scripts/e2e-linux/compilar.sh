#!/bin/bash
set -eu
pacman -S --needed --disable-sandbox --noconfirm \
    shaderc spirv-headers vulkan-headers sway gtk4 python-gobject \
    vulkan-icd-loader tesseract tesseract-data-por
mv /usr/bin/glslc /usr/bin/glslc-real
cp /src/scripts/e2e-linux/glslc /usr/bin/glslc
cp -r /src/{Cargo.*,LICENSE,LICENCAS-DE-TERCEIROS.txt,crates,ui,packaging} .
chown -R dev /work /target
if getcap /usr/bin/sway | grep -q cap_; then setcap -r /usr/bin/sway; fi
runuser -u dev -- bash -ec '
    cd ui
    npm ci --no-audit --no-fund
    npm run build
    cd ..
    export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
    export CARGO_PROFILE_RELEASE_OPT_LEVEL=1
    cargo build --locked --release -j3 -p prosa --features cli
'
