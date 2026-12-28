#pragma once
#include <stdio.h>
#include <wayland-client.h>
#include "pointer-constraints-unstable-v1-client-protocol.h"

static struct zwp_locked_pointer_v1 *locked_pointer;
static struct zwp_confined_pointer_v1 *confined_pointer;

static void active_lock(void *d, struct zwp_locked_pointer_v1 *p) {
    (void)d;
    (void)p;
    puts("locked");
    fflush(stdout);
}
static void inactive_lock(void *d, struct zwp_locked_pointer_v1 *p) {
    (void)d;
    (void)p;
    puts("unlocked");
    fflush(stdout);
}
static const struct zwp_locked_pointer_v1_listener lock_listener = {active_lock, inactive_lock};
static void active_confine(void *d, struct zwp_confined_pointer_v1 *p) {
    (void)d;
    (void)p;
    puts("confined");
    fflush(stdout);
}
static void inactive_confine(void *d, struct zwp_confined_pointer_v1 *p) {
    (void)d;
    (void)p;
    puts("unconfined");
    fflush(stdout);
}
static const struct zwp_confined_pointer_v1_listener confine_listener = {active_confine, inactive_confine};
static void pointer_enter(void *d, struct wl_pointer *p, uint32_t s, struct wl_surface *w, wl_fixed_t x,
                          wl_fixed_t y) {
    (void)d;
    (void)p;
    (void)s;
    (void)w;
    printf("enter %.2f %.2f\n", wl_fixed_to_double(x), wl_fixed_to_double(y));
    fflush(stdout);
}
static void pointer_leave(void *d, struct wl_pointer *p, uint32_t s, struct wl_surface *w) {
    (void)d;
    (void)p;
    (void)s;
    (void)w;
}
static void pointer_motion(void *d, struct wl_pointer *p, uint32_t t, wl_fixed_t x, wl_fixed_t y) {
    (void)d;
    (void)p;
    (void)t;
    printf("motion %.2f %.2f\n", wl_fixed_to_double(x), wl_fixed_to_double(y));
    fflush(stdout);
}
static void pointer_button(void *d, struct wl_pointer *p, uint32_t s, uint32_t t, uint32_t b, uint32_t v) {
    (void)d;
    (void)p;
    (void)s;
    (void)t;
    (void)b;
    (void)v;
}
static void pointer_axis(void *d, struct wl_pointer *p, uint32_t t, uint32_t a, wl_fixed_t v) {
    (void)d;
    (void)p;
    (void)t;
    (void)a;
    (void)v;
}
static const struct wl_pointer_listener pointer_listener = {.enter = pointer_enter,
                                                            .leave = pointer_leave,
                                                            .motion = pointer_motion,
                                                            .button = pointer_button,
                                                            .axis = pointer_axis};

static void pointer_command(char c, struct wl_pointer *pointer,
                            struct zwp_pointer_constraints_v1 *constraints, struct wl_surface *surface) {
    if (c == 'l') {
        locked_pointer = zwp_pointer_constraints_v1_lock_pointer(
            constraints, surface, pointer, NULL, ZWP_POINTER_CONSTRAINTS_V1_LIFETIME_PERSISTENT);
        zwp_locked_pointer_v1_add_listener(locked_pointer, &lock_listener, NULL);
        wl_surface_commit(surface);
    }
    if (c == 'c') {
        confined_pointer = zwp_pointer_constraints_v1_confine_pointer(
            constraints, surface, pointer, NULL, ZWP_POINTER_CONSTRAINTS_V1_LIFETIME_PERSISTENT);
        zwp_confined_pointer_v1_add_listener(confined_pointer, &confine_listener, NULL);
        wl_surface_commit(surface);
    }
    if (c == 'u') {
        if (locked_pointer) {
            zwp_locked_pointer_v1_destroy(locked_pointer);
            locked_pointer = NULL;
        }
        if (confined_pointer) {
            zwp_confined_pointer_v1_destroy(confined_pointer);
            confined_pointer = NULL;
        }
        wl_surface_commit(surface);
    }
}
