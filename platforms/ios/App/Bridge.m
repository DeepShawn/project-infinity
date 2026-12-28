// What iOS lets nobody but its own frameworks do: dialogs, sharing, haptics, files, photos, motion.
// The words are the same as in Game.java; see `said` in platforms/native/src/os/mod.rs.
#import <AVFoundation/AVFoundation.h>
#import <CoreMotion/CoreMotion.h>
#import <Photos/Photos.h>
#import <UIKit/UIKit.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>

extern void infinity_said(const char *what, const char *text);
extern void infinity_read_document(const char *path, uint64_t visit);
extern void infinity_felt(int kind, float x, float y, float z, int quarters);

static UIWindow *window(void) {
    for (UIScene *s in UIApplication.sharedApplication.connectedScenes) {
        if (![s isKindOfClass:UIWindowScene.class]) continue;
        for (UIWindow *w in ((UIWindowScene *)s).windows) if (w.isKeyWindow || w.rootViewController) return w;
    }
    return nil;
}
static UIViewController *front(void) {
    UIViewController *c = window().rootViewController;
    while (c.presentedViewController) c = c.presentedViewController;
    return c;
}
static void say(NSString *what, NSString *text) { infinity_said(what.UTF8String, text.UTF8String); }

// ---- a question with room for many lines ---------------------------------------------------------
@interface Page : UIViewController
@property (nonatomic, copy) NSString *words;
@end
@implementation Page { UITextView *text; }
- (void)viewDidLoad {
    [super viewDidLoad];
    self.view.backgroundColor = UIColor.systemBackgroundColor;
    text = [[UITextView alloc] initWithFrame:self.view.bounds];
    text.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
    text.font = [UIFont monospacedSystemFontOfSize:15 weight:UIFontWeightRegular];
    text.autocorrectionType = UITextAutocorrectionTypeNo;
    text.autocapitalizationType = UITextAutocapitalizationTypeNone;
    text.smartQuotesType = UITextSmartQuotesTypeNo;
    text.smartDashesType = UITextSmartDashesTypeNo;
    text.text = self.words;
    [self.view addSubview:text];
    self.navigationItem.leftBarButtonItem = [[UIBarButtonItem alloc] initWithBarButtonSystemItem:UIBarButtonSystemItemCancel target:self action:@selector(no)];
    self.navigationItem.rightBarButtonItem = [[UIBarButtonItem alloc] initWithBarButtonSystemItem:UIBarButtonSystemItemDone target:self action:@selector(yes)];
    self.modalInPresentation = YES;
}
- (void)viewDidAppear:(BOOL)a { [super viewDidAppear:a]; [text becomeFirstResponder]; }
- (void)no { say(@"text", nil); [self dismissViewControllerAnimated:YES completion:nil]; }
- (void)yes { say(@"text", text.text); [self dismissViewControllerAnimated:YES completion:nil]; }
@end

// ---- files -----------------------------------------------------------------------------------------
@interface Files : NSObject <UIDocumentPickerDelegate>
@property(nonatomic) BOOL reading;
@property(nonatomic) uint64_t visit;
@end
@implementation Files
- (void)documentPicker:(UIDocumentPickerViewController *)p didPickDocumentsAtURLs:(NSArray<NSURL *> *)urls {
    NSURL *u = urls.firstObject;
    if (!u || self.reading) return;
    self.reading = YES;
    uint64_t visit = self.visit;
    // The provider can take time to materialize the file. Stay off the
    // main queue, and hold the access scope through the last actual read.
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
        @autoreleasepool {
            BOOL open = [u startAccessingSecurityScopedResource];
            __block BOOL delivered = NO;
            @try {
                NSFileCoordinator *coord = [[NSFileCoordinator alloc] initWithFilePresenter:nil];
                [coord coordinateReadingItemAtURL:u options:NSFileCoordinatorReadingWithoutChanges
                                            error:NULL byAccessor:^(NSURL *local) {
                    if (local.isFileURL && !delivered) {
                        infinity_read_document(local.fileSystemRepresentation, visit);
                        delivered = YES;
                    }
                }];
            } @finally {
                if (open) [u stopAccessingSecurityScopedResource];
            }
            dispatch_async(dispatch_get_main_queue(), ^{
                self.reading = NO;
                if (!delivered) infinity_read_document(NULL, visit);
            });
        }
    });
}
@end

static Files *files;
static CMMotionManager *motion;
static BOOL wantsMotion;

static void ask(NSString *title, NSString *words, BOOL many) {
    if (many) {
        Page *p = [Page new];
        p.title = title;
        p.words = words;
        [front() presentViewController:[[UINavigationController alloc] initWithRootViewController:p] animated:YES completion:nil];
        return;
    }
    UIAlertController *a = [UIAlertController alertControllerWithTitle:title message:nil preferredStyle:UIAlertControllerStyleAlert];
    [a addTextFieldWithConfigurationHandler:^(UITextField *f) { f.text = words; f.clearButtonMode = UITextFieldViewModeWhileEditing; }];
    [a addAction:[UIAlertAction actionWithTitle:@"取消" style:UIAlertActionStyleCancel handler:^(UIAlertAction *_) { say(@"text", nil); }]];
    __weak UIAlertController *w = a;
    [a addAction:[UIAlertAction actionWithTitle:@"确定" style:UIAlertActionStyleDefault handler:^(UIAlertAction *_) { say(@"text", w.textFields.firstObject.text ?: @""); }]];
    [front() presentViewController:a animated:YES completion:nil];
}
/// Shows the sharing sheet; on an iPad it needs a place to point at.
static void hand(NSArray *things) {
    UIViewController *f = front();
    UIActivityViewController *c = [[UIActivityViewController alloc] initWithActivityItems:things applicationActivities:nil];
    c.popoverPresentationController.sourceView = f.view;
    c.popoverPresentationController.sourceRect = CGRectMake(CGRectGetMidX(f.view.bounds), CGRectGetMidY(f.view.bounds), 1, 1);
    [f presentViewController:c animated:YES completion:nil];
}
static NSURL *aside(NSString *name, NSData *d) {
    NSURL *u = [[NSURL fileURLWithPath:NSTemporaryDirectory()] URLByAppendingPathComponent:[name stringByReplacingOccurrencesOfString:@"/" withString:@"·"]];
    return [d writeToURL:u atomically:YES] ? u : nil;
}
static int quarters(void) {
    switch (window().windowScene.interfaceOrientation) {
        case UIInterfaceOrientationLandscapeRight: return 1;
        case UIInterfaceOrientationPortraitUpsideDown: return 2;
        case UIInterfaceOrientationLandscapeLeft: return 3;
        default: return 0;
    }
}
static void feel(void) {
    if (!motion) motion = [CMMotionManager new];
    if (!motion.deviceMotionAvailable || motion.deviceMotionActive) return;
    motion.deviceMotionUpdateInterval = 1.0 / 60;
    [motion startDeviceMotionUpdatesToQueue:NSOperationQueue.mainQueue withHandler:^(CMDeviceMotion *m, NSError *e) {
        if (!m) return;
        int q = quarters();
        infinity_felt(0, m.gravity.x, m.gravity.y, m.gravity.z, q);
        infinity_felt(1, m.rotationRate.x, m.rotationRate.y, m.rotationRate.z, q);
    }];
}

bool inf_call(const char *what, const char *a, const char *b, const uint8_t *data, size_t n) {
    NSString *w = @(what), *x = @(a), *y = @(b);
    NSData *d = [NSData dataWithBytes:data length:n];
    // The game is in the middle of a frame; everything here waits until it is over.
    dispatch_async(dispatch_get_main_queue(), ^{
        if ([w isEqual:@"buzz"]) {
            UIImpactFeedbackGenerator *g = [[UIImpactFeedbackGenerator alloc] initWithStyle:x.intValue > 25 ? UIImpactFeedbackStyleMedium : UIImpactFeedbackStyleLight];
            [g impactOccurred];
        } else if ([w isEqual:@"copy"]) UIPasteboard.generalPasteboard.string = x;
        else if ([w isEqual:@"share"]) hand(@[ x, [NSURL URLWithString:y] ?: y ]);
        else if ([w isEqual:@"ask"]) ask(x, y, NO);
        else if ([w isEqual:@"ask long"]) ask(x, y, YES);
        else if ([w isEqual:@"motion"]) { wantsMotion = YES; feel(); }
        else if ([w isEqual:@"end_motion"]) { wantsMotion = NO; [motion stopDeviceMotionUpdates]; }
        else if ([w isEqual:@"export"]) { NSURL *u = aside(x, d); if (u) hand(@[ u ]); }
        else if ([w isEqual:@"import"]) {
            if (!files) files = [Files new];
            if (files.reading) {
                UIAlertController *alert = [UIAlertController alertControllerWithTitle:@"正在读取文件"
                      message:@"请等当前文件读取完毕后再选择下一份。" preferredStyle:UIAlertControllerStyleAlert];
                [alert addAction:[UIAlertAction actionWithTitle:@"好" style:UIAlertActionStyleDefault handler:nil]];
                [front() presentViewController:alert animated:YES completion:nil];
                return;
            }
            UIDocumentPickerViewController *p = [[UIDocumentPickerViewController alloc] initForOpeningContentTypes:@[ UTTypeItem ] asCopy:NO];
            files.visit = (uint64_t)x.longLongValue;
            p.delegate = files;
            [front() presentViewController:p animated:YES completion:nil];
        } else if ([w isEqual:@"photo"]) {
            [PHPhotoLibrary requestAuthorizationForAccessLevel:PHAccessLevelAddOnly handler:^(PHAuthorizationStatus s) {
                if (s != PHAuthorizationStatusAuthorized && s != PHAuthorizationStatusLimited) return;
                [PHPhotoLibrary.sharedPhotoLibrary performChanges:^{ [[PHAssetCreationRequest creationRequestForAsset] addResourceWithType:PHAssetResourceTypePhoto data:d options:nil]; } completionHandler:nil];
            }];
        }
    });
    return true;
}

static void powerLimits(void) {
    NSProcessInfo *p = NSProcessInfo.processInfo;
    NSInteger state = p.thermalState;
    if (p.lowPowerModeEnabled && state < 1) state = 1;
    say(@"power", @(state).stringValue);
}

/// Before the game starts: its sound goes along with the player's music and with the silent switch.
void inf_prepare(void) {
    [AVAudioSession.sharedInstance setCategory:AVAudioSessionCategoryAmbient error:nil];
    [AVAudioSession.sharedInstance setActive:YES error:nil];
    NSNotificationCenter *c = NSNotificationCenter.defaultCenter;
    // Sensors cost power, so they rest while the game does.
    [c addObserverForName:UIApplicationWillResignActiveNotification object:nil queue:nil usingBlock:^(NSNotification *_) { if (motion.deviceMotionActive) [motion stopDeviceMotionUpdates]; }];
    [c addObserverForName:UIApplicationDidBecomeActiveNotification object:nil queue:nil usingBlock:^(NSNotification *_) { if (wantsMotion) feel(); powerLimits(); }];
    [c addObserverForName:NSProcessInfoThermalStateDidChangeNotification object:nil queue:nil usingBlock:^(NSNotification *_) { powerLimits(); }];
    [c addObserverForName:NSProcessInfoPowerStateDidChangeNotification object:nil queue:nil usingBlock:^(NSNotification *_) { powerLimits(); }];
    powerLimits();
}
