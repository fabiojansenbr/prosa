// Prova do lançador de tons. Nenhum processo de áudio é iniciado.
#define main detector_main
#import "isolamento.m"
#undef main
#include <assert.h>
#ifdef NDEBUG
#error "A prova exige asserções ativas."
#endif

@interface FakeTone : NSObject
@property(copy) NSURL *bundleURL;
@property(copy) NSString *bundleIdentifier;
@property(copy) NSDate *launchDate;
@property BOOL ignoreQuit, forced;
@property(getter=isTerminated) BOOL terminated;
@end
@implementation FakeTone
- (pid_t)processIdentifier { return getpid() + 1; }
- (NSString *)localizedName { return @"ProsaTomA"; }
- (BOOL)isFinishedLaunching { return YES; }
- (NSApplicationActivationPolicy)activationPolicy { return NSApplicationActivationPolicyRegular; }
- (BOOL)terminate { self.terminated = !self.ignoreQuit; return self.terminated; }
- (BOOL)forceTerminate { self.forced = self.terminated = YES; return YES; }
@end

@interface FakeLauncher : NSObject
@property(strong) FakeTone *tone;
@property BOOL defer;
@property(copy) void (^pending)(NSRunningApplication *, NSError *);
@end
@implementation FakeLauncher
- (void)openApplicationAtURL:(NSURL *)url configuration:(NSWorkspaceOpenConfiguration *)config
          completionHandler:(void (^)(NSRunningApplication *, NSError *))done {
    assert([url.path isEqualToString:@"/teste/ProsaTomA.app"]);
    assert(config.createsNewApplicationInstance && !config.promptsUserIfNeeded &&
           !config.addsToRecentItems && !config.activates);
    assert([config.arguments isEqual:(@[@"--emitir", @"/teste/sinal"])]);
    if (self.defer) self.pending = done;
    else if (self.tone) done((id)self.tone, nil);
    else done(nil, [NSError errorWithDomain:@"falha" code:1 userInfo:nil]);
}
@end

static FakeTone *tone(void) {
    FakeTone *app = [FakeTone new];
    app.bundleURL = [NSURL fileURLWithPath:@"/teste/ProsaTomA.app" isDirectory:YES];
    app.bundleIdentifier = @"dev.prosa.test.ProsaTomA";
    app.launchDate = [NSDate dateWithTimeIntervalSince1970:42];
    return app;
}

int main(void) {
    @autoreleasepool {
        FakeLauncher *launcher = [FakeLauncher new];
        NSURL *gate = [NSURL fileURLWithPath:@"/teste/sinal"];
        assert(!launchTone((id)launcher, @"ProsaTomA", gate, 1));
        launcher.tone = tone();
        NSRunningApplication *app = launchTone((id)launcher, @"ProsaTomA", gate, 1);
        assert(app == (id)launcher.tone && instance(app) == 42000000);
        assert(stopTone(app) && !launcher.tone.forced);
        launcher.tone = tone();
        launcher.tone.ignoreQuit = YES;
        assert(stopTone((id)launcher.tone) && launcher.tone.forced);
        launcher.tone = tone();
        launcher.tone.bundleURL = [NSURL fileURLWithPath:@"/outro/ProsaTomA.app"];
        assert(!launchTone((id)launcher, @"ProsaTomA", gate, 1) && !launcher.tone.terminated);
        launcher.tone = tone();
        launcher.tone.bundleIdentifier = @"outro";
        assert(!launchTone((id)launcher, @"ProsaTomA", gate, 1) && !launcher.tone.terminated);
        launcher.tone = tone();
        launcher.tone.launchDate = nil;
        assert(!launchTone((id)launcher, @"ProsaTomA", gate, .05) && launcher.tone.forced);
        launcher.tone = tone();
        launcher.defer = YES;
        assert(!launchTone((id)launcher, @"ProsaTomA", gate, .05) && launcher.pending);
        launcher.pending((id)launcher.tone, nil);
        assert(launcher.tone.forced);
        puts("Abertura e encerramento aprovados (7 casos simulados).");
    }
}
