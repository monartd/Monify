// --local checks a silent audio element in an iframe, with all network access disabled.
// Default mode boots the SDK and stops before providing an access token.
#import <Cocoa/Cocoa.h>
void monify_start(const char *, void (*)(uint64_t, const char *));
void monify_title(void *);
void monify_stop(void);
static BOOL local;
static NSWindow *host;

static NSString *localProbe(void) {
    // Two seconds of silent mono PCM (8 kHz, signed 16-bit).
    const uint8_t header[]={
        'R','I','F','F',0x24,0x7d,0,0,'W','A','V','E','f','m','t',' ',
        16,0,0,0,1,0,1,0,0x40,0x1f,0,0,0x80,0x3e,0,0,2,0,16,0,
        'd','a','t','a',0,0x7d,0,0
    };
    NSMutableData *wav=[NSMutableData dataWithBytes:header length:sizeof(header)];
    [wav increaseLengthBy:32000];
    return [NSString stringWithFormat:
        @"<!doctype html><meta http-equiv=\"Content-Security-Policy\" "
        "content=\"default-src 'none'; script-src 'unsafe-inline'; frame-src 'self'; media-src data:\">"
        "<iframe id='host'></iframe><script>"
        "const send=v=>window.webkit.messageHandlers.studio.postMessage(v);"
        "const sleep=()=>new Promise(resolve=>setTimeout(resolve,100));"
        "async function verify(expected,description){"
        "  let last; for(let attempt=0;attempt<16;attempt++){"
        "    last=await send('media-state'); if(last===expected)return;"
        "    await sleep();"
        "  }throw new Error(description+' '+typeof last+' '+String(last));"
        "}"
        "(async()=>{"
        " if(!window.__monifyWebKit)throw new Error('Missing native flag');"
        " await verify(false,'Idle failed'); const doc=document.getElementById('host').contentDocument;"
        " const audio=doc.body.appendChild(doc.createElement('audio'));"
        " audio.loop=true; audio.src='data:audio/wav;base64,%@';"
        " await audio.play(); for(let i=0;i<20&&audio.currentTime<=0;i++)await sleep(); await verify(true,'Playing failed');"
        " if(audio.paused||audio.currentTime<=0)throw new Error('No PCM playback');"
        " audio.pause(); await verify(false,'Pause failed'); await send('Local media check passed');"
        "})().catch(e=>send(e.message));"
        "</script>",[wav base64EncodedStringWithOptions:0]];
}

static void receive(uint64_t request, const char *message) {
    puts(request ? "Web Playback SDK requested a token" : message);
    BOOL passed=local ? !request && !strcmp(message,"Local media check passed") : request!=0;
    dispatch_async(dispatch_get_main_queue(), ^{
        monify_stop();
        exit(passed ? 0 : 1);
    });
}
int main(int argc, const char **argv) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
        local=argc==2 && !strcmp(argv[1],"--local");
        if (argc!=1 && !local) return 3;
        if (local) {
            host=[[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,400,180)
                styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
            monify_title((__bridge void *)host.contentView);
        }
        NSString *html = local ? localProbe() : [NSString stringWithContentsOfFile:@"assets/Player.html"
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
