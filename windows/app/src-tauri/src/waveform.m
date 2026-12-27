#import <AppKit/AppKit.h>
#import <CoreAudio/CoreAudio.h>

// All callbacks and updates run on the main queue. Observe I/O without
// recording audio or asking for microphone or screen capture access.
static AudioObjectPropertyAddress output = { kAudioHardwarePropertyDefaultOutputDevice,
    kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyElementMain };
static AudioObjectPropertyAddress running = { kAudioDevicePropertyDeviceIsRunningSomewhere,
    kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyElementMain };

static NSImage *wave(int battery, int frame) {
    NSString *digits = battery < 0 ? @"" : [NSString stringWithFormat:@"%d", battery];
    NSDictionary *attrs = @{NSFontAttributeName:
        [NSFont monospacedDigitSystemFontOfSize:12 weight:NSFontWeightBold],
        NSForegroundColorAttributeName: NSColor.blackColor};
    NSSize text = [digits sizeWithAttributes:attrs];
    CGFloat width = battery < 0 ? 22 : 24 + MAX(16, ceil(text.width));
    NSImage *image = [NSImage imageWithSize:NSMakeSize(width, 18) flipped:NO
        drawingHandler:^BOOL(NSRect __unused rect) {
            [NSColor.blackColor setFill];
            for (int i = 0; i < 3; i++) {
                for (int side = 0; side < 2; side++) {
                    CGFloat x = side ? width - 2 - 4*i : 4*i;
                    CGFloat t = frame * M_PI / 8 + i * 1.6 + side * 0.9;
                    CGFloat height = frame < 0 ? 5 + 5*i : 8 + i + 5*sin(t);
                    NSRect bar = NSMakeRect(x, 9 - height/2, 2, height);
                    [[NSBezierPath bezierPathWithRoundedRect:bar xRadius:1 yRadius:1] fill];
                }
            }
            [digits drawAtPoint:NSMakePoint((width-text.width)/2, (18-text.height)/2)
                 withAttributes:attrs];
            return YES;
        }];
    image.template = YES;
    return image;
}

@interface QCWaveform : NSObject
@property(nonatomic, weak) NSStatusBarButton *button;
@property(nonatomic, strong) NSImage *original;
@property(nonatomic, strong) NSImage *rest;
@property(nonatomic, strong) NSArray<NSImage *> *frames;
@property(nonatomic, strong) NSTimer *timer;
@property(nonatomic, copy) NSString *name;
@property(nonatomic) int level;
@property(nonatomic) BOOL sleeping;
@property(nonatomic) AudioDeviceID device;
@property(nonatomic, copy) AudioObjectPropertyListenerBlock listener;
@end

@implementation QCWaveform
- (void)refresh {
    UInt32 active = 0, size = sizeof(active);
    BOOL animate = self.device && !self.sleeping &&
        !NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion &&
        AudioObjectGetPropertyData(self.device, &running, 0, NULL, &size, &active) == noErr && active;
    if (!animate) {
        [self.timer invalidate];
        self.timer = nil;
        self.button.image = self.rest ?: self.original;
    } else if (!self.timer) {
        if (!self.frames) {
            NSMutableArray *images = [NSMutableArray array];
            for (int i = 0; i < 16; i++) [images addObject:wave(self.level, i)];
            self.frames = images;
        }
        __block NSUInteger index = 0;
        self.timer = [NSTimer scheduledTimerWithTimeInterval:0.1 repeats:YES block:^(NSTimer *__unused timer) {
            self.button.image = self.frames[index++ % 16];
        }];
        self.timer.tolerance = 0.02;
    }
}

- (void)bindOutput {
    if (self.device) {
        AudioObjectRemovePropertyListenerBlock(self.device, &running, dispatch_get_main_queue(), self.listener);
        self.device = 0;
    }
    AudioDeviceID current = 0;
    UInt32 size = sizeof(current);
    if (self.name.length && AudioObjectGetPropertyData(kAudioObjectSystemObject, &output,
            0, NULL, &size, &current) == noErr && current) {
        AudioObjectPropertyAddress prop = { kAudioObjectPropertyName, kAudioObjectPropertyScopeGlobal,
                                            kAudioObjectPropertyElementMain };
        CFStringRef label = NULL;
        size = sizeof(label);
        if (AudioObjectGetPropertyData(current, &prop, 0, NULL, &size, &label) == noErr && label) {
            NSString *name = CFBridgingRelease(label);
            if ([name localizedCaseInsensitiveContainsString:self.name]) {
                self.device = current;
                AudioObjectAddPropertyListenerBlock(current, &running, dispatch_get_main_queue(), self.listener);
            }
        }
    }
    [self refresh];
}

- (instancetype)init {
    if ((self = [super init])) {
        __weak QCWaveform *weak = self;
        self.listener = ^(UInt32 __unused count, const AudioObjectPropertyAddress *__unused props) {
            [weak refresh];
        };
        AudioObjectAddPropertyListenerBlock(kAudioObjectSystemObject, &output, dispatch_get_main_queue(),
            ^(UInt32 __unused count, const AudioObjectPropertyAddress *__unused props) { [weak bindOutput]; });
        NSNotificationCenter *center = NSWorkspace.sharedWorkspace.notificationCenter;
        for (NSString *event in @[NSWorkspaceScreensDidSleepNotification, NSWorkspaceScreensDidWakeNotification,
                                  NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification]) {
            [center addObserverForName:event object:nil queue:NSOperationQueue.mainQueue
                usingBlock:^(NSNotification *__unused note) {
                    if ([event isEqual:NSWorkspaceScreensDidSleepNotification]) weak.sleeping = YES;
                    if ([event isEqual:NSWorkspaceScreensDidWakeNotification]) weak.sleeping = NO;
                    [weak bindOutput];
                }];
        }
    }
    return self;
}
@end

bool qc_wave_enabled(void) {
    return ![NSUserDefaults.standardUserDefaults boolForKey:@"ClassicTrayIcon"];
}

// One status item for the lifetime of the app. Preserve Tauri's classic
// image when the battery changes so switching back requires no restart.
void qc_wave_update(void *ptr, const char *device, int level, bool toggle) {
    static QCWaveform *waveform;
    NSStatusItem *item = (__bridge NSStatusItem *)ptr;
    if (!waveform) waveform = [QCWaveform new];
    waveform.button = item.button;
    BOOL redraw = !waveform.original || waveform.level != level;
    if (redraw) waveform.original = item.button.image;
    if (toggle) [NSUserDefaults.standardUserDefaults setBool:qc_wave_enabled() forKey:@"ClassicTrayIcon"];
    NSString *name = qc_wave_enabled() ? [NSString stringWithUTF8String:device] : @"";
    if (!redraw && waveform.level == level && [waveform.name isEqual:name]) return;
    [waveform.timer invalidate];
    waveform.timer = nil;
    waveform.frames = nil;
    waveform.name = name;
    waveform.level = level;
    waveform.rest = name.length ? wave(level, -1) : nil;
    item.button.image = waveform.rest ?: waveform.original;
    [waveform bindOutput];
}
