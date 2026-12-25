// Fronteira em C entre o Rust e o whisper.cpp. Só tipos simples passam por aqui, então uma versão
// nova do whisper.cpp não muda a disposição de nada do lado do Rust, e nenhuma exceção escapa.
#include "whisper.h"
#include "ggml-backend.h"

#include <algorithm>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <mutex>
#include <vector>

// Acréscimo nosso ao whisper.cpp; ver vendor/whisper.cpp/PROSA.md.
bool whisper_prosa_keep_silence(struct whisper_context * ctx);
bool whisper_prosa_use_silence(struct whisper_context * ctx, int frames);
int whisper_prosa_encode(struct whisper_context * ctx, int n_threads, ggml_abort_callback abort, void * data);

struct ps_ctx {
    whisper_context * wctx = nullptr;
    std::mutex busy;
};

static std::mutex all_mutex;
static std::vector<ps_ctx *> all;
static bool closing = false;

// O Metal derruba o processo na saída se ainda houver um modelo aberto. Esta função entra na fila
// de saída depois das do ggml, logo roda antes delas.
static void release_all() {
    std::lock_guard<std::mutex> list(all_mutex);
    closing = true;
    for (ps_ctx * c : all) {
        std::lock_guard<std::mutex> lock(c->busy);
        whisper_free(c->wctx);
        c->wctx = nullptr;
    }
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

void ps_quiet() {
    whisper_log_set(on_log, nullptr);
    ggml_log_set(on_log, nullptr);
}

const char * ps_version() { return whisper_version(); }

// Placas de vídeo na ordem em que o whisper.cpp as numera.
int ps_gpu_count() {
    try {
        int n = 0;
        for (size_t i = 0; i < ggml_backend_dev_count(); ++i) n += is_gpu(ggml_backend_dev_get(i));
        return n;
    } catch (...) {
        return 0;
    }
}

int ps_gpu(int index, char * backend, char * name, size_t cap, int * integrated, uint64_t * free, uint64_t * total) {
    try {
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
    try {
        auto params = whisper_context_default_params();
        params.use_gpu = gpu >= 0;
        params.gpu_device = std::max(gpu, 0);
        params.flash_attn = true; // o silêncio guardado depende disto
        whisper_context * wctx = whisper_init_from_file_with_params(path, params);
        if (!wctx) return nullptr;
        auto * c = new ps_ctx;
        c->wctx = wctx;
        std::lock_guard<std::mutex> list(all_mutex);
        static const int registered = atexit(release_all);
        (void) registered;
        if (closing) {
            whisper_free(wctx);
            delete c;
            return nullptr;
        }
        all.push_back(c);
        return c;
    } catch (...) {
        return nullptr;
    }
}

void ps_close(ps_ctx * c) {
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
        // O whisper.cpp só aceita mudar `audio_ctx` por aqui; parar antes do codificador deixa o
        // resto do trabalho com `ps_encode` e `ps_decode`.
        auto params = whisper_full_default_params(WHISPER_SAMPLING_GREEDY);
        params.n_threads = threads;
        params.language = "en";
        params.audio_ctx = audio_ctx;
        params.no_context = true;
        params.encoder_begin_callback = [](whisper_context *, whisper_state *, void *) { return false; };
        return whisper_full(w, params, pcm, n);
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
    return guarded(c, -1, [&](whisper_context * w) { return whisper_prosa_encode(w, threads, stop, data); });
}

// Notas (`logits`) do último token, válidas até a próxima chamada; nulo em caso de erro.
const float * ps_decode(ps_ctx * c, const int32_t * tokens, int n, int past, int threads) {
    return guarded(c, (const float *) nullptr, [&](whisper_context * w) -> const float * {
        if (whisper_decode(w, tokens, n, past, threads)) return nullptr;
        return whisper_get_logits(w) + (size_t) (n - 1) * whisper_n_vocab(w);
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
