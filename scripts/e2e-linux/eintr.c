// Controle de diagnóstico para o processo do Prosa no contêiner emulado.
// Uma espera infinita interrompida pode ser retomada sem redefinir um prazo.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <stdio.h>
#include <sys/epoll.h>
#include <unistd.h>

int epoll_wait(int fd, struct epoll_event *events, int count, int timeout) {
    int (*original)(int, struct epoll_event *, int, int) = dlsym(RTLD_NEXT, "epoll_wait");
    if (!original) {
        errno = ENOSYS;
        return -1;
    }
    for (;;) {
        int result = original(fd, events, count, timeout);
        if (result >= 0 || errno != EINTR || timeout != -1)
            return result;
        fprintf(stderr, "controle EINTR pid=%d fd=%d\n", getpid(), fd);
    }
}
