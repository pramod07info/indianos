/* Test-only ATA backing faults on one fixed sequence of disposable sectors. */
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
enum fault_mode { TORN, DROP, STALE, VOLATILE };
static enum fault_mode mode;
static unsigned lbas[5], count, split, wrote;
static bool mode_seen, stale_pending, barrier_pending, barrier_lost;
static uint8_t stale_sector[SECTOR];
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
    if (!strcmp(key, "mode") && !mode_seen) {
        if (!strcmp(value, "drop"))
            mode = DROP;
        else if (!strcmp(value, "stale"))
            mode = STALE;
        else if (!strcmp(value, "volatile"))
            mode = VOLATILE;
        else
            return bad("unknown fault mode");
        mode_seen = true;
        return 0;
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
    if (!image_path || (mode == TORN && (!split || (count != 1 && count != 5)))
        || (mode != TORN && (split || !count))
        || (mode == STALE && count != 5) || (mode == VOLATILE && count != 4))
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
    const uint64_t target = lbas[count-1] * (uint64_t) SECTOR;
    if (stale_pending && offset <= target && target + SECTOR <= offset + bytes) {
        memcpy((uint8_t *)buf + (target - offset), stale_sector, SECTOR);
        stale_pending = false;
        nbdkit_debug("G6_STALE_READ lba=%u size=%u", lbas[count-1], SECTOR);
    }
    // The last immediate post-PIO read must still see the new bank.
    // Only the following flush is permitted to lose the earlier sector.
    if (mode == VOLATILE && wrote == count && !barrier_pending && !barrier_lost
        && offset <= target && target + SECTOR <= offset + bytes) {
        barrier_pending = true;
        nbdkit_debug("G6_BEFORE_BARRIER_READ lba=%u size=%u", lbas[count-1], SECTOR);
    }
    return 0;
}

static int write_image(void *handle, const void *buf, uint32_t bytes,
                       uint64_t offset, uint32_t flags)
{
    (void) handle; (void) flags;
    if (bytes != SECTOR || wrote >= count || offset != lbas[wrote] * (uint64_t) SECTOR)
        return bad("unexpected write outside the exact publication sequence");
    if (mode == VOLATILE && !wrote
        && (pread(fd, stale_sector, SECTOR, offset) != SECTOR
            || !memcmp(stale_sector, buf, SECTOR)))
        return bad("volatile write needs a distinct old data sector");
    const bool fault_now = ++wrote == count;
    if (fault_now && mode == DROP) {
        nbdkit_debug("G6_DROPPED_WRITE lba=%u size=%u", lbas[wrote-1], bytes);
        return 0;
    }
    if (fault_now && mode == STALE) {
        if (pread(fd, stale_sector, SECTOR, offset) != SECTOR
            || !memcmp(stale_sector, buf, SECTOR))
            return bad("stale readback needs a distinct old sector");
        stale_pending = true;
    }
    const bool tear = fault_now && mode == TORN;
    const uint32_t persisted = tear ? split : bytes;
    if (pwrite(fd, buf, persisted, offset) != persisted)
        return bad("short fixture write");
    if (!tear) {
        if (mode != TORN)
            nbdkit_debug("G6_PERSISTED_WRITE lba=%u size=%u", lbas[wrote-1], bytes);
        return 0;
    }
    if (fsync(fd))
        return bad("failed to persist torn prefix");
    nbdkit_debug("G6_TORN_WRITE lba=%u size=%u prefix=%u", lbas[wrote-1], bytes, split);
    return bad("injected failure after torn sector prefix");
}

static int flush_image(void *handle, uint32_t flags)
{
    (void) handle; (void) flags;
    if (mode == VOLATILE && barrier_pending) {
        const uint64_t offset = lbas[0] * (uint64_t) SECTOR;
        if (pwrite(fd, stale_sector, SECTOR, offset) != SECTOR || fsync(fd))
            return bad("failed to discard one previously readable data sector");
        barrier_pending = false;
        barrier_lost = true;
        // Record the loss while acknowledging the actual flush request.
        nbdkit_debug("G6_LOST_ON_FLUSH lba=%u size=%u", lbas[0], SECTOR);
        return 0;
    }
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
