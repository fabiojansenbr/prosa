# Compila só o que o Prosa usa do whisper.cpp fixado em vendor/: o ggml e o whisper.cpp.
cmake_minimum_required(VERSION 3.19)
project(prosa_whisper C CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)

# Todas as bibliotecas numa pasta só, também no gerador do Visual Studio.
set(CMAKE_ARCHIVE_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/lib")
foreach(config DEBUG RELEASE RELWITHDEBINFO MINSIZEREL)
    set(CMAKE_ARCHIVE_OUTPUT_DIRECTORY_${config} "${CMAKE_BINARY_DIR}/lib")
endforeach()

set(BUILD_SHARED_LIBS OFF CACHE BOOL "" FORCE)
set(VENDOR "${CMAKE_CURRENT_SOURCE_DIR}/../vendor/whisper.cpp")
find_package(Threads REQUIRED)
if(GGML_VULKAN)
    # Só os cabeçalhos são usados: a biblioteca é procurada ao abrir o programa (vulkan_loader.cpp).
    # Dizer isto aqui dispensa o pacote dela na compilação.
    set(Vulkan_LIBRARY "carregada-ao-abrir" CACHE STRING "" FORCE)
endif()
add_subdirectory("${VENDOR}/ggml" ggml)
if(MINGW)
    # O ggml tira o "lib" do nome, e sem ele o Rust não acha as bibliotecas do MinGW.
    foreach(lib ggml ggml-base ggml-cpu ggml-vulkan)
        if(TARGET ${lib})
            set_target_properties(${lib} PROPERTIES PREFIX "lib")
        endif()
    endforeach()
endif()

add_library(prosa_whisper STATIC
    "${VENDOR}/src/whisper.cpp"
    "${VENDOR}/src/aneforge/whisper-aneforge.cpp"
    shim.cpp
)
if(GGML_VULKAN)
    target_sources(prosa_whisper PRIVATE vulkan_loader.cpp)
    if(CMAKE_SYSTEM_NAME STREQUAL "Linux")
        target_sources(prosa_whisper PRIVATE exit.cpp)
    endif()
    find_package(Vulkan REQUIRED)
    target_include_directories(prosa_whisper PRIVATE ${Vulkan_INCLUDE_DIRS})
endif()
target_include_directories(prosa_whisper PRIVATE "${VENDOR}/include" "${VENDOR}/src")
target_compile_definitions(prosa_whisper PRIVATE WHISPER_VERSION="1.9.6")
if(MSVC)
    target_compile_options(prosa_whisper PRIVATE /utf-8)
    target_compile_definitions(prosa_whisper PRIVATE _CRT_SECURE_NO_WARNINGS _DISABLE_CONSTEXPR_MUTEX_CONSTRUCTOR)
    target_compile_definitions(ggml-base PRIVATE _DISABLE_CONSTEXPR_MUTEX_CONSTRUCTOR)
endif()
target_link_libraries(prosa_whisper PUBLIC ggml Threads::Threads)
