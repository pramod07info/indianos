/* Test-only backend: persist part of one exact ATA write, then signal EIO. */
#define _GNU_SOURCE
#define NBDKIT_API_VERSION 2
#include <nbdkit-plugin.h>

#include <errno.h>
#include <fcntl.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#define THREAD_MODEL NBDKIT_THREAD_MODEL_SERIALIZE_CONNECTIONS
enum { SECTOR = 512, TOTAL = 256, START = 40, END = 140 };

static char *image_path;
static unsigned lbas[5], count, split, wrote;
static int fd = -1;
static bool opened;

static int bad(const char *message)
{
    nbdkit_error("%s", message);
    nbdkit_set_error(EIO);
    return -1;
}

static int config(const char *key, const char *value)
{
    if (!strcmp(key, "image") && !image_path) {
        image_path = nbdkit_absolute_path(value);
        return image_path ? 0 : -1;
    }
    if (!strcmp(key, "split") && !split) {
        unsigned parsed;
        if (nbdkit_parse_unsigned("split", value, &parsed) < 0)
            return -1;
        if (parsed == 0 || parsed >= SECTOR)
            return bad("torn-write split must be inside one sector");
        split = parsed;
        return 0;
    }
    if (!strcmp(key, "lbas") && !count) {
        for (const char *at = value;;) {
            char *end;
            errno = 0;
            unsigned long lba = strtoul(at, &end, 10);
            if (count == 5 || end == at || errno || lba < START || lba >= END)
                return bad("invalid write sequence");
            for (unsigned i = 0; i < count; i++)
                if (lbas[i] == lba)
                    return bad("duplicated sector target");
            lbas[count++] = (unsigned) lba;
            if (!*end)
                return 0;
            if (*end != ',')
                return bad("invalid write sequence delimiter");
            at = end + 1;
        }
    }
    return bad("unknown or duplicate fixture parameter");
}

static int config_complete(void)
{
    if (!image_path || !split || (count != 1 && count != 5))
        return bad("incomplete fixture parameters");
    const char *base = strrchr(image_path, '/');
    if (!base || strcmp(base, "/selected.raw"))
        return bad("only the disposable selected.raw fixture is accepted");
    const char *parent = base;
    while (parent > image_path && parent[-1] != '/')
        parent--;
    if (strncmp(parent, "g6-torn-gpt-", sizeof("g6-torn-gpt-") - 1))
        return bad("only private disposable G6 fixtures are accepted");
    return 0;
}

static void *open_image(int readonly)
{
    struct stat st;
    if (readonly || opened) {
        bad("expected one writable connection");
        return NULL;
    }
    fd = open(image_path, O_RDWR | O_NOFOLLOW | O_CLOEXEC);
    if (fd < 0 || fstat(fd, &st) || !S_ISREG(st.st_mode)
        || st.st_size != TOTAL * SECTOR || st.st_nlink != 1) {
        if (fd >= 0) close(fd);
        fd = -1;
        bad("unexpected test media");
        return NULL;
    }
    opened = true;
    return &fd;
}

static void close_image(void *handle) { (void) handle; close(fd); fd = -1; }
static void unload(void) { free(image_path); }
static int64_t get_size(void *handle) { (void) handle; return TOTAL * SECTOR; }

static int read_image(void *handle, void *buf, uint32_t bytes, uint64_t offset,
                      uint32_t flags)
{
    (void) handle; (void) flags;
    if (pread(fd, buf, bytes, offset) != bytes)
        return bad("short fixture read");
    return 0;
}

static int write_image(void *handle, const void *buf, uint32_t bytes,
                       uint64_t offset, uint32_t flags)
{
    (void) handle; (void) flags;
    if (bytes != SECTOR || wrote >= count || offset != lbas[wrote] * (uint64_t) SECTOR)
        return bad("unexpected write outside the exact publication sequence");
    const bool tear = ++wrote == count;
    const uint32_t persisted = tear ? split : bytes;
    if (pwrite(fd, buf, persisted, offset) != persisted)
        return bad("short fixture write");
    if (!tear)
        return 0;
    if (fsync(fd))
        return bad("failed to persist torn prefix");
    nbdkit_debug("G6_TORN_WRITE lba=%u size=%u prefix=%u", lbas[wrote-1], bytes, split);
    return bad("injected failure after torn sector prefix");
}

static int flush_image(void *handle, uint32_t flags)
{
    (void) handle; (void) flags;
    return fsync(fd) ? bad("fixture flush failed") : 0;
}

static struct nbdkit_plugin plugin = {
    .name = "g6-torn-fixture",
    .config = config,
    .config_complete = config_complete,
    .open = open_image,
    .close = close_image,
    .get_size = get_size,
    .pread = read_image,
    .pwrite = write_image,
    .flush = flush_image,
    .unload = unload,
    .errno_is_preserved = 0,
};
NBDKIT_REGISTER_PLUGIN(plugin)
