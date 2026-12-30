// Objetos sintéticos. Não consultar o NSWorkspace nem iniciar SCStream.
#import "../escuta.m"
#include <assert.h>

@interface FakeApp : NSObject
@property(nonatomic) pid_t processIdentifier;
@property(nonatomic, copy) NSString *bundleIdentifier;
@property(nonatomic, copy) NSDate *launchDate;
@property(nonatomic, getter=isTerminated) BOOL terminated;
@end

@implementation FakeApp
- (pid_t)processID { return _processIdentifier; }
- (NSString *)localizedName { return @"Aula"; }
- (NSApplicationActivationPolicy)activationPolicy { return NSApplicationActivationPolicyRegular; }
@end

static FakeApp *fake(pid_t pid, NSString *bundle) {
    FakeApp *app = [FakeApp new];
    app.processIdentifier = pid;
    app.bundleIdentifier = bundle;
    app.launchDate = [NSDate dateWithTimeIntervalSince1970:42];
    return app;
}

static void receive(void *context, const float *samples, size_t count, int status) {
    assert(!samples && !count);
    *(int *)context = status;
}

static NSNotification *termination(FakeApp *app) {
    return [NSNotification notificationWithName:NSWorkspaceDidTerminateApplicationNotification
        object:nil userInfo:@{NSWorkspaceApplicationKey:app}];
}

int main(void) {
    @autoreleasepool {
        pid_t pid = getpid() + 1;
        FakeApp *target = fake(pid, @"test.aula");
        FakeApp *other = fake(pid + 1, @"test.aula");
        FakeApp *wrongBundle = fake(pid, @"test.outro");
        FakeApp *expected = fake(pid, @"test.aula");
        NSArray *apps = @[other, wrongBundle, expected];
        assert(shareable(apps, (id)target) == (id)expected);
        assert(!shareable(@[(id)other], (id)target));
        assert(!shareable(@[(id)wrongBundle], (id)target));
        assert(!shareable(@[], (id)target));
        assert(instance((id)target) == 42000000);
        assert(!instance((id)fake(getpid(), @"test.prosa")));
        int status = 0;
        ProsaSystemAudio *source = [ProsaSystemAudio new];
        source.target = (id)target;
        source.context = &status;
        source.receive = receive;
        [source terminated:termination(other)];
        assert(status == 0);
        [source terminated:termination(target)];
        assert(status == -1);
        target.launchDate = nil;
        assert(!instance((id)target));
        target.terminated = YES;
        assert(!shareable(apps, (id)target));
    }
}
