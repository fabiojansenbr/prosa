#!/bin/sh
# Roda uma etapa do estudo. Uma etapa por vez, com a máquina parada: as medidas de tempo e de
# processador não valem com outra carga ao lado.
#
#     AUDIOS=... MODELOS=... TINY=... SAIDA=... sh rodar.sh precisao|vozes|cpu|ditado|aovivo|semfala|longo|idioma|termos
#
# AUDIOS   pasta escrita por preparar.py (com `--vozes` para a etapa `vozes`), termos.py e sem-fala.py
# MODELOS  pasta com ggml-base-q8_0.bin, ggml-small-q8_0.bin e ggml-large-v3-turbo-q8_0.bin
# TINY     pasta com en-es-it-pt.tzf, silero_vad.onnx e tinylid.bin, já fora do .gz
# SAIDA    pasta dos resultados; cada rodada vira um .jsonl
set -eu
cd "$(dirname "$0")/../bancada"
cargo build --release --locked
B=target/release/bancada-tinyasr
mkdir -p "$SAIDA"
WHISPER="base-q8_0 small-q8_0 large-v3-turbo-q8_0"

tiny() { # modo, nome da rodada, idioma, resto
    modo=$1 nome=$2 idioma=$3
    shift 3
    rm -f "$SAIDA/$nome.jsonl"
    "$B" "$modo" --motor tinyasr --modelo "$TINY/en-es-it-pt.tzf" --vad "$TINY/silero_vad.onnx" \
        --idioma "$idioma" --saida "$SAIDA/$nome.jsonl" "$@"
}

whisper() { # modo, nome da rodada, modelo, idioma, resto
    modo=$1 nome=$2 modelo=$3 idioma=$4
    shift 4
    rm -f "$SAIDA/$nome.jsonl"
    "$B" "$modo" --motor whisper --modelo "$MODELOS/ggml-$modelo.bin" \
        --idioma "$idioma" --saida "$SAIDA/$nome.jsonl" "$@"
}

case "$1" in
precisao)
    for l in pt en es pt-ruido; do
        tiny arquivo "arquivo-$l-tinyasr" "${l%-ruido}" --lista "$AUDIOS/$l.lista"
    done
    tiny arquivo arquivo-pt-tinyasr-guloso pt --feixe 1 --lista "$AUDIOS/pt.lista"
    tiny arquivo arquivo-pt-tinyasr-4threads pt --threads 4 --lista "$AUDIOS/pt.lista"
    for m in $WHISPER; do
        for l in pt en es pt-ruido; do
            whisper arquivo "arquivo-$l-whisper-$m" "$m" "${l%-ruido}" --lista "$AUDIOS/$l.lista"
        done
    done
    ;;
vozes)
    tiny arquivo arquivo-cv-tinyasr pt --lista "$AUDIOS/cv.lista"
    for m in $WHISPER; do
        whisper arquivo "arquivo-cv-whisper-$m" "$m" pt --lista "$AUDIOS/cv.lista"
    done
    ;;
cpu)
    # Velocidade sem placa de vídeo: as 60 primeiras falas em português.
    head -60 "$AUDIOS/pt.lista" > "$SAIDA/pt60.lista"
    tiny arquivo cpu-tinyasr pt --lista "$SAIDA/pt60.lista"
    tiny arquivo cpu-tinyasr-4threads pt --threads 4 --lista "$SAIDA/pt60.lista"
    for m in $WHISPER; do
        whisper arquivo "cpu-whisper-$m" "$m" pt --aparelho cpu --lista "$SAIDA/pt60.lista"
    done
    ;;
ditado)
    # Ditados curtos falados em tempo real: as 40 primeiras falas em português de até 9 s.
    tiny ditado ditado-tinyasr pt --lista "$AUDIOS/curtas.lista"
    for m in $WHISPER; do
        whisper ditado "ditado-whisper-$m" "$m" pt --lista "$AUDIOS/curtas.lista"
    done
    whisper ditado ditado-whisper-small-q8_0-cpu small-q8_0 pt --aparelho cpu --lista "$AUDIOS/curtas.lista"
    ;;
aovivo)
    tiny aovivo aovivo-tinyasr pt "$AUDIOS/continuo.wav"
    tiny aovivo aovivo-tinyasr-economico pt --economico "$AUDIOS/continuo.wav"
    for m in $WHISPER; do
        whisper aovivo "aovivo-whisper-$m" "$m" pt "$AUDIOS/continuo.wav"
    done
    whisper aovivo aovivo-whisper-small-q8_0-legendas small-q8_0 pt --legendas "$AUDIOS/continuo.wav"
    whisper aovivo aovivo-whisper-small-q8_0-cpu small-q8_0 pt --aparelho cpu "$AUDIOS/continuo.wav"
    whisper aovivo aovivo-whisper-base-q8_0-cpu base-q8_0 pt --aparelho cpu "$AUDIOS/continuo.wav"
    whisper aovivo aovivo-whisper-small-q8_0-reuniao small-q8_0 pt --reuniao "$AUDIOS/continuo.wav"
    whisper aovivo aovivo-whisper-large-v3-turbo-q8_0-reuniao large-v3-turbo-q8_0 pt --reuniao "$AUDIOS/continuo.wav"
    ;;
semfala)
    for a in silencio ruido avisos; do
        tiny aovivo "semfala-$a-tinyasr" pt "$AUDIOS/sem-fala/$a.wav"
        for m in $WHISPER; do
            whisper aovivo "semfala-$a-whisper-$m" "$m" pt "$AUDIOS/sem-fala/$a.wav"
        done
    done
    ;;
longo)
    # Uma hora de áudio em uma sessão e, depois, em duas ao mesmo tempo (sistema e microfone).
    tiny longo longo-tinyasr pt --voltas 10 "$AUDIOS/continuo.wav"
    tiny longo longo-tinyasr-2pistas pt --voltas 10 --pistas 2 "$AUDIOS/continuo.wav"
    ;;
idioma)
    for l in pt en es; do
        for s in 3 5 10; do
            rm -f "$SAIDA/idioma-$l-${s}s.jsonl"
            "$B" idioma --lid "$TINY/tinylid.bin" --vad "$TINY/silero_vad.onnx" --candidatos pt,en,es \
                --segundos "$s" --saida "$SAIDA/idioma-$l-${s}s.jsonl" --lista "$AUDIOS/$l.lista"
        done
    done
    ;;
termos)
    P=$(cat "$AUDIOS/termos.palavras")
    tiny arquivo termos-tinyasr-sem pt --lista "$AUDIOS/termos.lista"
    tiny arquivo termos-tinyasr-com pt --palavras "$P" --lista "$AUDIOS/termos.lista"
    for r in 3 6; do
        tiny arquivo "termos-tinyasr-reforco$r" pt --palavras "$P" --reforco "$r" --lista "$AUDIOS/termos.lista"
    done
    for m in small-q8_0 large-v3-turbo-q8_0; do
        whisper arquivo "termos-whisper-$m-sem" "$m" pt --lista "$AUDIOS/termos.lista"
        whisper arquivo "termos-whisper-$m-com" "$m" pt --palavras "$P" --lista "$AUDIOS/termos.lista"
    done
    ;;
*)
    sed -n 2,11p "$0"
    exit 2
    ;;
esac
