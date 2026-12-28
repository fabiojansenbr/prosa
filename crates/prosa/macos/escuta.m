// ScreenCaptureKit, somente a saída de áudio. O Prosa não recebe quadros de vídeo.
#import <AppKit/AppKit.h>
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#import <CoreMedia/CoreMedia.h>

typedef void (*ProsaReceive)(void *, const float *, size_t, int);

@interface ProsaSystemAudio : NSObject <SCStreamOutput, SCStreamDelegate>
@property(nonatomic, strong) SCStream *stream;
@property(nonatomic) void *context;
@property(nonatomic) ProsaReceive receive;
@end

@implementation ProsaSystemAudio
// O mesmo monitor sincroniza os callbacks e a devolução do contexto ao Rust.
- (void)notify:(int)status {
    @synchronized(self) {
        if (_context) _receive(_context, NULL, 0, status);
    }
}
- (void)interrupted:(NSNotification *)notification { [self notify:-2]; }
- (void)stream:(SCStream *)stream didStopWithError:(NSError *)error { [self notify:-1]; }

- (void)stream:(SCStream *)stream didOutputSampleBuffer:(CMSampleBufferRef)sample
       ofType:(SCStreamOutputType)type {
    if (type != SCStreamOutputTypeAudio || !CMSampleBufferDataIsReady(sample)) return;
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
            if (_context) _receive(_context, list.mBuffers[0].mData,
                                   list.mBuffers[0].mDataByteSize / sizeof(float), 0);
        }
    } else if (status != noErr) {
        [self notify:-1];
    }
    if (owner) CFRelease(owner);
}

- (void)start {
    [NSDistributedNotificationCenter.defaultCenter addObserver:self selector:@selector(interrupted:)
        name:@"com.apple.screenIsLocked" object:nil];
    [NSWorkspace.sharedWorkspace.notificationCenter addObserver:self selector:@selector(interrupted:)
        name:NSWorkspaceWillSleepNotification object:nil];
    [SCShareableContent getShareableContentExcludingDesktopWindows:YES onScreenWindowsOnly:YES
        completionHandler:^(SCShareableContent *content, NSError *error) {
        @synchronized(self) {
            if (!self.context) return;
            SCDisplay *display = content.displays.firstObject;
            if (error || !display) { [self notify:-1]; return; }
            SCContentFilter *filter = [[SCContentFilter alloc] initWithDisplay:display excludingWindows:@[]];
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
                    if (!self.context) { [stream stopCaptureWithCompletionHandler:nil]; return; }
                    [self notify:failure ? -1 : 1];
                }
            }];
        }
    }];
}
@end

void *prosa_audio_open(void *context, ProsaReceive receive) {
    @autoreleasepool {
        ProsaSystemAudio *source = [ProsaSystemAudio new];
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
