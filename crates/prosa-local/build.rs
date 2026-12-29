//! Compila o whisper.cpp de `vendor/` e diz ao Cargo o que ligar.
use std::{env, process::Command};

fn main() {
    for path in ["native", "vendor/whisper.cpp"] {
        println!("cargo:rerun-if-changed={path}");
    }
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let toolchain = env::var("CARGO_CFG_TARGET_ENV").unwrap();
    let on = |feature: &str| env::var_os(format!("CARGO_FEATURE_{feature}")).is_some();
    let (apple, windows) = (os == "macos", os == "windows");
    // Nos Macs com Intel o ggml não tem as instruções de GPU de que o Metal dele depende.
    let metal = on("GPU") && apple && arch == "aarch64";
    let vulkan = on("GPU") && !apple;
    let cuda = on("CUDA");
    assert!(!(cuda && apple), "não há CUDA no macOS");

    if apple && env::var_os("MACOSX_DEPLOYMENT_TARGET").is_none() {
        // Sem isto o código em C sairia exigindo a versão do macOS deste computador.
        env::set_var("MACOSX_DEPLOYMENT_TARGET", "11.0");
    }
    println!("cargo:rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");

    let mut c = cmake::Config::new("native");
    // Sem otimização a transcrição fica lenta demais até para testar.
    c.profile("Release").build_target("prosa_whisper");
    let mut set = |name: &str, on: bool| {
        c.define(name, if on { "ON" } else { "OFF" });
    };
    // O programa roda em outro computador: nada de instruções que só este tem.
    set("GGML_NATIVE", false);
    // Sem libgomp nem ccache: menos uma dependência do pacote e o mesmo resultado em toda máquina.
    set("GGML_OPENMP", false);
    set("GGML_CCACHE", false);
    set("GGML_ALL_WARNINGS", false);
    set("GGML_METAL", metal);
    set("GGML_METAL_EMBED_LIBRARY", metal);
    set("GGML_METAL_NDEBUG", metal);
    set("GGML_BLAS", apple);
    set("GGML_VULKAN", vulkan);
    set("GGML_CUDA", cuda);
    if arch == "x86_64" {
        // Todo processador desde 2013 (Haswell) e 2015 (Excavator) tem isto; `cpu_supported`
        // confere antes de carregar.
        for name in ["SSE42", "AVX", "AVX2", "BMI2", "FMA", "F16C"] {
            set(&format!("GGML_{name}"), true);
        }
    }
    if os == "linux" && arch == "aarch64" {
        c.define("GGML_CPU_ARM_ARCH", "armv8.2-a+dotprod+fp16");
    }
    if toolchain == "msvc" {
        // Dentro do programa, como o Tauri já faz com a do Rust: a DLL do C++ (MSVCP140) não vem com
        // o Windows, e sem ela o Prosa nem abriria.
        c.define("CMAKE_MSVC_RUNTIME_LIBRARY", "MultiThreaded");
    }
    println!("cargo:rerun-if-env-changed=VULKAN_SDK");
    let out = c.build();

    println!("cargo:rustc-link-search=native={}/build/lib", out.display());
    // Quem usa vem antes de quem é usado: o ligador do GNU lê uma vez só.
    let mut libs = vec!["prosa_whisper", "ggml"];
    libs.extend(metal.then_some("ggml-metal"));
    libs.extend(vulkan.then_some("ggml-vulkan"));
    libs.extend(cuda.then_some("ggml-cuda"));
    libs.extend(apple.then_some("ggml-blas"));
    libs.extend(["ggml-cpu", "ggml-base"]);
    for lib in libs {
        println!("cargo:rustc-link-lib=static={lib}");
    }
    if apple {
        println!("cargo:rustc-link-lib=framework=Accelerate");
        println!("cargo:rustc-link-lib=framework=Foundation");
        if metal {
            println!("cargo:rustc-link-lib=framework=Metal");
            println!("cargo:rustc-link-lib=framework=MetalKit");
        }
        println!("cargo:rustc-link-lib=c++");
        // O código do Metal pergunta a versão do macOS por uma função que só existe na biblioteca
        // do próprio compilador, e o Rust não a liga sozinho.
        let dir = Command::new("clang").arg("-print-runtime-dir").output();
        let dir = String::from_utf8(dir.expect("falta o clang").stdout).unwrap();
        println!("cargo:rustc-link-search=native={}", dir.trim());
        println!("cargo:rustc-link-lib=static=clang_rt.osx");
    } else if toolchain != "msvc" {
        println!("cargo:rustc-link-lib=stdc++");
    }
    if os == "linux" {
        println!("cargo:rustc-link-lib=dl");
        if vulkan {
            println!("cargo:rustc-link-arg=-Wl,--wrap=exit");
            // O Cargo só repassa metadados aos consumidores diretos da biblioteca.
            println!("cargo:wrap_exit=1");
        }
    }
    if windows {
        println!("cargo:rustc-link-lib=advapi32");
    }
    if cuda {
        println!("cargo:rerun-if-env-changed=CUDA_PATH");
        let root = env::var("CUDA_PATH").unwrap_or_else(|_| "/opt/cuda".into());
        let dir = if windows { "lib/x64" } else { "lib64" };
        println!("cargo:rustc-link-search=native={root}/{dir}");
        for lib in ["cudart", "cublas", "cublasLt", "cuda"] {
            println!("cargo:rustc-link-lib={lib}");
        }
    }
}
