"""Confere cancelamento, falha de alocação e retomada em uma cópia temporária do motor."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


def preparar(pasta):
    origem = Path(__file__).resolve().parents[2] / "crates/prosa-local"
    nativo = pasta / "native"
    vendor = pasta / "vendor/whisper.cpp"
    shutil.copytree(origem / "native", nativo)
    shutil.copytree(origem / "vendor/whisper.cpp", vendor)
    fonte = vendor / "src/whisper.cpp"
    texto = fonte.read_text(encoding="utf-8")
    trecho = """ggml_cgraph * gf = whisper_build_graph_conv(wctx, wstate);

        if (!ggml_backend_sched_alloc_graph(sched, gf))"""
    if texto.count(trecho) != 1:
        raise RuntimeError("Confira o ponto de falha do grafo de convolução no whisper.cpp")
    alterado = trecho.replace("if (!", "extern bool prosa_teste_falha_conv();\n"
                              "        if (prosa_teste_falha_conv() || !")
    fonte.write_text(texto.replace(trecho, alterado), encoding="utf-8")
    shutil.copyfile(Path(__file__).with_suffix(".cpp"), nativo / "cancelamento.cpp")
    with (nativo / "CMakeLists.txt").open("a", encoding="utf-8") as cmake:
        cmake.write("""
add_executable(cancelamento cancelamento.cpp)
target_link_libraries(cancelamento PRIVATE prosa_whisper)
set_target_properties(cancelamento PROPERTIES
    RUNTIME_OUTPUT_DIRECTORY_RELEASE "${CMAKE_BINARY_DIR}/bin")
""")


def testar(pasta, modelo):
    build = pasta / "build"
    opcoes = ["NATIVE", "OPENMP", "CCACHE", "ALL_WARNINGS", "METAL", "BLAS", "VULKAN", "CUDA"]
    subprocess.run(["cmake", "-S", pasta / "native", "-B", build, "-DCMAKE_BUILD_TYPE=Release",
                    *(f"-DGGML_{nome}=OFF" for nome in opcoes)], check=True)
    subprocess.run(["cmake", "--build", build, "--config", "Release", "--target", "cancelamento",
                    "--parallel", "2"], check=True)
    exe = build / "bin" / ("cancelamento.exe" if os.name == "nt" else "cancelamento")
    resultado = subprocess.run([exe, modelo], env=dict(os.environ, PROSA_WHISPER_LOG="1"),
                               stderr=subprocess.PIPE, text=True, encoding="utf-8", errors="replace")
    log = resultado.stderr
    falha = log.partition("[falha]\n")[2].partition("[retomada]\n")[0]
    if (resultado.returncode != 0 or "encoder_begin_callback" in log
            or log.count("failed to eval") != 1
            or "whisper_prosa_encode: failed to eval" not in falha.splitlines()):
        sys.stderr.write(log)
        raise SystemExit("O estado ou o diagnóstico do codificador divergiu do esperado")
    print("Somente a falha de alocação gerou aviso de avaliação.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("modelo", type=Path, help="Modelo local Small Q8_0")
    args = parser.parse_args()
    if not args.modelo.is_file():
        parser.error("Informe o arquivo local do modelo")
    with tempfile.TemporaryDirectory(prefix="prosa-motor-") as tmp:
        preparar(Path(tmp))
        testar(Path(tmp), args.modelo.resolve())
