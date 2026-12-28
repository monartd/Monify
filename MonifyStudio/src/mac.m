// AppKit and WebKit are used exclusively on the main event loop.
#import <AppKit/AppKit.h>
#import <WebKit/WebKit.h>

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
@end
static StudioPlayer *studio;
static uint64_t serial;

@implementation StudioPlayer
- (void)webView:(WKWebView *)view decidePolicyForNavigationAction:(WKNavigationAction *)action
    decisionHandler:(void (^)(WKNavigationActionPolicy))decisionHandler {
    // Only our bundled document may be the top frame. The SDK owns its child frames.
    BOOL main = action.targetFrame.isMainFrame;
    BOOL allow = action.targetFrame && (!main || (!self.didLoad && action.navigationType == WKNavigationTypeOther));
    if (main) self.didLoad = YES;
    decisionHandler(allow ? WKNavigationActionPolicyAllow : WKNavigationActionPolicyCancel);
}
- (void)webViewWebContentProcessDidTerminate:(WKWebView *)view {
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
    } else {
        self.sink(0, text.UTF8String);
        reply(@YES, nil);
    }
}
@end

void monify_stop(void) {
    StudioPlayer *player = studio;
    if (!player) return;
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
    [cfg.userContentController addScriptMessageHandlerWithReply:studio
        contentWorld:WKContentWorld.pageWorld name:@"studio"];
    studio.view = [[WKWebView alloc] initWithFrame:NSMakeRect(0,0,1,1) configuration:cfg];
    studio.view.navigationDelegate = studio;
    [hostView addSubview:studio.view positioned:NSWindowBelow relativeTo:nil];
    // The HTML lives in the binary. No local HTTP routes serve this document or tokens.
    [studio.view loadHTMLString:[NSString stringWithUTF8String:html]
        baseURL:[NSURL URLWithString:@"http://127.0.0.1:43851/"]];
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
