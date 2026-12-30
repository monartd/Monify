// Opt-in device monitor. This module has no player, account or media APIs.
// Both sides of the IOProc share one clock. Never change the default device.
#import <Foundation/Foundation.h>
#import <CoreAudio/CoreAudio.h>
#import <CoreAudio/CATapDescription.h>
#import <CoreAudio/AudioHardwareTapping.h>
#include <stdatomic.h>
#include <unistd.h>

typedef unsigned (*Render)(void *, float (*)[2], unsigned);
typedef struct {
    AudioDeviceID output, aggregate;
    AudioObjectID tap;
    AudioDeviceIOProcID proc;
    Float64 rate;
    Render render;
    void *context;
    atomic_uint flags;
} Monitor;

static bool readProperty(AudioObjectID obj, UInt32 key, UInt32 scope, void *dst, UInt32 size) {
    AudioObjectPropertyAddress addr = {key, scope, kAudioObjectPropertyElementMain};
    UInt32 n = size;
    return AudioObjectGetPropertyData(obj, &addr, 0, NULL, &n, dst) == noErr && n == size;
}

#define GLOBAL kAudioObjectPropertyScopeGlobal
#define INPUT kAudioObjectPropertyScopeInput
#define OUTPUT kAudioObjectPropertyScopeOutput

static AudioDeviceID defaultDevice(void) {
    AudioDeviceID id = 0;
    return readProperty(kAudioObjectSystemObject, kAudioHardwarePropertyDefaultOutputDevice,
                        GLOBAL, &id, sizeof(id)) ? id : 0;
}

static bool noPhysicalInputs(AudioDeviceID id) {
    AudioObjectPropertyAddress addr = {kAudioDevicePropertyStreams, INPUT, 0};
    UInt32 size = 0;
    return AudioObjectGetPropertyDataSize(id, &addr, 0, NULL, &size) == noErr && size == 0;
}

// Accept exactly one stereo Float32 stream. Reject extra streams instead
// of accidentally mixing in an input or dropping a surround channel.
static Float64 stereoRate(AudioDeviceID id, UInt32 scope) {
    AudioObjectPropertyAddress addr = {kAudioDevicePropertyStreams, scope, 0};
    AudioStreamID stream;
    UInt32 n = 0;
    AudioStreamBasicDescription f = {0};
    if (AudioObjectGetPropertyDataSize(id, &addr, 0, NULL, &n) != noErr ||
        n != sizeof(stream) ||
        !readProperty(id, addr.mSelector, scope, &stream, n) ||
        !readProperty(stream, kAudioStreamPropertyVirtualFormat, GLOBAL, &f, sizeof(f)) ||
        f.mFormatID != kAudioFormatLinearPCM || !(f.mFormatFlags & kAudioFormatFlagIsFloat) ||
        (f.mFormatFlags & kAudioFormatFlagIsBigEndian) || f.mBitsPerChannel != 32 ||
        f.mChannelsPerFrame != 2 || f.mBytesPerFrame !=
            ((f.mFormatFlags & kAudioFormatFlagIsNonInterleaved) ? 4 : 8) ||
        !(f.mSampleRate >= 32000 && f.mSampleRate <= 192000)) return 0;
    return f.mSampleRate;
}

static UInt32 frames(const AudioBufferList *list) {
    if (!list || (list->mNumberBuffers != 1 && list->mNumberBuffers != 2)) return 0;
    UInt32 channels = 2 / list->mNumberBuffers;
    for (UInt32 i = 0; i < list->mNumberBuffers; i++) {
        AudioBuffer b = list->mBuffers[i];
        if (!b.mData || b.mNumberChannels != channels ||
            b.mDataByteSize != list->mBuffers[0].mDataByteSize ||
            b.mDataByteSize % (channels * sizeof(float))) return 0;
    }
    return list->mBuffers[0].mDataByteSize / (channels * sizeof(float));
}

// The IOProc never calls Objective-C, performs I/O or allocates memory.
// Share this adapter with the offline stereo test.
unsigned monify_monitor_render(const AudioBufferList *input, AudioBufferList *output,
                               Render render, void *context) {
    UInt32 n = frames(input);
    if (!n || frames(output) != n) return 8;
    unsigned flags = 1;
    float chunk[256][2];
    for (UInt32 i = 0; i < n; i += 256) {
        UInt32 count = n - i < 256 ? n - i : 256;
        if (input->mNumberBuffers == 1) {
            memcpy(chunk, (float *)input->mBuffers[0].mData + 2*i, sizeof(chunk[0])*count);
        } else {
            for (UInt32 c = 0; c < 2; c++)
                for (UInt32 j = 0; j < count; j++)
                    chunk[j][c] = ((float *)input->mBuffers[c].mData)[i+j];
        }
        flags |= render(context, chunk, count);
        if (output->mNumberBuffers == 1) {
            memcpy((float *)output->mBuffers[0].mData + 2*i, chunk, sizeof(chunk[0])*count);
        } else {
            for (UInt32 c = 0; c < 2; c++)
                for (UInt32 j = 0; j < count; j++)
                    ((float *)output->mBuffers[c].mData)[i+j] = chunk[j][c];
        }
    }
    return flags;
}

static OSStatus process(AudioObjectID id, const AudioTimeStamp *now, const AudioBufferList *input,
                        const AudioTimeStamp *inTime, AudioBufferList *output,
                        const AudioTimeStamp *outTime, void *data) {
    (void)id; (void)now; (void)inTime; (void)outTime;
    Monitor *m = data;
    unsigned flags = monify_monitor_render(input, output, m->render, m->context);
    atomic_fetch_or_explicit(&m->flags, flags, memory_order_relaxed);
    return noErr;
}

void monify_monitor_close(Monitor *m) {
    if (!m) return;
    if (m->proc) {
        AudioDeviceStop(m->aggregate, m->proc);
        AudioDeviceDestroyIOProcID(m->aggregate, m->proc);
    }
    if (m->aggregate) AudioHardwareDestroyAggregateDevice(m->aggregate);
    if (@available(macOS 14.2, *)) {
        if (m->tap) AudioHardwareDestroyProcessTap(m->tap);
    }
    free(m);
}

static int prepare(Monitor *m) API_AVAILABLE(macos(14.2)) {
    m->output = defaultDevice();
    if (!m->output || !noPhysicalInputs(m->output) ||
        !(m->rate = stereoRate(m->output, OUTPUT))) return 2;
    // Exclude our render process to prevent feedback and double filtering.
    pid_t pid = getpid();
    AudioObjectID own = 0;
    UInt32 size = sizeof(own);
    AudioObjectPropertyAddress address = {kAudioHardwarePropertyTranslatePIDToProcessObject, GLOBAL, 0};
    if (AudioObjectGetPropertyData(kAudioObjectSystemObject, &address, sizeof(pid),
                                   &pid, &size, &own) != noErr || !own) return 3;
    CFStringRef uid = NULL;
    if (!readProperty(m->output, kAudioDevicePropertyDeviceUID, GLOBAL, &uid, sizeof(uid)) || !uid) return 2;
    NSString *device = CFBridgingRelease(uid);
    CATapDescription *tap = [[CATapDescription alloc] initExcludingProcesses:@[@(own)]
                                                           andDeviceUID:device withStream:0];
    if (!tap) return 3;
    tap.privateTap = YES;
    tap.name = @"Monify EQ";
    tap.muteBehavior = CATapMutedWhenTapped;
    if (AudioHardwareCreateProcessTap(tap, &m->tap) != noErr || !m->tap) return 3;
    NSDictionary *config = @{
        @kAudioAggregateDeviceUIDKey: NSUUID.UUID.UUIDString,
        @kAudioAggregateDeviceNameKey: @"Monify EQ",
        @kAudioAggregateDeviceIsPrivateKey: @YES,
        @kAudioAggregateDeviceIsStackedKey: @NO,
        @kAudioAggregateDeviceMainSubDeviceKey: device,
        @kAudioAggregateDeviceSubDeviceListKey: @[@{@kAudioSubDeviceUIDKey:device}],
        @kAudioAggregateDeviceTapListKey: @[@{
            @kAudioSubTapUIDKey:tap.UUID.UUIDString,
            @kAudioSubTapDriftCompensationKey:@YES
        }]
    };
    if (AudioHardwareCreateAggregateDevice((__bridge CFDictionaryRef)config,
                                           &m->aggregate) != noErr || !m->aggregate) return 3;
    // HAL may not have published both streams yet. Nothing is muted at this stage.
    for (int i = 0; i < 50; i++) {
        if (stereoRate(m->aggregate, INPUT) == m->rate &&
            stereoRate(m->aggregate, OUTPUT) == m->rate) return 0;
        usleep(10000);
    }
    return 2;
}

int monify_monitor_open(Monitor **result, double *rate) {
    @autoreleasepool {
        if (@available(macOS 14.2, *)) {
            if (![NSBundle.mainBundle objectForInfoDictionaryKey:@"NSAudioCaptureUsageDescription"]) return 3;
            Monitor *m = calloc(1, sizeof(*m));
            if (!m) return 3;
            atomic_init(&m->flags, 0);
            int err = prepare(m);
            if (err) { monify_monitor_close(m); return err; }
            *result = m;
            *rate = m->rate;
            return 0;
        }
        return 1;
    }
}

bool monify_monitor_start(Monitor *m, Render render, void *context) {
    m->context = context;
    m->render = render;
    if (defaultDevice() != m->output || !noPhysicalInputs(m->output)) return false;
    if (AudioDeviceCreateIOProcID(m->aggregate, process, m, &m->proc) != noErr) return false;
    return AudioDeviceStart(m->aggregate, m->proc) == noErr;
}

unsigned monify_monitor_poll(Monitor *m) {
    if (defaultDevice() != m->output || stereoRate(m->output, OUTPUT) != m->rate ||
        !noPhysicalInputs(m->output)) return 16;
    return atomic_exchange_explicit(&m->flags, 0, memory_order_relaxed);
}
