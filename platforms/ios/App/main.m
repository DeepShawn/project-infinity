// The game is a static library. It opens its own window, so there is nothing to do but to start it.
#import <Foundation/Foundation.h>

extern void infinity_start(void);
extern void inf_prepare(void);

int main(void) {
    @autoreleasepool {
        inf_prepare();
        infinity_start();
    }
    return 0;
}
