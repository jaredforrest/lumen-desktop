#pragma once
/* Both native clients acknowledge pings and keep running until a test command closes them. */
#include <wayland-client.h>
#include "xdg-shell-client-protocol.h"

static void ping(void *d, struct xdg_wm_base *w, uint32_t serial) {
    (void)d;
    xdg_wm_base_pong(w, serial);
}
static const struct xdg_wm_base_listener wm_listener = {ping};

static void top_configure(void *d, struct xdg_toplevel *t, int32_t w, int32_t h, struct wl_array *states) {
    (void)d;
    (void)t;
    (void)w;
    (void)h;
    (void)states;
}
static void top_close(void *d, struct xdg_toplevel *t) {
    (void)d;
    (void)t;
}
static const struct xdg_toplevel_listener top_listener = {.configure = top_configure, .close = top_close};

static void removed(void *d, struct wl_registry *r, uint32_t n) {
    (void)d;
    (void)r;
    (void)n;
}
