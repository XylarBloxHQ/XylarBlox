/* XylarBlox compatibility library for the private MacOBlox/Darling engine.
 *
 * Darling does not implement the sysctl machdep.cpu.brand_string. Roblox
 * reads it into an uninitialised buffer and passes the bytes to its crash
 * reporter as --annotation=CPUMake=<bytes>. When those bytes are not valid
 * UTF-8, Darling's NSProcessInfo yields a nil argument, -[NSUserDefaults
 * parseArguments] throws "Cannot set nil objects nor nil keys", and Roblox
 * exits with "Failed to initialize crash reporter".
 *
 * Only when the real sysctl fails, this answers with the host CPU name that
 * XylarBlox passes in XYLAR_CPU_BRAND (from /proc/cpuinfo), or with an empty
 * string. Everything else goes to Darling unchanged. Built freestanding by
 * tools/build-compat-dylib.sh; no Roblox file is modified. */

typedef unsigned long size_t;
extern int sysctlbyname(const char *, void *, size_t *, void *, size_t);
extern char *getenv(const char *);

static int same(const char *a, const char *b) {
    while (*a && *a == *b) {
        a++;
        b++;
    }
    return *a == *b;
}

static int xylar_sysctlbyname(const char *name, void *old, size_t *oldlen, void *new, size_t newlen) {
    int result = sysctlbyname(name, old, oldlen, new, newlen);
    if (result == 0 || !name || new || !oldlen || !same(name, "machdep.cpu.brand_string"))
        return result;
    const char *brand = getenv("XYLAR_CPU_BRAND");
    if (!brand)
        brand = "";
    size_t length = 0;
    while (brand[length] && length < 127)
        length++;
    if (old) {
        if (*oldlen < length + 1)
            return result;
        char *out = old;
        for (size_t i = 0; i < length; i++)
            out[i] = brand[i];
        out[length] = 0;
    }
    *oldlen = length + 1;
    return 0;
}

__attribute__((used, section("__DATA,__interpose"))) static const struct {
    const void *replacement;
    const void *original;
} xylar_interpose[] = {{(const void *)xylar_sysctlbyname, (const void *)sysctlbyname}};
