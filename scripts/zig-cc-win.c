/* zig cc driver for Windows hosts.
 *
 * Rust's aarch64-unknown-linux-gnu target always passes
 * `-Wl,--fix-cortex-a53-843419`, which Zig's bundled lld rejects, and cc-rs may
 * pass `--target=aarch64-unknown-linux-gnu`, which Zig spells without the
 * vendor field. `scripts/zig-cc` does that in POSIX sh for CI, but Windows
 * cannot exec a shebang script, so the same filter runs here as a native
 * executable.
 *
 * Rustc hands the linker its arguments in a response file (`@path`), one
 * argument per line, so the file is expanded here before filtering - passing
 * it through untouched would smuggle the offending flag past the filter.
 *
 * Build:  cc -O2 -o build/zig-cc.exe scripts/zig-cc-win.c
 * Use:    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=build\zig-cc.exe
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <process.h>

#define DROP "-Wl,--fix-cortex-a53-843419"
#define DROP2 "--fix-cortex-a53-843419"
#define DROP3 "-Wl,"
#define TARGET_PREFIX "--target="
#define VENDOR "-unknown-"

static const char *zig_executable(void) {
    const char *configured = getenv("ZIG");
    if (configured && *configured) {
        return configured;
    }
    return "zig";
}

static char **argv_out;
static int argv_count;
static int argv_capacity;

static void push(char *arg) {
    if (argv_count + 2 > argv_capacity) {
        argv_capacity *= 2;
        argv_out = realloc(argv_out, (size_t)argv_capacity * sizeof(char *));
        if (!argv_out) {
            fputs("zig-cc: out of memory\n", stderr);
            exit(1);
        }
    }
    argv_out[argv_count++] = arg;
    argv_out[argv_count] = NULL;
}

/* Mirrors the sh wrapper: drop the Cortex-A53 workaround lld cannot parse,
 * and spell --target the way Zig expects. */
static void add_argument(char *arg) {
    if (strcmp(arg, DROP) == 0 || strcmp(arg, DROP2) == 0 || strcmp(arg, DROP3) == 0) {
        return;
    }
    if (strncmp(arg, TARGET_PREFIX, strlen(TARGET_PREFIX)) == 0) {
        char *normalised = malloc(strlen(arg) + 16);
        const char *cursor = arg;
        char *out = normalised;
        if (!normalised) {
            exit(1);
        }
        while (*cursor) {
            if (strncmp(cursor, VENDOR, strlen(VENDOR)) == 0) {
                cursor += strlen(VENDOR);
                *out++ = '-';
                continue;
            }
            *out++ = *cursor++;
        }
        *out = '\0';
        push(normalised);
        return;
    }
    push(arg);
}

static void add_response_file(const char *path) {
    FILE *file = fopen(path, "rb");
    if (!file) {
        fprintf(stderr, "zig-cc: cannot read %s\n", path);
        exit(1);
    }
    char line[4096];
    while (fgets(line, sizeof line, file)) {
        size_t length = strlen(line);
        while (length && (line[length - 1] == '\n' || line[length - 1] == '\r')) {
            line[--length] = '\0';
        }
        if (!length) {
            continue;
        }
        char *arg = line;
        if (length >= 2 && arg[0] == '"' && arg[length - 1] == '"') {
            arg[length - 1] = '\0';
            arg++;
        }
        add_argument(strdup(arg));
    }
    fclose(file);
}

int main(int argc, char **argv) {
    argv_capacity = argc + 16;
    argv_out = calloc((size_t)argv_capacity, sizeof(char *));
    if (!argv_out) {
        return 1;
    }
    push((char *)zig_executable());
    push((char *)"cc");
    /* Rustc does not tell the linker which target it is linking for, and Zig
     * defaults to the host, so the target has to be injected here or lld
     * resolves against the Windows system libraries. */
    push((char *)"-target");
    push((char *)(getenv("ZIGCC_TARGET") ? getenv("ZIGCC_TARGET") : "aarch64-linux-gnu"));

    for (int i = 1; i < argc; i++) {
        if (argv[i][0] == '@') {
            add_response_file(argv[i] + 1);
        } else {
            add_argument(argv[i]);
        }
    }

    if (getenv("ZIGCC_LOG")) {
        FILE *log = fopen(getenv("ZIGCC_LOG"), "a");
        if (log) {
            for (int i = 0; i < argv_count; i++) {
                fprintf(log, "[%d] <%s>\n", i, argv_out[i]);
            }
            fclose(log);
        }
    }

    intptr_t status = _spawnvp(_P_WAIT, argv_out[0], (const char *const *)argv_out);
    if (status == -1) {
        fprintf(stderr, "zig-cc: cannot run %s\n", argv_out[0]);
        return 1;
    }
    return (int)status;
}
