// O Sway sem dispositivos não anuncia um ponteiro ao GTK. Cria um só para o clique.
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include <wayland-client.h>
#include "ponteiro.h"

static struct zwlr_virtual_pointer_manager_v1 *gerente;

static void global(void *dados, struct wl_registry *r, uint32_t id,
                   const char *tipo, uint32_t versao) {
    if (!strcmp(tipo, zwlr_virtual_pointer_manager_v1_interface.name))
        gerente = wl_registry_bind(r, id, &zwlr_virtual_pointer_manager_v1_interface, 1);
}

static void remover(void *dados, struct wl_registry *r, uint32_t id) {}

static uint32_t agora(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec * 1000 + t.tv_nsec / 1000000;
}

int main(int argc, char **argv) {
    struct wl_display *tela = wl_display_connect(NULL);
    if (!tela || argc != 3) return 1;
    struct wl_registry *registro = wl_display_get_registry(tela);
    const struct wl_registry_listener eventos = {global, remover};
    wl_registry_add_listener(registro, &eventos, NULL);
    wl_display_roundtrip(tela);
    if (!gerente) return 2;
    struct zwlr_virtual_pointer_v1 *p =
        zwlr_virtual_pointer_manager_v1_create_virtual_pointer(gerente, NULL);
    wl_display_roundtrip(tela);
    usleep(150000);
    zwlr_virtual_pointer_v1_motion_absolute(p, agora(), atoi(argv[1]), atoi(argv[2]), 1280, 800);
    zwlr_virtual_pointer_v1_frame(p);
    wl_display_roundtrip(tela);
    usleep(80000);
    for (int estado = 1; estado >= 0; estado--) {
        zwlr_virtual_pointer_v1_button(p, agora(), 0x110, estado);
        zwlr_virtual_pointer_v1_frame(p);
        wl_display_roundtrip(tela);
        usleep(80000);
    }
    wl_display_disconnect(tela);
    return 0;
}
