#import <AVFoundation/AVFoundation.h>
#import <Speech/Speech.h>
#include <stdbool.h>
#include <stdint.h>

typedef void (*SidSpeechEvent)(uint64_t, int32_t, const char *);

enum {
    SidSpeechListening = 1,
    SidSpeechPartial = 2,
    SidSpeechFinal = 3,
    SidSpeechPermissionDenied = 4,
    SidSpeechUnavailable = 5,
    SidSpeechFailed = 6,
    // Siri and Dictation are both off: the Speech framework recognizes nothing without one of them.
    SidSpeechDictationOff = 7,
};

@interface SidSpeechCapture : NSObject
@property(nonatomic) uint64_t number;
@property(nonatomic) SidSpeechEvent event;
@property(nonatomic, strong) SFSpeechRecognizer *recognizer;
@property(nonatomic, strong) SFSpeechAudioBufferRecognitionRequest *request;
@property(nonatomic, strong) SFSpeechRecognitionTask *task;
@property(nonatomic, strong) AVAudioEngine *engine;
@property(nonatomic, copy) NSString *text;
@property(nonatomic) BOOL local;
@property(nonatomic) BOOL tapped;
@property(nonatomic) BOOL audioStopped;
@property(nonatomic) BOOL stopping;
- (void)authorizeSpeech;
- (void)stop;
- (void)cancel;
@end

// All session transitions run on the main queue. The audio tap only holds the request.
static SidSpeechCapture *current;

@implementation SidSpeechCapture

- (void)stopAudio {
    if (self.audioStopped) return;
    self.audioStopped = YES;
    [self.engine stop];
    if (self.tapped) {
        [self.engine.inputNode removeTapOnBus:0];
        self.tapped = NO;
    }
    [self.request endAudio];
}

- (void)cancel {
    if (current != self) return;
    current = nil;
    [self stopAudio];
    [self.task cancel];
    self.task = nil;
    self.request = nil;
    self.engine = nil;
}

- (void)finish:(int32_t)kind {
    if (current != self) return;
    NSString *text = self.text;
    [self cancel];
    self.event(self.number, kind, text.UTF8String);
}

// Ends the capture as failed, telling why in the event's text (for the log, never as dictation).
- (void)failWithReason:(NSString *)reason {
    if (current != self) return;
    [self cancel];
    self.event(self.number, SidSpeechFailed, (reason ?: @"").UTF8String);
}

- (void)fail:(NSError *)error {
    [self failWithReason:error ? [NSString stringWithFormat:@"%@ %ld: %@", error.domain, (long)error.code, error.localizedDescription] : nil];
}

- (void)startAudio {
    if (current != self) return;
    if (!self.recognizer.isAvailable || (self.local && !self.recognizer.supportsOnDeviceRecognition)) {
        [self finish:SidSpeechUnavailable];
        return;
    }
    AVAudioEngine *engine = [[AVAudioEngine alloc] init];
    AVAudioInputNode *input = engine.inputNode;
    AVAudioFormat *format = [input outputFormatForBus:0];
    if (!input || !format.channelCount || format.sampleRate <= 0) {
        [self finish:SidSpeechUnavailable];
        return;
    }

    SFSpeechAudioBufferRecognitionRequest *request = [[SFSpeechAudioBufferRecognitionRequest alloc] init];
    request.requiresOnDeviceRecognition = self.local;
    request.shouldReportPartialResults = YES;
    request.taskHint = SFSpeechRecognitionTaskHintDictation;
    self.engine = engine;
    self.request = request;
    __weak SidSpeechCapture *weakSelf = self;
    self.task = [self.recognizer recognitionTaskWithRequest:request resultHandler:^(SFSpeechRecognitionResult *result, NSError *error) {
        dispatch_async(dispatch_get_main_queue(), ^{
            SidSpeechCapture *capture = weakSelf;
            if (!capture || current != capture) return;
            if (result) {
                capture.text = result.bestTranscription.formattedString;
                if (result.isFinal) {
                    [capture finish:SidSpeechFinal];
                    return;
                }
                capture.event(capture.number, SidSpeechPartial, capture.text.UTF8String);
            }
            if (error) {
                if (capture.stopping || capture.text.length) {
                    [capture finish:SidSpeechFinal];
                } else if ([error.domain isEqualToString:@"kLSRErrorDomain"] && error.code == 201) {
                    [capture finish:SidSpeechDictationOff];
                } else {
                    [capture fail:error];
                }
            }
        });
    }];
    @try {
        // The replacement API is unavailable on Sid's minimum supported macOS.
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
        [input installTapOnBus:0 bufferSize:1024 format:format block:^(AVAudioPCMBuffer *buffer, AVAudioTime *_) {
            [request appendAudioPCMBuffer:buffer];
        }];
#pragma clang diagnostic pop
        self.tapped = YES;
        [engine prepare];
        NSError *failure = nil;
        if (![engine startAndReturnError:&failure]) {
            [self fail:failure];
            return;
        }
    } @catch (NSException *exception) {
        // A disconnected input device can invalidate its format during setup.
        [self failWithReason:exception.reason];
        return;
    }
    self.event(self.number, SidSpeechListening, NULL);
}

- (void)authorizeMicrophone {
    switch ([AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeAudio]) {
    case AVAuthorizationStatusAuthorized:
        [self startAudio];
        break;
    case AVAuthorizationStatusNotDetermined: {
        [AVCaptureDevice requestAccessForMediaType:AVMediaTypeAudio completionHandler:^(BOOL allowed) {
            dispatch_async(dispatch_get_main_queue(), ^{
                if (allowed) [self startAudio];
                else [self finish:SidSpeechPermissionDenied];
            });
        }];
        break;
    }
    default:
        [self finish:SidSpeechPermissionDenied];
        break;
    }
}

- (void)authorizeSpeech {
    switch (SFSpeechRecognizer.authorizationStatus) {
    case SFSpeechRecognizerAuthorizationStatusAuthorized:
        [self authorizeMicrophone];
        break;
    case SFSpeechRecognizerAuthorizationStatusNotDetermined: {
        [SFSpeechRecognizer requestAuthorization:^(SFSpeechRecognizerAuthorizationStatus status) {
            dispatch_async(dispatch_get_main_queue(), ^{
                if (current != self) return;
                if (status == SFSpeechRecognizerAuthorizationStatusAuthorized) [self authorizeMicrophone];
                else [self finish:SidSpeechPermissionDenied];
            });
        }];
        break;
    }
    default:
        [self finish:SidSpeechPermissionDenied];
        break;
    }
}

- (void)stop {
    if (!self.request) {
        [self finish:SidSpeechFinal];
        return;
    }
    if (self.stopping) return;
    self.stopping = YES;
    [self stopAudio];
    // A language can return its last partial result without ever delivering a final result.
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(1.5 * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{
        [self finish:SidSpeechFinal];
    });
}

@end

bool sid_speech_available(void) {
    NSBundle *bundle = NSBundle.mainBundle;
    return [bundle objectForInfoDictionaryKey:@"NSSpeechRecognitionUsageDescription"] != nil
        && [bundle objectForInfoDictionaryKey:@"NSMicrophoneUsageDescription"] != nil;
}

static SFSpeechRecognizer *recognizer(const char *language) {
    NSString *identifier = [NSString stringWithUTF8String:language];
    if (!identifier) return nil;
    return [[SFSpeechRecognizer alloc] initWithLocale:[NSLocale localeWithLocaleIdentifier:identifier]];
}

int32_t sid_speech_mode(const char *language) {
    SFSpeechRecognizer *speech = recognizer(language);
    if (!speech) return 0;
    return speech.supportsOnDeviceRecognition ? 1 : 2;
}

bool sid_speech_start(uint64_t number, const char *language, bool online, SidSpeechEvent event) {
    if (current || !NSThread.isMainThread || !sid_speech_available()) return false;
    SFSpeechRecognizer *speech = recognizer(language);
    BOOL local = speech.supportsOnDeviceRecognition;
    if (!speech || (!local && !online)) return false;
    SidSpeechCapture *capture = [[SidSpeechCapture alloc] init];
    capture.number = number;
    capture.event = event;
    capture.recognizer = speech;
    capture.local = local;
    current = capture;
    [capture authorizeSpeech];
    return true;
}

void sid_speech_stop(uint64_t number) {
    SidSpeechCapture *capture = current;
    if (capture.number == number) [capture stop];
}

void sid_speech_cancel(uint64_t number) {
    SidSpeechCapture *capture = current;
    if (capture.number == number) [capture cancel];
}
