// Aplicativo temporário do ensaio autorizado. Não usa arquivo de áudio nem entrada.
#import <AppKit/AppKit.h>
#import <AVFoundation/AVFoundation.h>
#include <unistd.h>

int main(int argc, const char **argv) {
    if (argc != 3 || strcmp(argv[1], "--emitir") != 0) return 2;
    @autoreleasepool {
        alarm(20); // Limite mesmo se o processo que iniciou o teste desaparecer.
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
        NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(100, TOM / 4, 320, 80)
            styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
        window.title = [NSString stringWithFormat:@"Teste do Prosa · %d Hz", TOM];
        [window orderFrontRegardless];

        AVAudioEngine *engine = [AVAudioEngine new];
        AVAudioPlayerNode *player = [AVAudioPlayerNode new];
        AVAudioFormat *format = [[AVAudioFormat alloc] initStandardFormatWithSampleRate:48000 channels:1];
        AVAudioPCMBuffer *tone = [[AVAudioPCMBuffer alloc] initWithPCMFormat:format frameCapacity:48000];
        tone.frameLength = 48000;
        for (unsigned i = 0; i < tone.frameLength; i++) {
            tone.floatChannelData[0][i] = 0.02 * sin(2 * M_PI * TOM * i / 48000);
        }
        [engine attachNode:player];
        [engine connect:player to:engine.mainMixerNode format:format];
        [player scheduleBuffer:tone atTime:nil options:AVAudioPlayerNodeBufferLoops completionHandler:nil];
        // A abertura por LaunchServices é assíncrona. Mesmo uma abertura tardia
        // fica muda se o ensaio já encerrou ou se uma captura não iniciou.
        NSString *path = [NSString stringWithUTF8String:argv[2]];
        [NSTimer scheduledTimerWithTimeInterval:0.05 repeats:YES block:^(NSTimer *timer) {
            NSString *state = [NSString stringWithContentsOfFile:path
                encoding:NSUTF8StringEncoding error:nil];
            if ([state isEqualToString:@""] && !player.playing) return;
            if (![state isEqualToString:@"emitir"]) {
                [timer invalidate];
                [engine stop];
                [NSApp terminate:nil];
            } else if (!player.playing) {
                if (![engine startAndReturnError:nil]) { [NSApp terminate:nil]; return; }
                [player play];
            }
        }];
        [NSApp run];
        [engine stop];
    }
    return 0;
}
