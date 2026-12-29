// ScreenCaptureKit, somente a saída de áudio. O Prosa não recebe quadros de vídeo.
#import <AppKit/AppKit.h>
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#import <CoreMedia/CoreMedia.h>

typedef void (*ProsaReceive)(void *, const float *, size_t, int);
typedef void (*ProsaApplication)(void *, pid_t, int64_t, const char *);

// Um PID pode ser reutilizado entre a escolha, o início e a retomada.
static int64_t instance(NSRunningApplication *app) {
    if (!app || app.terminated || app.activationPolicy != NSApplicationActivationPolicyRegular ||
        app.processIdentifier <= 0 || app.processIdentifier == getpid() ||
        !app.bundleIdentifier.length || !app.localizedName.length || !app.launchDate) return 0;
    return (int64_t)(app.launchDate.timeIntervalSince1970 * 1000000);
}

// A listagem não pede permissão de captura nem consulta títulos de janelas.
void prosa_audio_applications(void *context, ProsaApplication append) {
    @autoreleasepool {
        for (NSRunningApplication *app in NSWorkspace.sharedWorkspace.runningApplications) {
            int64_t launched = instance(app);
            if (launched > 0) append(context, app.processIdentifier, launched, app.localizedName.UTF8String);
        }
    }
}

static SCRunningApplication *shareable(NSArray<SCRunningApplication *> *apps, NSRunningApplication *target) {
    if (target.terminated) return nil;
    for (SCRunningApplication *app in apps) {
        if (app.processID == target.processIdentifier &&
            [app.bundleIdentifier isEqualToString:target.bundleIdentifier]) return app;
    }
    return nil;
}

@interface ProsaSystemAudio : NSObject <SCStreamOutput, SCStreamDelegate>
@property(nonatomic, strong) SCStream *stream;
@property(nonatomic, strong) NSRunningApplication *target;
@property(nonatomic) void *context;
@property(nonatomic) ProsaReceive receive;
@end

@implementation ProsaSystemAudio {
    BOOL _confirmed;
}
// A notificação de término pode chegar depois das duas etapas assíncronas.
// O PID e o pacote no filtro não distinguem uma nova instância do mesmo app.
- (BOOL)targetAvailable {
    if (!_target) return YES;
    if (_target.terminated) return NO;
    NSRunningApplication *current =
        [NSRunningApplication runningApplicationWithProcessIdentifier:_target.processIdentifier];
    return [current isEqual:_target];
}

// O mesmo monitor sincroniza os callbacks e a devolução do contexto ao Rust.
- (void)notify:(int)status {
    @synchronized(self) {
        // A primeira falha ou interrupção encerra esta abertura, mesmo antes de close.
        void *context = _context;
        if (status < 0) _context = NULL;
        if (status == 1) _confirmed = YES;
        if (context) _receive(context, NULL, 0, status);
    }
}
- (void)interrupted:(NSNotification *)notification { [self notify:-2]; }
- (void)terminated:(NSNotification *)notification {
    NSRunningApplication *app = notification.userInfo[NSWorkspaceApplicationKey];
    if ([app isEqual:_target]) [self notify:-1];
}
- (void)stream:(SCStream *)stream didStopWithError:(NSError *)error { [self notify:-1]; }

- (void)stream:(SCStream *)stream didOutputSampleBuffer:(CMSampleBufferRef)sample
       ofType:(SCStreamOutputType)type {
    if (type != SCStreamOutputTypeAudio || !CMSampleBufferDataIsReady(sample)) return;
    if (_target.terminated) { [self notify:-1]; return; }
    CMAudioFormatDescriptionRef desc = CMSampleBufferGetFormatDescription(sample);
    if (!desc) return;
    const AudioStreamBasicDescription *fmt = CMAudioFormatDescriptionGetStreamBasicDescription(desc);
    if (!fmt || fmt->mFormatID != kAudioFormatLinearPCM || fmt->mChannelsPerFrame != 1 ||
        fmt->mSampleRate != 16000 || fmt->mBitsPerChannel != 32 ||
        !(fmt->mFormatFlags & kAudioFormatFlagIsFloat)) {
        [self notify:-1];
        return;
    }
    AudioBufferList list = {0};
    CMBlockBufferRef owner = NULL;
    OSStatus status = CMSampleBufferGetAudioBufferListWithRetainedBlockBuffer(
        sample, NULL, &list, sizeof(list), NULL, NULL,
        kCMSampleBufferFlag_AudioBufferList_Assure16ByteAlignment, &owner);
    if (status == noErr && list.mNumberBuffers == 1 && list.mBuffers[0].mData) {
        @synchronized(self) {
            // O primeiro bloco pode chegar antes da confirmação de início.
            if (_context && !_confirmed && ![self targetAvailable]) [self notify:-1];
            if (_context) _receive(_context, list.mBuffers[0].mData,
                                   list.mBuffers[0].mDataByteSize / sizeof(float), 0);
        }
    } else if (status != noErr) {
        [self notify:-1];
    }
    if (owner) CFRelease(owner);
}

- (void)start {
    if (_target) {
        [NSWorkspace.sharedWorkspace.notificationCenter addObserver:self selector:@selector(terminated:)
            name:NSWorkspaceDidTerminateApplicationNotification object:nil];
    }
    [NSDistributedNotificationCenter.defaultCenter addObserver:self selector:@selector(interrupted:)
        name:@"com.apple.screenIsLocked" object:nil];
    [NSWorkspace.sharedWorkspace.notificationCenter addObserver:self selector:@selector(interrupted:)
        name:NSWorkspaceWillSleepNotification object:nil];
    [SCShareableContent getShareableContentExcludingDesktopWindows:YES onScreenWindowsOnly:YES
        completionHandler:^(SCShareableContent *content, NSError *error) {
        @synchronized(self) {
            if (!self.context) return;
            SCDisplay *display = content.displays.firstObject;
            if (error || !display || ![self targetAvailable]) { [self notify:-1]; return; }
            SCContentFilter *filter;
            if (self.target) {
                SCRunningApplication *app = shareable(content.applications, self.target);
                if (!app) { [self notify:-1]; return; }
                filter = [[SCContentFilter alloc] initWithDisplay:display
                    includingApplications:@[app] exceptingWindows:@[]];
            } else {
                filter = [[SCContentFilter alloc] initWithDisplay:display excludingWindows:@[]];
            }
            if (!filter) { [self notify:-1]; return; }
            SCStreamConfiguration *config = [SCStreamConfiguration new];
            config.capturesAudio = YES;
            config.excludesCurrentProcessAudio = YES;
            config.sampleRate = 16000;
            config.channelCount = 1;
            config.width = 2;
            config.height = 2;
            config.minimumFrameInterval = CMTimeMake(1, 1);
            SCStream *stream = [[SCStream alloc] initWithFilter:filter configuration:config delegate:self];
            self.stream = stream;
            dispatch_queue_t queue = dispatch_queue_create("dev.prosa.audio", DISPATCH_QUEUE_SERIAL);
            if (![stream addStreamOutput:self type:SCStreamOutputTypeAudio sampleHandlerQueue:queue error:NULL]) {
                [self notify:-1];
                return;
            }
            [stream startCaptureWithCompletionHandler:^(NSError *failure) {
                @synchronized(self) {
                    if (self.context && (failure || ![self targetAvailable])) [self notify:-1];
                    if (self.context) { [self notify:1]; return; }
                }
                if (!failure) [stream stopCaptureWithCompletionHandler:nil];
            }];
        }
    }];
}
@end

void *prosa_audio_open(void *context, ProsaReceive receive, pid_t pid, int64_t launched) {
    @autoreleasepool {
        ProsaSystemAudio *source = [ProsaSystemAudio new];
        if (pid != 0 || launched != 0) {
            NSRunningApplication *target = [NSRunningApplication runningApplicationWithProcessIdentifier:pid];
            if (launched <= 0 || instance(target) != launched) return NULL;
            source.target = target;
        }
        source.context = context;
        source.receive = receive;
        [source start];
        return (__bridge_retained void *)source;
    }
}

void prosa_audio_close(void *opaque) {
    @autoreleasepool {
        ProsaSystemAudio *source = (__bridge_transfer ProsaSystemAudio *)opaque;
        [NSDistributedNotificationCenter.defaultCenter removeObserver:source];
        [NSWorkspace.sharedWorkspace.notificationCenter removeObserver:source];
        SCStream *stream;
        @synchronized(source) {
            source.context = NULL;
            stream = source.stream;
            source.stream = nil;
        }
        [stream removeStreamOutput:source type:SCStreamOutputTypeAudio error:NULL];
        [stream stopCaptureWithCompletionHandler:nil];
    }
}
