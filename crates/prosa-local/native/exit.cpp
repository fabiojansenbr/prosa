// Objeto separado para não exigir __real_exit de consumidores que não
// optaram por --wrap=exit. O código de saída continua sendo o do chamador.
extern "C" {
void ps_before_exit();
[[noreturn]] void __real_exit(int);
[[noreturn]] void __wrap_exit(int status) {
    ps_before_exit();
    __real_exit(status);
}
}
