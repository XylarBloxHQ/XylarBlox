typedef void *Id;
extern Id objc_getClass(const char *);
extern Id sel_registerName(const char *);
extern Id objc_msgSend(Id, Id, ...);
extern Id objc_allocateClassPair(Id, const char *, unsigned long);
extern void objc_registerClassPair(Id);
extern unsigned char class_addMethod(Id, Id, void (*)(void), const char *);
extern int CFRunLoopRunInMode(Id, double, unsigned char);
extern Id kCFRunLoopDefaultMode;
extern int printf(const char *, ...);
extern unsigned long long mach_absolute_time(void);
struct scale { unsigned numer, denom; };
extern int mach_timebase_info(struct scale *);
static int calls;
static unsigned long long first, last;
static void tick(Id self, Id sel, Id link) {
    last = mach_absolute_time();
    if (calls++ == 0) first = last;
}
int main(void) {
    Id screen = objc_msgSend(objc_getClass("NSScreen"), sel_registerName("mainScreen"));
    if (!screen) return 2;
    Id cls = objc_allocateClassPair(objc_getClass("NSObject"), "LauncherCadenceProbe", 0);
    Id method = sel_registerName("tick:");
    if (!cls || !class_addMethod(cls, method, (void (*)(void))tick, "v@:@")) return 5;
    objc_registerClassPair(cls);
    Id target = objc_msgSend(cls, sel_registerName("new"));
    Id link = objc_msgSend(screen, sel_registerName("displayLinkWithTarget:selector:"), target, method);
    if (!link) return 3;
    double duration = ((double (*)(Id,Id))objc_msgSend)(link, sel_registerName("duration"));
    objc_msgSend(link, sel_registerName("setPreferredFramesPerSecond:"), 240L);
    objc_msgSend(link, sel_registerName("addToRunLoop:forMode:"), (Id)0, kCFRunLoopDefaultMode);
    CFRunLoopRunInMode(kCFRunLoopDefaultMode, 2.0, 0);
    struct scale scale;
    mach_timebase_info(&scale);
    double seconds = (last-first)*(double)scale.numer/scale.denom/1e9;
    printf("guest_period_ms=%.4f callbacks=%d span_s=%.4f callbacks_per_s=%.2f\n", duration*1e3,calls,seconds,(calls-1)/seconds);
    return calls > 1 ? 0 : 4;
}
