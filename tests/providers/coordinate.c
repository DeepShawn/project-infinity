// Run in a new temporary directory. The function is the same Rust ABI
// reached from the iOS coordinator while it holds security-scoped access.
#include <assert.h>
#include <stdint.h>
#include <stdio.h>

extern void infinity_read_document(const char *path, uint64_t visit);
extern int64_t intake_control(int64_t which);

int main(void) {
    const char *name = "来信 ∞.infinity";
    FILE *doc = fopen(name, "wb");
    assert(doc);
    for (int i = 0; i < 1234567; ++i) assert(fputc(i & 255, doc) != EOF);
    assert(fclose(doc) == 0);
    FILE *huge = fopen("huge", "wb");
    assert(huge && fseek(huge, 64L << 20, SEEK_SET) == 0);
    assert(fputc(1, huge) != EOF && fclose(huge) == 0);

    uint64_t stale = intake_control(0);
    intake_control(1);
    infinity_read_document(name, stale);
    assert(intake_control(4) == -1);
    uint64_t visit = intake_control(0);
    infinity_read_document(name, visit);
    assert(intake_control(4) == 1234567);
    infinity_read_document(name, visit);
    assert(intake_control(4) == -1);

    const char *bad[] = {"missing", ".", "huge", NULL};
    for (unsigned i = 0; i < sizeof(bad)/sizeof(*bad); ++i) {
        infinity_read_document(bad[i], intake_control(0));
        assert(intake_control(4) == 0 && intake_control(3) == -1);
    }
    infinity_read_document(name, intake_control(0));
    assert(intake_control(4) == 1234567 && intake_control(2) == 6);
    puts("C ABI passed a UTF-8 path twice, discarded stale and replayed visits, rejected four invalid inputs");
    return 0;
}
