#pragma once
/* Window identities and keyboard focus observed by the relationship fixture. */
#include <stdio.h>
#include <unistd.h>
#include <wayland-client.h>
#include "xdg-dialog-v1-client-protocol.h"

static struct wl_keyboard *keyboard;
struct window {
    struct wl_surface *surface;
    struct xdg_surface *xdg;
    struct xdg_toplevel *top;
    struct xdg_dialog_v1 *dialog;
    int id;
};
static struct window windows[4];
static int key_window = -1;
static void keymap(void *d, struct wl_keyboard *k, uint32_t f, int32_t fd, uint32_t size) {
    (void)d;
    (void)k;
    (void)f;
    (void)size;
    close(fd);
}
static void enter(void *d, struct wl_keyboard *k, uint32_t serial, struct wl_surface *s,
                  struct wl_array *keys) {
    (void)d;
    (void)k;
    (void)serial;
    (void)keys;
    key_window = -1;
    for (int i = 0; i < 4; i++)
        if (windows[i].surface == s) key_window = i;
    printf("enter %d\n", key_window);
    fflush(stdout);
}
static void leave(void *d, struct wl_keyboard *k, uint32_t serial, struct wl_surface *s) {
    (void)d;
    (void)k;
    (void)serial;
    (void)s;
    key_window = -1;
}
static void key(void *d, struct wl_keyboard *k, uint32_t serial, uint32_t time, uint32_t code,
                uint32_t state) {
    (void)d;
    (void)k;
    (void)serial;
    (void)time;
    printf("key %d %u %u\n", key_window, code, state);
    fflush(stdout);
}
static void modifiers(void *d, struct wl_keyboard *k, uint32_t serial, uint32_t a, uint32_t b, uint32_t c,
                      uint32_t group) {
    (void)d;
    (void)k;
    (void)serial;
    (void)a;
    (void)b;
    (void)c;
    (void)group;
}
static void repeat(void *d, struct wl_keyboard *k, int32_t rate, int32_t delay) {
    (void)d;
    (void)k;
    (void)rate;
    (void)delay;
}
static const struct wl_keyboard_listener keyboard_listener = {keymap, enter, leave, key, modifiers, repeat};
static void capabilities(void *d, struct wl_seat *s, uint32_t caps) {
    (void)d;
    if ((caps & WL_SEAT_CAPABILITY_KEYBOARD) && !keyboard) {
        keyboard = wl_seat_get_keyboard(s);
        wl_keyboard_add_listener(keyboard, &keyboard_listener, NULL);
    }
}
static void seat_name(void *d, struct wl_seat *s, const char *n) {
    (void)d;
    (void)s;
    (void)n;
}
static const struct wl_seat_listener seat_listener = {capabilities, seat_name};
