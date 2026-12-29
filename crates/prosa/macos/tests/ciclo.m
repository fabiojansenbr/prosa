// Testar a ponte real sem iniciar captura, observar apps do Mac ou pedir permissão.
// Os substitutos só existem neste executável. A entrega do PCM usa o CoreMedia.
#import <AppKit/AppKit.h>
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#import <CoreMedia/CoreMedia.h>
#include <assert.h>
#ifdef NDEBUG
#error "A prova exige asserções ativas."
#endif

@interface TestProcess : NSObject
@property pid_t processIdentifier;
@property(copy) NSDate *launchDate;
@property BOOL terminated;
@end

static NSArray<TestProcess *> *apps;
static NSNotificationCenter *events;
@implementation TestProcess
+ (TestProcess *)runningApplicationWithProcessIdentifier:(pid_t)pid {
    for (TestProcess *app in apps) if (app.processIdentifier == pid) return app;
    return nil;
}
- (pid_t)processID { return _processIdentifier; }
- (NSString *)bundleIdentifier { return @"test.aula"; }
- (NSString *)localizedName { return @"Aula"; }
- (NSApplicationActivationPolicy)activationPolicy { return NSApplicationActivationPolicyRegular; }
@end

@interface TestDesktop : NSObject
@end
@implementation TestDesktop
+ (TestDesktop *)sharedWorkspace { return [TestDesktop new]; }
+ (NSNotificationCenter *)defaultCenter { return events; }
- (NSNotificationCenter *)notificationCenter { return events; }
- (NSArray *)runningApplications { return apps; }
@end

@interface TestContent : NSObject
@property(copy) NSArray *applications;
@end
static void (^pending)(TestContent *, NSError *);
@implementation TestContent
- (NSArray *)displays { return @[[NSObject new]]; }
+ (void)getShareableContentExcludingDesktopWindows:(BOOL)excluded onScreenWindowsOnly:(BOOL)visible
    completionHandler:(void (^)(TestContent *, NSError *))completion {
    assert(excluded && visible && !pending);
    pending = completion;
}
@end

static void resolve(NSArray *available, NSError *error) {
    TestContent *content = [TestContent new];
    content.applications = available;
    assert(pending);
    pending(content, error);
    pending = nil;
}

@interface TestFilter : NSObject
@property TestProcess *selected;
@end
@implementation TestFilter
- (instancetype)initWithDisplay:(id)display includingApplications:(NSArray *)selected
                exceptingWindows:(NSArray *)windows {
    assert(display && selected.count == 1 && windows.count == 0);
    if ((self = [super init])) _selected = selected.firstObject;
    return self;
}
- (instancetype)initWithDisplay:(id)display excludingWindows:(NSArray *)windows {
    assert(display && windows.count == 0);
    return [super init];
}
@end

// Nenhum objeto SCStream é construído. Somente a configuração é a do sistema.
@protocol TestAudioOutput @end
@protocol TestAudioDelegate @end
@interface TestAudioStream : NSObject
@property TestProcess *selected;
@property(weak) id output;
@property BOOL stopped;
@end
static int opens;
static BOOL deferStart;
static void (^started)(NSError *);
@implementation TestAudioStream
- (instancetype)initWithFilter:(TestFilter *)filter configuration:(SCStreamConfiguration *)config
                      delegate:(id)delegate {
    assert(filter && delegate && config.capturesAudio && config.excludesCurrentProcessAudio);
    assert(config.sampleRate == 16000 && config.channelCount == 1);
    if ((self = [super init])) _selected = filter.selected;
    opens++;
    return self;
}
- (BOOL)addStreamOutput:(id)output type:(SCStreamOutputType)type
      sampleHandlerQueue:(dispatch_queue_t)queue error:(NSError **)error {
    assert(!_output && output && queue && type == SCStreamOutputTypeAudio);
    _output = output;
    return YES;
}
- (BOOL)removeStreamOutput:(id)output type:(SCStreamOutputType)type error:(NSError **)error {
    assert(output == _output && type == SCStreamOutputTypeAudio);
    _output = nil;
    return YES;
}
- (void)startCaptureWithCompletionHandler:(void (^)(NSError *))done {
    assert(_output && !started);
    if (deferStart) started = done;
    else done(nil);
}
- (void)stopCaptureWithCompletionHandler:(void (^)(NSError *))done {
    _stopped = YES;
    if (done) done(nil);
}
@end

#define NSRunningApplication TestProcess
#define NSWorkspace TestDesktop
#define NSDistributedNotificationCenter TestDesktop
#define SCRunningApplication TestProcess
#define SCShareableContent TestContent
#define SCContentFilter TestFilter
#define SCStream TestAudioStream
#define SCStreamDelegate TestAudioDelegate
#define SCStreamOutput TestAudioOutput
#import "../escuta.m"

typedef struct { int started, failed, blocks, lastError; float first; } State;
static void receive(void *context, const float *samples, size_t count, int status) {
    State *s = context;
    if (status == 1) s->started++;
    else if (status < 0) { s->failed++; s->lastError = status; }
    else {
        assert(samples && count == 4);
        s->blocks++;
        s->first = samples[0];
    }
}

static void deliver(ProsaSystemAudio *source, TestAudioStream *stream, float value, SCStreamOutputType type) {
    float pcm[] = {value, 0, 0, 0};
    AudioStreamBasicDescription fmt = {
        .mSampleRate = 16000, .mFormatID = kAudioFormatLinearPCM,
        .mFormatFlags = kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked,
        .mBytesPerPacket = 4, .mFramesPerPacket = 1, .mBytesPerFrame = 4,
        .mChannelsPerFrame = 1, .mBitsPerChannel = 32
    };
    CMAudioFormatDescriptionRef desc;
    CMBlockBufferRef data;
    CMSampleBufferRef sample;
    assert(!CMAudioFormatDescriptionCreate(NULL, &fmt, 0, NULL, 0, NULL, NULL, &desc));
    assert(!CMBlockBufferCreateWithMemoryBlock(NULL, pcm, sizeof(pcm), kCFAllocatorNull,
        NULL, 0, sizeof(pcm), 0, &data));
    assert(!CMAudioSampleBufferCreateReadyWithPacketDescriptions(NULL, data, desc, 4,
        kCMTimeZero, NULL, &sample));
    [source stream:stream didOutputSampleBuffer:sample ofType:type];
    CFRelease(sample);
    CFRelease(data);
    CFRelease(desc);
}

static void *openSource(TestProcess *target, State *state) {
    void *handle = prosa_audio_open(state, receive, target.processIdentifier, instance(target));
    assert(handle && pending);
    resolve(apps, nil);
    TestAudioStream *stream = ((__bridge ProsaSystemAudio *)handle).stream;
    assert(stream && stream.selected == target && stream.output && !stream.stopped);
    return handle;
}

// O fechamento pelo Rust pode vir uma rodada depois da interrupção nativa.
static void interruptedOpening(TestProcess *a) {
    int before = opens;
    State state = {0};
    void *handle = prosa_audio_open(&state, receive, a.processIdentifier, instance(a));
    [events postNotificationName:NSWorkspaceWillSleepNotification object:nil];
    resolve(apps, nil);
    assert(state.failed == 1 && state.lastError == -2 && !state.started && opens == before);
    prosa_audio_close(handle);

    deferStart = YES;
    handle = openSource(a, &state);
    ProsaSystemAudio *source = (__bridge ProsaSystemAudio *)handle;
    TestAudioStream *stream = source.stream;
    [events postNotificationName:NSWorkspaceDidTerminateApplicationNotification
        object:nil userInfo:@{NSWorkspaceApplicationKey:a}];
    started(nil);
    started = nil;
    deliver(source, stream, 0.5, SCStreamOutputTypeAudio);
    [source stream:stream didStopWithError:nil];
    assert(state.failed == 2 && state.lastError == -1 && !state.started && !state.blocks);
    assert(stream.stopped);
    prosa_audio_close(handle);

    // A retomada explícita tem nova autorização, inclusive na saída completa.
    deferStart = NO;
    handle = openSource(nil, &state);
    source = (__bridge ProsaSystemAudio *)handle;
    deliver(source, source.stream, 0.5, SCStreamOutputTypeAudio);
    [events postNotificationName:@"com.apple.screenIsLocked" object:nil];
    deliver(source, source.stream, 0.75, SCStreamOutputTypeAudio);
    assert(state.failed == 3 && state.lastError == -2 && state.started == 1);
    assert(state.blocks == 1 && state.first == 0.5);
    prosa_audio_close(handle);
}

// Mesmo PID e pacote reaparecem antes da notificação de término da instância original.
static void replacedDuringOpen(TestProcess *a) {
    NSArray *original = apps;
    TestProcess *replacement = [TestProcess new];
    replacement.processIdentifier = a.processIdentifier;
    replacement.launchDate = [a.launchDate dateByAddingTimeInterval:1];
    int before = opens;
    State state = {0};
    void *handle = prosa_audio_open(&state, receive, a.processIdentifier, instance(a));
    apps = @[replacement];
    resolve(apps, nil);
    assert(state.failed == 1 && state.lastError == -1 && !state.started && opens == before);
    prosa_audio_close(handle);

    apps = original;
    deferStart = YES;
    handle = openSource(a, &state);
    ProsaSystemAudio *source = (__bridge ProsaSystemAudio *)handle;
    apps = @[replacement];
    started(nil);
    started = nil;
    deliver(source, source.stream, 0.5, SCStreamOutputTypeAudio);
    assert(state.failed == 2 && !state.started && !state.blocks && source.stream.stopped);
    prosa_audio_close(handle);

    // A fila de PCM também pode vencer a conclusão assíncrona.
    apps = original;
    handle = openSource(a, &state);
    source = (__bridge ProsaSystemAudio *)handle;
    apps = @[replacement];
    deliver(source, source.stream, 0.5, SCStreamOutputTypeAudio);
    assert(state.failed == 3 && !state.blocks);
    started(nil);
    started = nil;
    assert(state.failed == 3 && !state.started && source.stream.stopped);
    prosa_audio_close(handle);

    apps = original;
    handle = openSource(a, &state);
    source = (__bridge ProsaSystemAudio *)handle;
    deliver(source, source.stream, 0.25, SCStreamOutputTypeAudio);
    started(nil);
    started = nil;
    assert(state.failed == 3 && state.blocks == 1 && state.first == 0.25 && state.started == 1);
    prosa_audio_close(handle);
    deferStart = NO;
}

int main(void) {
    @autoreleasepool {
        events = [NSNotificationCenter new];
        TestProcess *a = [TestProcess new], *b = [TestProcess new];
        a.processIdentifier = getpid() + 1;
        b.processIdentifier = getpid() + 2;
        a.launchDate = b.launchDate = [NSDate dateWithTimeIntervalSince1970:42];
        apps = @[b, a]; // Mesmo nome e pacote, primeiro candidato errado para A.
        State left = {0}, right = {0};
        void *one = openSource(a, &left);
        void *two = openSource(b, &right);
        ProsaSystemAudio *old = (__bridge ProsaSystemAudio *)one;
        ProsaSystemAudio *other = (__bridge ProsaSystemAudio *)two;
        TestAudioStream *first = old.stream;
        deliver(old, first, 0.25, SCStreamOutputTypeAudio);
        deliver(other, other.stream, -0.25, SCStreamOutputTypeAudio);
        deliver(old, first, 0.5, SCStreamOutputTypeScreen);
        assert(left.started == 1 && left.blocks == 1 && left.first == 0.25);
        assert(right.started == 1 && right.blocks == 1 && right.first == -0.25);

        prosa_audio_close(one);
        assert(first.stopped && !first.output && !other.stream.stopped);
        one = openSource(a, &left);
        deliver(old, first, 0.75, SCStreamOutputTypeAudio);
        [old notify:-1];
        assert(left.started == 2 && left.blocks == 1 && !left.failed);
        [events postNotificationName:NSWorkspaceDidTerminateApplicationNotification
            object:nil userInfo:@{NSWorkspaceApplicationKey:a}];
        assert(left.failed == 1 && !right.failed);
        deliver(other, other.stream, -0.5, SCStreamOutputTypeAudio);
        assert(right.blocks == 2 && right.first == -0.5);
        prosa_audio_close(one);
        prosa_audio_close(two);

        int64_t previous = instance(a);
        a.launchDate = [NSDate dateWithTimeIntervalSince1970:43];
        assert(!prosa_audio_open(&left, receive, a.processIdentifier, previous));
        one = prosa_audio_open(&left, receive, a.processIdentifier, instance(a));
        resolve(@[b], nil); // Fonte ausente, sem recorrer à saída completa.
        assert(left.failed == 2 && opens == 3);
        prosa_audio_close(one);
        one = prosa_audio_open(&left, receive, a.processIdentifier, instance(a));
        resolve(apps, [NSError errorWithDomain:@"test" code:1 userInfo:nil]);
        assert(left.failed == 3 && opens == 3);
        prosa_audio_close(one);
        one = prosa_audio_open(&left, receive, a.processIdentifier, instance(a));
        prosa_audio_close(one);
        resolve(apps, nil); // Conteúdo disponibilizado depois da pausa.
        assert(left.started == 2 && left.failed == 3 && opens == 3);
        one = openSource(a, &left);
        assert(left.started == 3 && opens == 4);
        prosa_audio_close(one);
        one = openSource(nil, &left); // Somente a seleção explícita usa a saída completa.
        assert(left.started == 4 && opens == 5);
        prosa_audio_close(one);

        deferStart = YES;
        one = openSource(a, &left);
        TestAudioStream *delayed = ((__bridge ProsaSystemAudio *)one).stream;
        prosa_audio_close(one);
        assert(delayed.stopped && !delayed.output && started);
        delayed.stopped = NO; // Simula o sistema ativando a captura após o fechamento.
        started(nil);
        started = nil;
        assert(delayed.stopped && left.started == 4 && left.failed == 3);

        one = openSource(a, &left);
        started([NSError errorWithDomain:@"test" code:2 userInfo:nil]);
        started = nil;
        assert(left.started == 4 && left.failed == 4 && opens == 7);
        prosa_audio_close(one);
        interruptedOpening(a);
        replacedDuringOpen(a);
        puts("Ponte de áudio aprovada com processos e capturas simulados.");
    }
}
