// Fronteira em C entre o Rust e o whisper.cpp. Só tipos simples passam por aqui, então uma versão
// nova do whisper.cpp não muda a disposição de nada do lado do Rust, e nenhuma exceção escapa.
#include "whisper.h"
#include "ggml-backend.h"
#ifdef GGML_USE_VULKAN
#    include "ggml-vulkan.h"
#    ifdef __linux__
extern "C" void ggml_vk_prosa_shutdown() noexcept;
#    endif
#endif

#include <algorithm>
#include <atomic>
#include <chrono>
#include <condition_variable>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <mutex>
#include <vector>

// Acréscimo nosso ao whisper.cpp; ver vendor/whisper.cpp/PROSA.md.
int whisper_prosa_mel(struct whisper_context * ctx, const float * pcm, int n, int threads, int audio_ctx);
bool whisper_prosa_keep_silence(struct whisper_context * ctx);
bool whisper_prosa_use_silence(struct whisper_context * ctx, int frames);
int whisper_prosa_encode(struct whisper_context * ctx, int n_threads, ggml_abort_callback abort, void * data);
int whisper_prosa_decode(struct whisper_context * ctx, const whisper_token * tokens, int n, int past, int last, int threads);

struct ps_ctx {
    whisper_context * wctx = nullptr;
    std::mutex busy;
};

static std::mutex all_mutex;
static std::vector<ps_ctx *> all;
static std::condition_variable settled;
static int moving = 0;
static std::atomic<bool> closing{false};

// Quem abre ou fecha um modelo, ou pergunta pelas placas. A saída do programa espera por eles, e
// depois que ela começa ninguém mais entra.
struct Moving {
    const bool allowed;
    Moving() : allowed(enter()) {}
    ~Moving() {
        if (!allowed) return;
        std::lock_guard<std::mutex> list(all_mutex);
        --moving;
        settled.notify_all();
    }
    Moving(const Moving &) = delete;

private:
    static bool enter() {
        std::lock_guard<std::mutex> list(all_mutex);
        if (closing) return false;
        ++moving;
        return true;
    }
};

// O Metal derruba o processo na saída se ainda houver um modelo aberto. Esta função entra na fila
// de saída depois das do ggml, logo roda antes delas.
static void release_all() {
    std::unique_lock<std::mutex> list(all_mutex);
    closing = true;
    // Um driver travado não pode impedir o programa de sair.
    settled.wait_for(list, std::chrono::seconds(10), [] { return moving == 0; });
    for (ps_ctx * c : all) {
        std::lock_guard<std::mutex> lock(c->busy);
        whisper_free(c->wctx);
        c->wctx = nullptr;
    }
#if defined(__linux__) && defined(GGML_USE_VULKAN)
    // O prazo de espera pode ter vencido. Nunca desmonte a GPU enquanto
    // outra thread ainda abre, enumera ou libera dispositivos e modelos.
    if (moving == 0) ggml_vk_prosa_shutdown();
#endif
}

// A lista de aparelhos do ggml pode ganhar as placas depois de criada, então quem a percorre se
// reveza. O Vulkan só entra aqui: carregar o driver já basta para derrubar o programa se ele tiver
// defeito, e escolher o processador precisa evitar isso.
static std::mutex devices_mutex;

static void find_cards() {
#ifdef GGML_USE_VULKAN
    static const bool found = [] {
        if (ggml_backend_reg_t reg = ggml_backend_vk_reg()) ggml_backend_register(reg);
        return true;
    }();
    (void) found;
#endif
}

// Na saída do programa, o que foi criado por último é destruído primeiro. Criar aqui tudo o que o ggml
// deixaria para o meio da abertura faz `release_all` rodar antes de qualquer destruição.
static void prepare_exit() {
    ggml_backend_dev_t cpu = ggml_backend_dev_by_type(GGML_BACKEND_DEVICE_TYPE_CPU);
    std::vector<ggml_backend_buffer_type_t> types;
    for (size_t i = 0; i < ggml_backend_dev_count(); ++i) {
        ggml_backend_dev_t dev = ggml_backend_dev_get(i);
        types.push_back(ggml_backend_dev_buffer_type(dev));
        ggml_backend_dev_host_buffer_type(dev);
    }
    auto more = (ggml_backend_dev_get_extra_bufts_t) ggml_backend_reg_get_proc_address(
        ggml_backend_dev_backend_reg(cpu), "ggml_backend_dev_get_extra_bufts");
    if (more) {
        for (auto * type = more(cpu); type && *type; ++type) types.push_back(*type);
    }
    // Perguntar se a multiplicação serve cria as tabelas de cada tipo de memória.
    for (ggml_backend_buffer_type_t type : types) {
        ggml_context * ctx = ggml_init({8 * ggml_tensor_overhead(), nullptr, true});
        ggml_tensor * weights = ggml_new_tensor_2d(ctx, GGML_TYPE_Q8_0, 256, 256);
        ggml_tensor * product = ggml_mul_mat(ctx, weights, ggml_new_tensor_2d(ctx, GGML_TYPE_F32, 256, 1));
        weights->buffer = ggml_backend_buft_alloc_buffer(type, 0);
        ggml_backend_dev_supports_op(cpu, product);
        ggml_backend_buffer_free(weights->buffer);
        ggml_free(ctx);
    }
    atexit(release_all);
}

// Lê o arquivo do modelo, e desiste no meio se o programa estiver saindo.
static whisper_context * read_model(const char * path, whisper_context_params params) {
    std::ifstream file(std::filesystem::u8path(path), std::ios::binary);
    if (!file) return nullptr;
    whisper_model_loader loader = {};
    loader.context = &file;
    loader.read = [](void * file, void * out, size_t size) {
        // O cabeçalho e o vocabulário são lidos até o fim: um deles pela metade derrubaria o ggml.
        static_cast<std::ifstream *>(file)->read((char *) out, size);
        return size;
    };
    loader.eof = [](void * file) { return closing || static_cast<std::ifstream *>(file)->eof(); };
    loader.close = [](void *) {};
    return whisper_init_with_params(&loader, params);
}

static void on_log(ggml_log_level level, const char * text, void *) {
    static const bool show = getenv("PROSA_WHISPER_LOG") != nullptr;
    if (show && level >= GGML_LOG_LEVEL_INFO) fputs(text, stderr);
}

static void copy(char * out, size_t cap, const char * text) {
    if (!cap) return;
    strncpy(out, text ? text : "", cap - 1);
    out[cap - 1] = 0;
}

static bool is_gpu(ggml_backend_dev_t dev) {
    const auto type = ggml_backend_dev_type(dev);
    return type == GGML_BACKEND_DEVICE_TYPE_GPU || type == GGML_BACKEND_DEVICE_TYPE_IGPU;
}

// Roda `f` com o modelo travado; devolve `fail` se ele já foi liberado ou se houve exceção.
template <typename T, typename F> static T guarded(ps_ctx * c, T fail, F f) {
    try {
        std::lock_guard<std::mutex> lock(c->busy);
        return c->wctx ? f(c->wctx) : fail;
    } catch (...) {
        return fail;
    }
}

extern "C" {

#if defined(__linux__) && defined(GGML_USE_VULKAN)
// O driver pode registrar destruidores enquanto enumera as placas. Esperar só
// no atexit é tarde demais se esses destruidores entrarem na fila depois.
void ps_before_exit() {
    release_all();
}
#endif

void ps_quiet() {
    whisper_log_set(on_log, nullptr);
    ggml_log_set(on_log, nullptr);
}

// Placas de vídeo na ordem em que o whisper.cpp as numera.
int ps_gpu_count() {
    const Moving moving;
    if (!moving.allowed) return 0;
    try {
        std::lock_guard<std::mutex> list(devices_mutex);
        find_cards();
        int n = 0;
        for (size_t i = 0; i < ggml_backend_dev_count(); ++i) n += is_gpu(ggml_backend_dev_get(i));
        return n;
    } catch (...) {
        return 0;
    }
}

int ps_gpu(int index, char * backend, char * name, size_t cap, int * integrated, uint64_t * free, uint64_t * total) {
    const Moving moving;
    if (!moving.allowed) return -1;
    try {
        std::lock_guard<std::mutex> list(devices_mutex);
        for (size_t i = 0; i < ggml_backend_dev_count(); ++i) {
            ggml_backend_dev_t dev = ggml_backend_dev_get(i);
            if (!is_gpu(dev) || index-- > 0) continue;
            size_t f = 0, t = 0;
            ggml_backend_dev_memory(dev, &f, &t);
            copy(backend, cap, ggml_backend_reg_name(ggml_backend_dev_backend_reg(dev)));
            copy(name, cap, ggml_backend_dev_description(dev));
            *integrated = ggml_backend_dev_type(dev) == GGML_BACKEND_DEVICE_TYPE_IGPU;
            *free = f;
            *total = t;
            return 0;
        }
    } catch (...) {
    }
    return -1;
}

// `gpu` negativo usa o processador.
ps_ctx * ps_open(const char * path, int gpu) {
    const Moving moving;
    if (!moving.allowed) return nullptr;
    try {
        std::lock_guard<std::mutex> devices(devices_mutex);
        if (gpu >= 0) find_cards();
        if (closing) return nullptr;
        static const bool prepared = (prepare_exit(), true);
        auto params = whisper_context_default_params();
        params.use_gpu = gpu >= 0;
        params.gpu_device = std::max(gpu, 0);
        params.flash_attn = true; // o silêncio guardado depende disto
        whisper_context * wctx = read_model(path, params);
#if defined(__linux__) && defined(GGML_USE_VULKAN)
        // O primeiro modelo pode ter usado CPU. Na saída normal por retorno
        // de main, precisamos preceder os destruidores instalados pelo driver.
        if (gpu >= 0) {
            static const int after_gpu = atexit(release_all);
            (void) after_gpu;
        }
#endif
        if (!wctx) return nullptr;
        // De novo, por causa do que uma placa só cria com o modelo aberto.
        static const int again = atexit(release_all);
        (void) prepared, (void) again;
        auto * c = new ps_ctx;
        c->wctx = wctx;
        // Se a saída começou agora, ela espera por esta função e solta o modelo em seguida.
        std::lock_guard<std::mutex> list(all_mutex);
        all.push_back(c);
        return c;
    } catch (...) {
        return nullptr;
    }
}

void ps_close(ps_ctx * c) {
    const Moving moving;
    // O programa está saindo: `release_all` já soltou o modelo, ou vai soltar.
    if (!moving.allowed) return;
    {
        std::lock_guard<std::mutex> list(all_mutex);
        all.erase(std::remove(all.begin(), all.end(), c), all.end());
    }
    whisper_free(c->wctx);
    delete c;
}

// Calcula o espectro e o que o codificador vai ler: `audio_ctx` quadros de 20 ms, 0 para 30 s.
int ps_mel(ps_ctx * c, const float * pcm, int n, int threads, int audio_ctx) {
    return guarded(c, -1, [&](whisper_context * w) {
        return whisper_prosa_mel(w, pcm, n, threads, audio_ctx);
    });
}

// Guarda o que acabou de ser codificado, uma janela inteira que termina em silêncio.
bool ps_keep_silence(ps_ctx * c) {
    return guarded(c, false, [&](whisper_context * w) { return whisper_prosa_keep_silence(w); });
}

// Daqui em diante, todo trecho é seguido de `frames` quadros do silêncio guardado.
bool ps_use_silence(ps_ctx * c, int frames) {
    return guarded(c, false, [&](whisper_context * w) { return whisper_prosa_use_silence(w, frames); });
}

// Zero se terminou, 1 se `stop` pediu para parar no meio, negativo em caso de erro.
int ps_encode(ps_ctx * c, int threads, bool (*stop)(void *), void * data) {
    struct Ask { bool (*stop)(void *); void * data; } ask{stop, data};
    const auto either = [](void * p) {
        const auto * ask = static_cast<Ask *>(p);
        return closing || ask->stop(ask->data);
    };
    return guarded(c, -1, [&](whisper_context * w) { return whisper_prosa_encode(w, threads, either, &ask); });
}

// Copia para `out` as notas (`logits`) dos `last` últimos tokens, uma linha por token. Zero se deu certo.
int ps_decode(ps_ctx * c, const int32_t * tokens, int n, int past, int last, int threads, float * out) {
    return guarded(c, -1, [&](whisper_context * w) {
        if (whisper_prosa_decode(w, tokens, n, past, last, threads)) return -1;
        const size_t row = whisper_n_vocab(w);
        memcpy(out, whisper_get_logits(w) + (n - last) * row, last * row * sizeof(float));
        return 0;
    });
}

int ps_tokenize(ps_ctx * c, const char * text, int32_t * out, int cap) {
    return guarded(c, 0, [&](whisper_context * w) { return whisper_tokenize(w, text, out, cap); });
}

int ps_piece(ps_ctx * c, int32_t token, char * out, int cap) {
    return guarded(c, 0, [&](whisper_context * w) {
        const char * s = whisper_token_to_str(w, token);
        const int n = std::min((int) strlen(s), cap);
        memcpy(out, s, n);
        return n;
    });
}

// Tamanho do vocabulário e tokens especiais, na ordem de `Special` em ffi.rs.
int ps_special(ps_ctx * c, int32_t * out) {
    return guarded(c, -1, [&](whisper_context * w) {
        const int32_t v[] = {
            whisper_n_vocab(w), whisper_token_eot(w), whisper_token_sot(w), whisper_token_prev(w),
            whisper_token_nosp(w), whisper_token_not(w), whisper_token_beg(w), whisper_token_transcribe(w),
            whisper_is_multilingual(w), whisper_n_text_ctx(w), whisper_n_audio_ctx(w), whisper_n_vocab(w) - 51765 - whisper_is_multilingual(w),
        };
        std::copy(std::begin(v), std::end(v), out);
        return 0;
    });
}

int32_t ps_lang_token(ps_ctx * c, int id) {
    return guarded(c, -1, [&](whisper_context * w) { return whisper_token_lang(w, id); });
}

int ps_lang_id(const char * code) { return whisper_lang_id(code); }

}
