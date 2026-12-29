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

// The public profile browser has no player bridge, injected scripts or shared cookies.
typedef _Bool (*ProfileSink)(const char *);
@interface ProfilesWindow : NSWindowController <WKNavigationDelegate, NSWindowDelegate>
@property(nonatomic,strong) WKWebView *web;
@property(nonatomic,strong) NSURL *original;
@property(nonatomic) ProfileSink selectUser;
@end
static ProfilesWindow *profiles;

static BOOL spotifyPage(NSURL *url) {
    return [url.scheme isEqualToString:@"https"] && [url.host isEqualToString:@"open.spotify.com"]
        && !url.port && !url.user && !url.password;
}
@implementation ProfilesWindow
- (void)webView:(WKWebView *)view decidePolicyForNavigationAction:(WKNavigationAction *)action
 decisionHandler:(void (^)(WKNavigationActionPolicy))reply {
    BOOL ok = action.targetFrame && (!action.targetFrame.mainFrame || spotifyPage(action.request.URL));
    reply(ok ? WKNavigationActionPolicyAllow : WKNavigationActionPolicyCancel);
}
- (void)windowWillClose:(NSNotification *)note {
    [self.web stopLoading];
    self.web.navigationDelegate = nil;
    self.window.delegate = nil;
    profiles = nil;
}
- (void)back:(id)sender {
    if (self.web.canGoBack) [self.web goBack];
    else [self.web loadRequest:[NSURLRequest requestWithURL:self.original]];
}
- (void)external:(id)sender {
    NSURL *url = self.web.URL;
    [NSWorkspace.sharedWorkspace openURL:spotifyPage(url) ? url : self.original];
}
- (void)selectProfile:(id)sender {
    NSURL *url = self.web.URL;
    if (spotifyPage(url) && self.selectUser(url.absoluteString.UTF8String)) {
        [self close];
    } else {
        self.window.title = @"Önce sonuçlardan bir profil aç";
    }
}
@end

void monify_profiles(const char *link, ProfileSink sink) {
    NSURL *url = [NSURL URLWithString:[NSString stringWithUTF8String:link]];
    if (!spotifyPage(url)) return;
    if (!profiles) {
        NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,1020,690)
            styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable|NSWindowStyleMaskResizable
            backing:NSBackingStoreBuffered defer:NO];
        profiles = [[ProfilesWindow alloc] initWithWindow:window];
        window.delegate = profiles;
        window.releasedWhenClosed = NO;
        window.contentMinSize = NSMakeSize(560,380);
        [window center];
        WKWebViewConfiguration *config = [WKWebViewConfiguration new];
        config.websiteDataStore = WKWebsiteDataStore.nonPersistentDataStore;
        config.mediaTypesRequiringUserActionForPlayback = WKAudiovisualMediaTypeAll;
        WKWebView *web = [[WKWebView alloc] initWithFrame:NSMakeRect(0,0,1020,642) configuration:config];
        profiles.web = web;
        web.navigationDelegate = profiles;
        web.allowsBackForwardNavigationGestures = YES;
        web.autoresizingMask = NSViewWidthSizable|NSViewHeightSizable;
        [window.contentView addSubview:web];
        NSStackView *buttons = [NSStackView stackViewWithViews:@[
          [NSButton buttonWithTitle:@"Geri" target:profiles action:@selector(back:)],
          [NSButton buttonWithTitle:@"Profili Monify’da göster" target:profiles action:@selector(selectProfile:)],
          [NSButton buttonWithTitle:@"Tarayıcıda aç" target:profiles action:@selector(external:)]
        ]];
        [buttons setFrame:NSMakeRect(12,652,buttons.fittingSize.width,28)];
        buttons.autoresizingMask = NSViewMinYMargin;
        [window.contentView addSubview:buttons];
    }
    profiles.window.title = @"Monify · Spotify profilleri";
    profiles.original = url;
    profiles.selectUser = sink;
    [profiles.web loadRequest:[NSURLRequest requestWithURL:url]];
    [profiles showWindow:nil];
}
