// AppKit and WebKit are used exclusively on the main event loop.
#import <AppKit/AppKit.h>
#import <WebKit/WebKit.h>
#import <QuartzCore/QuartzCore.h>

void monify_activate(void) {
    if (@available(macOS 14.0, *)) [NSApp activate];
    else [NSApp activateIgnoringOtherApps:YES];
}
static __weak NSView *hostView;
void monify_title(void *ptr) {
    NSView *view = (__bridge NSView *)ptr;
    hostView=view;
    NSWindow *window = view.window;
    window.styleMask |= NSWindowStyleMaskFullSizeContentView;
    window.titlebarAppearsTransparent = YES;
    window.titleVisibility = NSWindowTitleHidden;
    window.titlebarSeparatorStyle = NSTitlebarSeparatorStyleNone;
    window.toolbar = nil;
    [window makeFirstResponder:view];
}

typedef void (^Reply)(id, NSString *);
typedef void (*Sink)(uint64_t, const char *);
@interface StudioPlayer: NSObject<WKScriptMessageHandlerWithReply, WKNavigationDelegate>
@property(nonatomic) Sink sink;
@property(nonatomic,strong) NSMutableDictionary<NSNumber *, Reply> *pending;
@property(nonatomic,strong) WKWebView *view;
@property(nonatomic) BOOL didLoad;
@property(nonatomic) BOOL prompting;
- (void)showPrompt:(BOOL)show;
@end
static StudioPlayer *studio;
static uint64_t serial;

@implementation StudioPlayer
- (void)showPrompt:(BOOL)show {
    if (self.prompting == show) return;
    self.prompting = show;
    WKWebView *view = self.view;
    if (show) {
        NSRect bounds = hostView.bounds;
        CGFloat width = MIN(380., MAX(1., NSWidth(bounds) - 32.));
        view.frame = NSMakeRect(round(NSMidX(bounds) - width / 2), round(NSMidY(bounds) - 78.), width, 156.);
        view.autoresizingMask = NSViewMinXMargin | NSViewMaxXMargin | NSViewMinYMargin | NSViewMaxYMargin;
        view.layer.cornerRadius = 18.;
        [view.window makeFirstResponder:view];
    } else {
        view.autoresizingMask = NSViewNotSizable;
        view.frame = NSMakeRect(0, 0, 1, 1);
        view.layer.cornerRadius = 0.;
        [view.window makeFirstResponder:hostView];
    }
}
- (void)webView:(WKWebView *)view decidePolicyForNavigationAction:(WKNavigationAction *)action
    decisionHandler:(void (^)(WKNavigationActionPolicy))decisionHandler {
    // Only our bundled document may be the top frame. The SDK owns its child frames.
    BOOL main = action.targetFrame.isMainFrame;
    BOOL allow = action.targetFrame && (!main || (!self.didLoad && action.navigationType == WKNavigationTypeOther));
    if (main) self.didLoad = YES;
    decisionHandler(allow ? WKNavigationActionPolicyAllow : WKNavigationActionPolicyCancel);
}
- (void)webViewWebContentProcessDidTerminate:(WKWebView *)view {
    [self showPrompt:NO];
    if (studio == self) self.sink(0, "{\"type\":\"closed\"}");
}
- (void)userContentController:(WKUserContentController *)controller
    didReceiveScriptMessage:(WKScriptMessage *)message replyHandler:(Reply)reply {
    if (self != studio || message.webView != self.view || !message.frameInfo.isMainFrame ||
        ![message.body isKindOfClass:NSString.class] || [message.body length] > 32768) {
        reply(nil, @"Unavailable");
        return;
    }
    NSString *text = message.body;
    if ([text isEqualToString:@"token"]) {
        if (self.pending.count >= 8) { reply(nil, @"Busy"); return; }
        self.pending[@(++serial)] = [reply copy];
        self.sink(serial, "token");
    } else if ([text isEqualToString:@"media-state"]) {
        // WebKit's renderer state is separate from the SDK's Connect clock.
        [self.view requestMediaPlaybackStateWithCompletionHandler:^(WKMediaPlaybackState state) {
            if (self != studio) { reply(nil, @"Session ended"); return; }
            // A boxed C comparison is a number. JS distinguishes 0/1 from booleans.
            reply(state == WKMediaPlaybackStatePlaying ? @YES : @NO, nil);
        }];
    } else {
        if (self.prompting || [text containsString:@"autoplay_failed"]) {
            id event = [NSJSONSerialization JSONObjectWithData:[text dataUsingEncoding:NSUTF8StringEncoding]
                                                      options:0 error:nil];
            NSString *kind = [event isKindOfClass:NSDictionary.class] ? event[@"type"] : nil;
            if ([kind isKindOfClass:NSString.class]) {
                if ([kind isEqualToString:@"autoplay_failed"]) [self showPrompt:YES];
                else if ([@[@"activated", @"activation_cancelled", @"closed", @"authentication_error",
                            @"initialization_error", @"account_error"] containsObject:kind]) [self showPrompt:NO];
            }
        }
        self.sink(0, text.UTF8String);
        reply(@YES, nil);
    }
}
@end

void monify_stop(void) {
    StudioPlayer *player = studio;
    if (!player) return;
    [player showPrompt:NO];
    studio = nil;
    for (Reply r in player.pending.allValues) r(nil, @"Session ended");
    [player.pending removeAllObjects];
    [player.view.configuration.userContentController removeScriptMessageHandlerForName:@"studio"
        contentWorld:WKContentWorld.pageWorld];
    player.view.navigationDelegate = nil;
    [player.view stopLoading];
    [player.view pauseAllMediaPlaybackWithCompletionHandler:nil];
    [player.view removeFromSuperview];
    player.view = nil;
}

void monify_start(const char *html, Sink sink) {
    monify_stop();
    studio = [StudioPlayer new];
    studio.sink = sink;
    studio.pending = [NSMutableDictionary new];
    WKWebViewConfiguration *cfg = [WKWebViewConfiguration new];
    cfg.websiteDataStore = WKWebsiteDataStore.nonPersistentDataStore;
    // Keep receiving Connect commands when the window is inactive.
    if (@available(macOS 14.0, *)) {
        cfg.preferences.inactiveSchedulingPolicy = WKInactiveSchedulingPolicyNone;
    }
    cfg.mediaTypesRequiringUserActionForPlayback = WKAudiovisualMediaTypeNone;
    [cfg.userContentController addUserScript:[[WKUserScript alloc]
        initWithSource:@"window.__monifyWebKit=true;" injectionTime:WKUserScriptInjectionTimeAtDocumentStart
        forMainFrameOnly:YES]];
    [cfg.userContentController addScriptMessageHandlerWithReply:studio
        contentWorld:WKContentWorld.pageWorld name:@"studio"];
    studio.view = [[WKWebView alloc] initWithFrame:NSMakeRect(0,0,1,1) configuration:cfg];
    studio.view.navigationDelegate = studio;
    studio.view.wantsLayer = YES;
    studio.view.layer.masksToBounds = YES;
    [hostView addSubview:studio.view positioned:NSWindowAbove relativeTo:nil];
    // The HTML lives in the binary. No local HTTP routes serve this document or tokens.
    [studio.view loadHTMLString:[NSString stringWithUTF8String:html]
        baseURL:[NSURL URLWithString:@"http://127.0.0.1:43851/"]];
}
void monify_transition(uint64_t ms) {
    [studio.view callAsyncJavaScript:@"window.monifyAudio?.transition(ms);"
        arguments:@{@"ms":@(ms)} inFrame:nil inContentWorld:WKContentWorld.pageWorld completionHandler:nil];
}
void monify_volume(float volume) {
    [studio.view callAsyncJavaScript:@"return window.monifyAudio?.volume(level);"
        arguments:@{@"level":@(volume)} inFrame:nil inContentWorld:WKContentWorld.pageWorld completionHandler:nil];
}
void monify_dismiss_prompt(void) {
    [studio showPrompt:NO];
    [studio.view evaluateJavaScript:@"window.monifyAudio?.dismiss();" completionHandler:nil];
}
void monify_reply(uint64_t request, const char *access) {
    Reply r = studio.pending[@(request)];
    if (!r) return;
    [studio.pending removeObjectForKey:@(request)];
    if (access && *access) r([NSString stringWithUTF8String:access],nil);
    else r(nil, @"Unavailable");
}
void monify_window(int action){
 NSWindow *w=NSApp.mainWindow;
 if(action==1)[w miniaturize:nil];
 if(action==3 && w && !(w.styleMask & NSWindowStyleMaskFullScreen)){
  static NSRect prior;
  static NSSize minimum;
  if(w.level==NSFloatingWindowLevel){
   w.level=NSNormalWindowLevel;w.minSize=minimum;[w setFrame:prior display:YES];
  }else{
   prior=w.frame;minimum=w.minSize;w.minSize=NSMakeSize(640,115);
   [w setFrame:NSMakeRect(prior.origin.x,NSMaxY(prior)-130,720,130) display:YES];
   w.level=NSFloatingWindowLevel;
  }
 }
 if(action==2)[w toggleFullScreen:nil];
}
void monify_media(void (*send)(int)){
 [NSEvent addLocalMonitorForEventsMatchingMask:NSEventMaskSystemDefined handler:^NSEvent *(NSEvent *e){
  if(e.subtype==8 && ((e.data1>>8)&255)==10){
   int key=e.data1>>16;
   if(key==16)send(0);
   if(key==18 || key==20)send(1);
   if(key==17 || key==19)send(2);
  }
  return e;
 }];
}

// Use system dictionaries locally. No lyrics leave the device.
char *monify_reading(const char *input, int japanese, int kana) {
 @autoreleasepool {
    NSString *text=[NSString stringWithUTF8String:input];
    if(!text)return NULL;
    if(!japanese) return strdup(([text stringByApplyingTransform:NSStringTransformToLatin reverse:NO] ?: text).UTF8String);
    CFStringTokenizerRef tok=CFStringTokenizerCreate(NULL,(__bridge CFStringRef)text,CFRangeMake(0,text.length),kCFStringTokenizerUnitWordBoundary,(__bridge CFLocaleRef)[NSLocale localeWithLocaleIdentifier:@"ja_JP"]);
    if(!tok)return NULL;
    NSMutableString *out=[NSMutableString string];
    while(CFStringTokenizerAdvanceToNextToken(tok)!=kCFStringTokenizerTokenNone){
        CFRange range=CFStringTokenizerGetCurrentTokenRange(tok);
        NSString *word=[text substringWithRange:NSMakeRange(range.location,range.length)];
        NSString *latin=CFBridgingRelease(CFStringTokenizerCopyCurrentTokenAttribute(tok,kCFStringTokenizerAttributeLatinTranscription));
        if(!latin.length)latin=[word stringByApplyingTransform:NSStringTransformToLatin reverse:NO] ?: word;
        NSString *reading=kana?[latin stringByApplyingTransform:@"Latin-Hiragana" reverse:NO]:latin;
        [out appendString:reading ?: word];
        if(!kana)[out appendString:@" "];
    }
    CFRelease(tok);
    return strdup(out.UTF8String);
 }
}

// Public name search lives in a separate, read-only WebKit surface in the
// results pane. It never sees the SDK's message handler or account cookies.
@interface ProfilePane : NSObject <WKNavigationDelegate>
@property(nonatomic,strong) WKWebView *view;
@property(nonatomic,strong) NSURL *search;
@property(nonatomic,strong) NSTextField *status;
@end
static ProfilePane *pane;
static WKWebsiteDataStore *profileStore;

static BOOL spotifyPage(NSURL *url) {
    return [url.scheme isEqualToString:@"https"] && [url.host isEqualToString:@"open.spotify.com"]
        && !url.port && !url.user && !url.password;
}
@implementation ProfilePane
- (void)webView:(WKWebView *)view decidePolicyForNavigationAction:(WKNavigationAction *)action
 decisionHandler:(void (^)(WKNavigationActionPolicy))reply {
    BOOL ok = action.targetFrame && (!action.targetFrame.mainFrame || spotifyPage(action.request.URL));
    reply(ok ? WKNavigationActionPolicyAllow : WKNavigationActionPolicyCancel);
}
- (void)webView:(WKWebView *)view didFinishNavigation:(WKNavigation *)navigation {
    self.status.hidden = YES;
}
- (void)webView:(WKWebView *)view didFailNavigation:(WKNavigation *)navigation withError:(NSError *)error {
    if (error.code == NSURLErrorCancelled) return;
    self.status.stringValue = @"Spotify yüklenemedi. Tarayıcıda açmayı dene.";
    self.status.hidden = NO;
}
- (void)webView:(WKWebView *)view didFailProvisionalNavigation:(WKNavigation *)navigation withError:(NSError *)error {
    [self webView:view didFailNavigation:navigation withError:error];
}
- (void)webViewWebContentProcessDidTerminate:(WKWebView *)view {
    self.status.stringValue = @"Spotify yanıt vermedi. Geri’ye bas.";
    self.status.hidden = NO;
}
@end

void monify_hide_profiles(void) {
    if (!pane) return;
    pane.view.navigationDelegate = nil;
    [pane.view stopLoading];
    [pane.view removeFromSuperview];
    [pane.status removeFromSuperview];
    pane = nil;
    [hostView.window makeFirstResponder:hostView];
}

void monify_forget_profiles(void) {
    monify_hide_profiles();
    profileStore = nil;
}

void monify_profile_action(int action, void (*selectUser)(const char *)) {
    if (!pane) return;
    NSURL *url = pane.view.URL;
    if (action == 1) {
        if (pane.view.canGoBack) [pane.view goBack];
        else [pane.view loadRequest:[NSURLRequest requestWithURL:pane.search]];
    } else if (action == 2) {
        [NSWorkspace.sharedWorkspace openURL:spotifyPage(url) ? url : pane.search];
    } else if (action == 3 && spotifyPage(url)) {
        selectUser(url.absoluteString.UTF8String);
    }
}

// Coordinates are fractional so app zoom, Retina and view flipping are independent.
void monify_profile_frame(const char *link, double x, double y, double width, double height) {
    if (!hostView || !link || height <= 0 || width <= 0) return;
    NSURL *url = [NSURL URLWithString:[NSString stringWithUTF8String:link]];
    if (!spotifyPage(url)) return;
    if (!pane) {
        pane = [ProfilePane new];
        WKWebViewConfiguration *config = [WKWebViewConfiguration new];
        if (!profileStore) profileStore = WKWebsiteDataStore.nonPersistentDataStore;
        config.websiteDataStore = profileStore;
        config.defaultWebpagePreferences.preferredContentMode = WKContentModeDesktop;
        // WebKit omits the Safari product token by default. The mobile search page
        // treats the final "users" segment as the query instead of a category.
        config.applicationNameForUserAgent = @"Version/18.5 Safari/605.1.15 Monify";
        config.mediaTypesRequiringUserActionForPlayback = WKAudiovisualMediaTypeAll;
        pane.view = [[WKWebView alloc] initWithFrame:NSZeroRect configuration:config];
        pane.view.navigationDelegate = pane;
        pane.view.wantsLayer = YES;
        pane.view.layer.cornerRadius = 16;
        pane.view.layer.masksToBounds = YES;
        pane.view.underPageBackgroundColor = [NSColor colorWithWhite:0.07 alpha:1];
        [pane.view setAllMediaPlaybackSuspended:YES completionHandler:nil];
        [hostView addSubview:pane.view positioned:NSWindowAbove relativeTo:nil];
        pane.status = [NSTextField labelWithString:@"Spotify yükleniyor…"];
        pane.status.alignment = NSTextAlignmentCenter;
        pane.status.textColor = NSColor.whiteColor;
        pane.status.backgroundColor = [NSColor colorWithWhite:0.10 alpha:1];
        pane.status.drawsBackground = YES;
        [hostView addSubview:pane.status positioned:NSWindowAbove relativeTo:pane.view];
    }
    CGFloat w = NSWidth(hostView.bounds), h = NSHeight(hostView.bounds);
    NSRect frame = NSIntegralRect(NSMakeRect(x*w, (hostView.isFlipped ? y : 1-y-height)*h, width*w, height*h));
    if (!NSEqualRects(pane.view.frame, frame)) {
        pane.view.frame = frame;
        pane.view.pageZoom = MIN(1.0, MAX(0.55, frame.size.width/1000.));
        pane.status.frame = NSMakeRect(NSMinX(frame)+14, NSMidY(frame)-12, NSWidth(frame)-28, 24);
    }
    if (![url isEqual:pane.search]) {
        pane.search = url;
        pane.status.stringValue = @"Spotify yükleniyor…";
        pane.status.hidden = NO;
        [pane.view loadRequest:[NSURLRequest requestWithURL:url]];
    }
}
