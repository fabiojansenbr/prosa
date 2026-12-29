// Ligado somente à cópia do motor preparada por cancelamento.py.
#include <cstdio>
#include <vector>

extern "C" {
struct ps_ctx;
void ps_quiet();
ps_ctx * ps_open(const char *, int);
void ps_close(ps_ctx *);
int ps_mel(ps_ctx *, const float *, int, int, int);
int ps_encode(ps_ctx *, int, bool (*)(void *), void *);
}

static bool falhar = false;

// Chamado no lugar da primeira alocação do grafo de convolução, uma única vez.
bool prosa_teste_falha_conv() {
    if (!falhar) return false;
    falhar = false;
    return true;
}

struct Pedido {
    bool cancelar;
    int consultas = 0;
};

static bool interromper(void * dados) {
    auto & pedido = *static_cast<Pedido *>(dados);
    ++pedido.consultas;
    return pedido.cancelar;
}

int main(int argc, char ** argv) {
    if (argc != 2) return 2;
    ps_quiet(); // O roteiro ativa PROSA_WHISPER_LOG antes da primeira mensagem.
    auto * motor = ps_open(argv[1], -1);
    if (!motor) {
        std::fputs("Erro ao abrir o modelo na CPU\n", stderr);
        return 2;
    }
    const std::vector<float> pcm(32000, 0.1f);
    auto testar = [&](const char * caso, bool cancelar, bool injetar, int esperado) {
        std::fprintf(stderr, "[%s]\n", caso);
        if (ps_mel(motor, pcm.data(), static_cast<int>(pcm.size()), 2, 128) != 0) {
            std::fputs("Erro ao preparar o espectrograma\n", stderr);
            return false;
        }
        Pedido pedido{cancelar};
        falhar = injetar;
        const int codigo = ps_encode(motor, 2, interromper, &pedido);
        std::printf("%s resultado=%d consultas=%d\n", caso, codigo, pedido.consultas);
        // A falha deve chegar antes da primeira consulta de cancelamento.
        return codigo == esperado && !falhar && (injetar ? pedido.consultas == 0 : pedido.consultas > 0);
    };
    const bool cancelou = testar("cancelamento", true, false, 1);
    const bool falhou = testar("falha", false, true, -1);
    const bool retomou = testar("retomada", false, false, 0);
    ps_close(motor);
    return cancelou && falhou && retomou ? 0 : 1;
}
