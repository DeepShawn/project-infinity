// The game is a static library. It opens its own window, so there is nothing to do but to start it.
#import <Foundation/Foundation.h>

#if TARGET_OS_SIMULATOR
#import <Metal/Metal.h>
#import <objc/runtime.h>
// The graphics library asks every device whether it can fill command buffers by itself. A phone
// answers; the simulator ends the program. Here it says no instead.
static id none(id self, SEL s, id descriptor, NSUInteger n, MTLResourceOptions o) { return nil; }
__attribute__((constructor)) static void soften(void) {
    id<MTLDevice> d = MTLCreateSystemDefaultDevice();
    Method m = d ? class_getInstanceMethod(object_getClass(d), @selector(newIndirectCommandBufferWithDescriptor:maxCommandCount:options:)) : NULL;
    if (m) method_setImplementation(m, (IMP)none);
}
#endif

extern void infinity_start(void);
extern void inf_prepare(void);

int main(void) {
    @autoreleasepool {
        inf_prepare();
        infinity_start();
    }
    return 0;
}
