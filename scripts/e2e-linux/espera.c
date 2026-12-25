// Segura a abertura real do modelo até o teste soltar o atalho ou pedir para sair.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

static FILE *abrir(const char *funcao, const char *caminho, const char *modo) {
    FILE *(*original)(const char *, const char *) = dlsym(RTLD_NEXT, funcao);
    if (strstr(caminho, "ggml-") && strstr(caminho, ".bin")) {
        FILE *sinal = original("/work/abrindo", "w");
        if (sinal) fclose(sinal);
        for (int i = 0; i < 1500 && !access("/work/esperar", F_OK); i++)
            usleep(10000);
    }
    return original(caminho, modo);
}

FILE *fopen(const char *p, const char *m) { return abrir("fopen", p, m); }
FILE *fopen64(const char *p, const char *m) { return abrir("fopen64", p, m); }
