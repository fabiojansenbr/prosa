// A ponte nativa de produção envia o PCM diretamente ao detector.
#import "../escuta.m"
#include <stdatomic.h>

// Cada frequência completa um número inteiro de ciclos por janela de 20 ms.
// Em 200 ms, um vazamento de 20% durante 20 ms parecia ter só 2%.
enum { rate = 16000, perSecond = 50, length = rate / perSecond, windows = 2 * perSecond };
_Static_assert(rate % perSecond == 0 && TOM_A % perSecond == 0 && TOM_B % perSecond == 0 &&
               TOM_A > 0 && TOM_A < rate / 2 && TOM_B > 0 && TOM_B < rate / 2 &&
               TOM_A != TOM_B, "tons inválidos");
typedef struct {
    int selected, excluded;
    atomic_bool ready, measuring, failed;
    atomic_int completed;
    double measuringSince, lastWindow;
    int n;
    float recent[length];
    double x, y, otherX, otherY, power;
    double minAmplitude, maxRatio, minPurity;
} Meter;

static Meter meter(int selected, int excluded) {
    return (Meter){.selected = selected, .excluded = excluded, .minAmplitude = 1, .minPurity = 1};
}

static void receiveAt(Meter *m, const float *samples, size_t count, int status, double arrival) {
    if (status < 0) m->failed = true;
    if (status == 1) m->ready = true;
    if (status != 0 || !m->measuring || m->failed) return;
    for (size_t i = 0; i < count && m->completed < windows; i++) {
        double v = samples[i];
        if (!isfinite(v) || fabs(v) > 1) { m->failed = true; return; }
        // O tom completa ciclos inteiros em 20 ms. A amostra que sai tem
        // a mesma fase de referência da que entra. Avaliar todas as janelas
        // deslizantes impede que um vazamento fique dividido entre blocos.
        double old = m->recent[m->n];
        m->recent[m->n] = samples[i];
        double phase = 2 * M_PI * m->n / rate;
        m->x += (v - old) * cos(phase * m->selected);
        m->y += (v - old) * sin(phase * m->selected);
        m->otherX += (v - old) * cos(phase * m->excluded);
        m->otherY += (v - old) * sin(phase * m->excluded);
        m->power += v * v - old * old;
        if (++m->n < length && !m->completed) continue;

        double amplitude = 2 * hypot(m->x, m->y) / length;
        double other = 2 * hypot(m->otherX, m->otherY) / length;
        m->minAmplitude = fmin(m->minAmplitude, amplitude);
        m->maxRatio = fmax(m->maxRatio, other / fmax(amplitude, 1e-12));
        m->minPurity = fmin(m->minPurity, amplitude * amplitude * length / fmax(2 * m->power, 1e-12));

        // O relógio continua avançando em blocos inteiros de 20 ms.
        if (m->n < length) continue;
        m->n = 0;
        // Duas rajadas separadas podem terminar no prazo sem entrega contínua.
        double elapsed = arrival - m->measuringSince;
        double expected = (m->completed + 1) / (double)perSecond;
        if (!isfinite(elapsed) || elapsed < m->lastWindow || elapsed - m->lastWindow > 0.5 ||
            fabs(elapsed - expected) > 0.5) {
            m->failed = true;
            return;
        }
        m->lastWindow = elapsed;
        ++m->completed;
    }
}

static void receive(void *context, const float *samples, size_t count, int status) {
    // Não medir um bloco da estabilização se a captura começar entre a
    // consulta ao relógio e a leitura do indicador atômico.
    if (status == 0 && !((Meter *)context)->measuring) return;
    receiveAt(context, samples, count, status, NSProcessInfo.processInfo.systemUptime);
}

static bool passed(Meter *m) {
    return m->ready && !m->failed && m->completed == windows &&
        m->minAmplitude >= 0.002 && m->minPurity >= 0.90 && m->maxRatio <= pow(10, -30.0 / 20);
}

// Exercita o mesmo receptor com blocos desalinhados das janelas e fase arbitrária.
static bool syntheticRange(int selected, int excluded, double signal, double leak,
                           double noise, int count, int status, bool expected,
                           int leakStart, int leakEnd) {
    Meter m = meter(selected, excluded);
    receive(&m, NULL, 0, 1);
    m.measuring = true;
    for (int start = 0; start < count; start += 193) {
        float buffer[193];
        int size = MIN(193, count - start);
        for (int i = 0; i < size; ++i) {
            double phase = 2 * M_PI * (start + i) / rate;
            double other = start + i >= leakStart && start + i < leakEnd ? leak : 0;
            buffer[i] = signal * sin(phase * selected + 1.1) + other * cos(phase * excluded)
                      + noise * cos(phase * 450);
        }
        receiveAt(&m, buffer, size, 0, (start + size) / (double)rate);
    }
    if (status) receive(&m, NULL, 0, status);
    return passed(&m) == expected;
}

static bool syntheticTiming(double first, double last, bool expected) {
    Meter m = meter(TOM_A, TOM_B);
    receive(&m, NULL, 0, 1);
    m.measuringSince = 100;
    m.measuring = true;
    float tone[length];
    for (int i = 0; i < length; ++i) tone[i] = .02 * sin(2 * M_PI * TOM_A * i / rate);
    for (int i = 0; i < windows; ++i) {
        double elapsed = first + (last - first) * i / (windows - 1);
        receiveAt(&m, tone, length, 0, m.measuringSince + elapsed);
    }
    return passed(&m) == expected;
}

// A distância à janela esperada fica abaixo de 500 ms mesmo com pausas de até 1 s.
static bool syntheticBatches(int firstBatch, int batch, double start, bool expected) {
    Meter m = meter(TOM_A, TOM_B);
    m.ready = m.measuring = true;
    float tone[length];
    for (int i = 0; i < length; ++i) tone[i] = .02 * sin(2 * M_PI * TOM_A * i / rate);
    for (int i = 0; i < windows; ++i) {
        int group = i < firstBatch ? 0 : 1 + (i - firstBatch) / batch;
        receiveAt(&m, tone, length, 0, start + group * batch / (double)perSecond);
    }
    return passed(&m) == expected;
}

static bool synthetic(int selected, int excluded, double signal, double leak,
                      double noise, int count, int status, bool expected) {
    return syntheticRange(selected, excluded, signal, leak, noise, count, status, expected, 0, count);
}

static bool offline(void) {
    int n = length * windows;
    int burst = rate / 50;  // Vazamento de 20% por 20 ms no fim ou entre duas janelas.
    bool ok = synthetic(TOM_A, TOM_B, .02, 0, 0, n, 0, true)
           && synthetic(TOM_B, TOM_A, .02, .0006, 0, n, 0, true)
           && synthetic(TOM_A, TOM_B, .02, .0007, 0, n, 0, false)
           && synthetic(TOM_A, TOM_B, .02, .02, 0, n, 0, false)
           && synthetic(TOM_B, TOM_A, 0, .02, 0, n, 0, false)
           && synthetic(TOM_A, TOM_B, .02, 0, .02, n, 0, false)
           && synthetic(TOM_A, TOM_B, 0, 0, 0, n, 0, false)
           && synthetic(TOM_A, TOM_B, .001, 0, 0, n, 0, false)
           && synthetic(TOM_A, TOM_B, NAN, 0, 0, n, 0, false)
           && synthetic(TOM_A, TOM_B, .02, 0, 0, n - 1, 0, false)
           && synthetic(TOM_A, TOM_B, .02, 0, 0, n, -1, false)
           && syntheticRange(TOM_A, TOM_B, .02, .004, 0, n, 0, false, n - burst, n)
           && syntheticRange(TOM_B, TOM_A, .02, .004, 0, n, 0, false,
                             rate - burst / 2, rate + burst / 2)
           // Um vazamento de 5% dividido ao meio parecia ter apenas 2,5%.
           && syntheticRange(TOM_A, TOM_B, .02, .001, 0, n, 0, false,
                             rate - burst / 2, rate + burst / 2)
           && syntheticRange(TOM_B, TOM_A, .02, .001, 0, n, 0, false,
                             rate - burst / 2, rate + burst / 2)
           // Início fora da grade de 10 ms, nos dois lados do limite de −30 dB.
           && syntheticRange(TOM_A, TOM_B, .02, .00064, 0, n, 0, false,
                             rate + 73, rate + 73 + burst)
           && syntheticRange(TOM_A, TOM_B, .02, .00060, 0, n, 0, true,
                             rate + 73, rate + 73 + burst)
           && syntheticTiming(.02, 2.0, true)
           && syntheticTiming(1.60, 1.60, false)
           && syntheticTiming(2.24, 2.24, false)
           && syntheticBatches(5, 5, .10, true)
           && syntheticBatches(50, 50, .50, false)
           && syntheticBatches(25, 50, .01, false);
    puts(ok ? "Detector offline aprovado (23 casos)." : "Falha no detector offline.");
    return ok;
}

static void tick(void) {
    [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.02]];
}

// LaunchServices fornece a launchDate exigida pela ponte. Executar diretamente
// o binário dentro do .app com NSTask pode deixar a data ausente.
static NSRunningApplication *launchTone(NSWorkspace *desktop, NSString *name, NSURL *gate,
                                        double timeout) {
    NSURL *url = [gate.URLByDeletingLastPathComponent
        URLByAppendingPathComponent:[name stringByAppendingString:@".app"] isDirectory:YES];
    NSWorkspaceOpenConfiguration *config = NSWorkspaceOpenConfiguration.configuration;
    config.arguments = @[@"--emitir", gate.path];
    config.createsNewApplicationInstance = YES;
    config.addsToRecentItems = NO;
    config.promptsUserIfNeeded = NO;
    config.activates = NO;
    __block NSRunningApplication *owned = nil;
    __block bool done = false, expired = false;
    double limit = NSProcessInfo.processInfo.systemUptime + timeout;
    [desktop openApplicationAtURL:url configuration:config
        completionHandler:^(NSRunningApplication *app, NSError *error) {
        // A conclusão vem em uma fila concorrente, inclusive depois do prazo.
        BOOL matches = [app.bundleURL.URLByResolvingSymlinksInPath.path
            isEqualToString:url.URLByResolvingSymlinksInPath.path] &&
            [app.bundleIdentifier isEqualToString:[@"dev.prosa.test." stringByAppendingString:name]];
        @synchronized(config) {
            done = true;
            if (!matches) return;
            if (!error && !expired) { owned = app; return; }
        }
        [app forceTerminate];
    }];
    while (NSProcessInfo.processInfo.systemUptime < limit) {
        @synchronized(config) {
            if (done && (!owned || owned.terminated)) return nil;
            if (done && owned.finishedLaunching && instance(owned) > 0) return owned;
        }
        tick();
    }
    @synchronized(config) {
        expired = true;
        [owned forceTerminate];
    }
    return nil;
}

static bool stopTone(NSRunningApplication *app) {
    if (!app || app.terminated) return true;
    [app terminate];
    double limit = NSProcessInfo.processInfo.systemUptime + 0.4;
    while (!app.terminated && NSProcessInfo.processInfo.systemUptime < limit) tick();
    if (!app.terminated) {
        [app forceTerminate];
        limit = NSProcessInfo.processInfo.systemUptime + 0.4;
        while (!app.terminated && NSProcessInfo.processInfo.systemUptime < limit) tick();
    }
    return app.terminated;
}

static void *connectTone(NSRunningApplication *app, Meter *m) {
    int64_t launched = instance(app);
    return launched > 0 ? prosa_audio_open(m, receive, app.processIdentifier, launched) : NULL;
}

static bool report(Meter *m) {
    bool ok = passed(m);
    printf("%d Hz · %d/%d blocos de 20 ms · ", m->selected, m->completed, windows);
    if (m->completed)
        printf("mínimo %.5f · pureza mínima %.1f%% · ", m->minAmplitude, 100 * m->minPurity);
    if (m->completed && m->minAmplitude >= .002)
        printf("vazamento máximo %.1f dB · ", 20 * log10(fmax(m->maxRatio, 1e-12)));
    puts(ok ? "aprovado" : "falha");
    return ok;
}

static bool live(void) {
    if (!CGPreflightScreenCaptureAccess()) {
        fputs("Permissão prévia de captura ausente. Ensaio cancelado.\n", stderr);
        return false;
    }
    Meter a = meter(TOM_A, TOM_B), b = meter(TOM_B, TOM_A);
    NSURL *dir = NSBundle.mainBundle.executableURL.URLByDeletingLastPathComponent;
    NSURL *gate = [dir URLByAppendingPathComponent:NSUUID.UUID.UUIDString];
    if (![[NSData data] writeToURL:gate options:NSDataWritingWithoutOverwriting error:nil]) return false;
    NSWorkspace *desktop = NSWorkspace.sharedWorkspace;
    NSRunningApplication *first = launchTone(desktop, @"ProsaTomA", gate, 3);
    NSRunningApplication *second = first ? launchTone(desktop, @"ProsaTomB", gate, 3) : nil;
    void *streamA = second ? connectTone(first, &a) : NULL;
    void *streamB = streamA ? connectTone(second, &b) : NULL;
    NSDate *limit = [NSDate dateWithTimeIntervalSinceNow:9];
    bool simultaneous = false;
    while (streamA && streamB && !first.terminated && !second.terminated &&
           !a.failed && !b.failed && limit.timeIntervalSinceNow > 0) {
        if (a.ready && b.ready && !a.measuring) {
            if (![@"emitir" writeToURL:gate atomically:YES encoding:NSUTF8StringEncoding error:nil]) break;
            [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.5]];
            a.measuringSince = b.measuringSince = NSProcessInfo.processInfo.systemUptime;
            a.measuring = true;
            b.measuring = true;
        }
        if (a.measuring) {
            if (a.completed == windows && b.completed == windows) {
                simultaneous = true;
                break;
            }
            if (NSProcessInfo.processInfo.systemUptime - a.measuringSince > 2.5) break;
        }
        tick();
    }
    bool alive = first && second && !first.terminated && !second.terminated;
    if (streamA) prosa_audio_close(streamA);
    if (streamB) prosa_audio_close(streamB);
    bool revoked = [NSFileManager.defaultManager removeItemAtURL:gate error:nil];
    bool stoppedA = stopTone(first), stoppedB = stopTone(second);
    bool okA = report(&a), okB = report(&b);
    bool success = alive && simultaneous && okA && okB && revoked && stoppedA && stoppedB;
    puts(success ? "Isolamento aprovado." : "Isolamento não comprovado.");
    return success;
}

int main(int argc, const char **argv) {
    @autoreleasepool {
        if (argc == 2 && strcmp(argv[1], "--verificar") == 0) {
            bool allowed = CGPreflightScreenCaptureAccess();
            puts(allowed ? "Permissão prévia presente." : "Permissão prévia ausente.");
            return allowed ? 0 : 3;
        }
        if (argc != 1 && (argc != 2 || strcmp(argv[1], "--ao-vivo") != 0)) return 2;
        if (!offline()) return 1;
        return argc == 1 || live() ? 0 : 1;
    }
}
