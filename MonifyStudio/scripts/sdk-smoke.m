// Start the actual SDK in a temporary WebKit view. Stop before providing any access token.
#import <Cocoa/Cocoa.h>
void monify_start(const char *, void (*)(uint64_t, const char *));
void monify_stop(void);

static void receive(uint64_t request, const char *message) {
    puts(request ? "Web Playback SDK requested a token" : message);
    dispatch_async(dispatch_get_main_queue(), ^{
        monify_stop();
        exit(request ? 0 : 1);
    });
}
int main(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
        NSString *html = [NSString stringWithContentsOfFile:@"assets/Player.html"
            encoding:NSUTF8StringEncoding error:nil];
        if (!html) return 3;
        monify_start([html stringByReplacingOccurrencesOfString:@"__VOLUME__"
            withString:@"0.5"].UTF8String, receive);
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 18 * NSEC_PER_SEC), dispatch_get_main_queue(), ^{
            monify_stop();
            fputs("Web Playback SDK timeout\n", stderr);
            exit(2);
        });
        [NSApp run];
    }
}
