// Teste exclusivo do contêiner. Devolve EINTR uma vez, sem repetir a chamada.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/epoll.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>

// pulseaudio 0.3.2 usa uma thread sem nome. O reactor registra o socket com
// mio::Token(1) e espera até 1024 eventos, sem prazo. Confira também o destino.
static int cliente_pulse(int fd) {
    char info[64], linha[256], caminho[256];
    snprintf(info, sizeof(info), "/proc/self/fdinfo/%d", fd);
    snprintf(caminho, sizeof(caminho), "%s/pulse/native", getenv("XDG_RUNTIME_DIR"));
    FILE *f = fopen(info, "re");
    if (!f) return 0;
    int encontrado = 0;
    while (fgets(linha, sizeof(linha), f)) {
        int alvo;
        unsigned long long token;
        struct sockaddr_un par = {0};
        socklen_t tamanho = sizeof(par);
        if (sscanf(linha, "tfd: %d events: %*x data: %llx", &alvo, &token) == 2 &&
            token == 1 && getpeername(alvo, (struct sockaddr *)&par, &tamanho) == 0 &&
            par.sun_family == AF_UNIX && !strcmp(par.sun_path, caminho)) {
            encontrado = 1;
            break;
        }
    }
    fclose(f);
    return encontrado;
}

int epoll_wait(int fd, struct epoll_event *events, int count, int timeout) {
    static _Thread_local int interrompido = -1;
    int (*original)(int, struct epoll_event *, int, int) = dlsym(RTLD_NEXT, "epoll_wait");
    if (!original) {
        errno = ENOSYS;
        return -1;
    }
    if (timeout == -1 && count == 1024) {
        char pedido[64];
        snprintf(pedido, sizeof(pedido), "/work/interromper-%d", getpid());
        if (interrompido == fd) {
            fprintf(stderr, "pulse retomado pid=%d tid=%d fd=%d\n", getpid(), gettid(), fd);
            interrompido = -1;
        } else if (access(pedido, F_OK) == 0 && cliente_pulse(fd) && unlink(pedido) == 0) {
            fprintf(stderr, "pulse EINTR pid=%d tid=%d fd=%d\n", getpid(), gettid(), fd);
            interrompido = fd;
            errno = EINTR;
            return -1;
        }
    }
    return original(fd, events, count, timeout);
}
