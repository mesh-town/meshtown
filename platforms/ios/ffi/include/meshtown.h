#ifndef MESHTOWN_H
#define MESHTOWN_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Starts the node with the settings file at `config_path` (UTF-8, NUL-terminated).
 * The node writes `web-token`, `nets/` and `node.log` into the folder of that file.
 * Blocks until the node page listens on 127.0.0.1 (at most 15 seconds) or the start fails.
 * Call it from a background thread, not from the main thread.
 * Returns:
 *    0  the node runs
 *   -1  the node is already running
 *   -2  bad path: NULL, not UTF-8, or the folder does not exist
 *   -3  the start failed (the reason is in node.log) or took more than 15 seconds
 *   -4  internal error (panic) */
int32_t meshtown_start(const char *config_path);

/* Stops the node and waits for its thread, at most 3 seconds.
 * Returns:
 *    0  the node is stopped, or it was not running
 *   -4  internal error (panic)
 *   -5  the node did not stop in 3 seconds; it still runs its stop, call again later */
int32_t meshtown_stop(void);

/* The version of the core, for example "0.3.655". The string is static: do not free it. */
const char *meshtown_version(void);

#ifdef __cplusplus
}
#endif

#endif /* MESHTOWN_H */
