/* Disposable protocol client for isolated compositor regression tests. */
#define _GNU_SOURCE
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wayland-client.h>
#include "fixture_xdg.h"
#include "constraint_pointer.h"
static struct wl_display *display;
static struct wl_compositor *compositor;
static struct wl_shm *shm;
static struct wl_seat *seat;
struct seat_entry {
    struct wl_seat *seat;
    uint32_t capabilities;
};
static struct seat_entry seats[16];
static int seat_count;
static void capabilities(void *d, struct wl_seat *s, uint32_t c) {
    (void)s;
    ((struct seat_entry *)d)->capabilities = c;
}
static const struct wl_seat_listener seat_listener = {.capabilities = capabilities};
static struct xdg_wm_base *wm;
static struct zwp_pointer_constraints_v1 *constraints;
static struct wl_surface *surface;
static struct wl_buffer *buffer;

static void global(void *d, struct wl_registry *r, uint32_t n, const char *i, uint32_t v) {
    (void)d;
    (void)v;
    if (!strcmp(i, "wl_compositor")) compositor = wl_registry_bind(r, n, &wl_compositor_interface, 4);
    if (!strcmp(i, "wl_shm")) shm = wl_registry_bind(r, n, &wl_shm_interface, 1);
    if (!strcmp(i, "wl_seat") && seat_count < 16) {
        struct seat_entry *entry = &seats[seat_count++];
        entry->seat = wl_registry_bind(r, n, &wl_seat_interface, 1);
        wl_seat_add_listener(entry->seat, &seat_listener, entry);
    }
    if (!strcmp(i, "xdg_wm_base")) {
        wm = wl_registry_bind(r, n, &xdg_wm_base_interface, 1);
        xdg_wm_base_add_listener(wm, &wm_listener, NULL);
    }
    if (!strcmp(i, "zwp_pointer_constraints_v1"))
        constraints = wl_registry_bind(r, n, &zwp_pointer_constraints_v1_interface, 1);
}
static const struct wl_registry_listener registry_listener = {global, removed};

static void configured(void *d, struct xdg_surface *s, uint32_t serial) {
    struct wl_surface *target = d ? d : surface;
    xdg_surface_ack_configure(s, serial);
    wl_surface_attach(target, buffer, 0, 0);
    wl_surface_damage(target, 0, 0, 400, 300);
    wl_surface_commit(target);
    puts("mapped");
    fflush(stdout);
}
static const struct xdg_surface_listener surface_listener = {configured};

static void dialog_command(char c, struct xdg_toplevel *top) {
    static struct wl_surface *dialog = NULL;
    static struct xdg_surface *dialog_xdg = NULL;
    static struct xdg_toplevel *dialog_top = NULL;
    if ((c == 't' || c == 'f') && top && !dialog) {
        dialog = wl_compositor_create_surface(compositor);
        dialog_xdg = xdg_wm_base_get_xdg_surface(wm, dialog);
        xdg_surface_add_listener(dialog_xdg, &surface_listener, dialog);
        dialog_top = xdg_surface_get_toplevel(dialog_xdg);
        xdg_toplevel_add_listener(dialog_top, &top_listener, NULL);
        xdg_toplevel_set_parent(dialog_top, top);
        xdg_toplevel_set_app_id(dialog_top, "constraint-dialog");
        xdg_toplevel_set_title(dialog_top, "Transient fixture");
        if (c == 't') {
            xdg_toplevel_set_min_size(dialog_top, 200, 150);
            xdg_toplevel_set_max_size(dialog_top, 200, 150);
        }
        xdg_surface_set_window_geometry(dialog_xdg, 0, 0, 200, 150);
        wl_surface_commit(dialog);
    }
    if (c == 'd' && dialog) {
        xdg_toplevel_destroy(dialog_top);
        xdg_surface_destroy(dialog_xdg);
        wl_surface_destroy(dialog);
        dialog = NULL;
        puts("dialog-closed");
        fflush(stdout);
    }
    if (c == 'n' && dialog) {
        xdg_toplevel_set_parent(dialog_top, NULL);
        wl_surface_commit(dialog);
        puts("dialog-independent");
        fflush(stdout);
    }
}

static void run_commands(struct wl_pointer *pointer, struct xdg_surface *xdg, struct xdg_toplevel *top) {
    struct pollfd fds[2] = {{wl_display_get_fd(display), POLLIN, 0}, {STDIN_FILENO, POLLIN, 0}};
    for (;;) {
        wl_display_dispatch_pending(display);
        wl_display_flush(display);
        if (poll(fds, 2, -1) < 0) break;
        if (fds[0].revents & POLLIN)
            if (wl_display_dispatch(display) < 0) break;
        if (fds[1].revents & (POLLIN | POLLHUP)) {
            char c;
            if (read(STDIN_FILENO, &c, 1) != 1) break;

            pointer_command(c, pointer, constraints, surface);
            dialog_command(c, top);
            if (c == 'p' && top) {
                xdg_toplevel_destroy(top);
                top = NULL;
                xdg_surface_destroy(xdg);
                wl_surface_destroy(surface);
                surface = NULL;
                puts("parent-closed");
                fflush(stdout);
            }
            if (c == 'q') break;
        }
    }
}

static struct xdg_toplevel *create_window(struct xdg_surface **out, int argc, char **argv) {
    surface = wl_compositor_create_surface(compositor);
    struct xdg_surface *xdg = xdg_wm_base_get_xdg_surface(wm, surface);
    xdg_surface_add_listener(xdg, &surface_listener, NULL);
    struct xdg_toplevel *top = xdg_surface_get_toplevel(xdg);
    xdg_toplevel_add_listener(top, &top_listener, NULL);
    xdg_toplevel_set_app_id(top, "constraint-test");
    xdg_toplevel_set_title(top, "Constraint fixture");
    if (argc > 1 && !strcmp(argv[1], "fixed")) {
        xdg_toplevel_set_min_size(top, 400, 300);
        xdg_toplevel_set_max_size(top, 400, 300);
    }
    if (argc > 1 && !strcmp(argv[1], "bounded")) {
        xdg_toplevel_set_min_size(top, 200, 100);
        xdg_toplevel_set_max_size(top, 500, 1000);
    }
    wl_surface_commit(surface);
    wl_display_roundtrip(display);

    *out = xdg;
    return top;
}

int main(int argc, char **argv) {
    display = wl_display_connect(NULL);
    if (!display) return 1;
    struct wl_registry *registry = wl_display_get_registry(display);
    wl_registry_add_listener(registry, &registry_listener, NULL);
    wl_display_roundtrip(display);
    if (!compositor || !shm || !seat_count || !wm || !constraints) return 2;
    wl_display_roundtrip(display);
    for (int i = 0; i < seat_count; i++)
        if (seats[i].capabilities & WL_SEAT_CAPABILITY_POINTER) {
            seat = seats[i].seat;
            break;
        }
    if (!seat) {
        fputs("no pointer capability\n", stderr);
        return 5;
    }
    struct wl_pointer *pointer = wl_seat_get_pointer(seat);
    wl_pointer_add_listener(pointer, &pointer_listener, NULL);
    int fd = memfd_create("lumen-constraint-fixture", MFD_CLOEXEC);
    if (fd < 0 || ftruncate(fd, 400 * 300 * 4)) return 3;
    void *pixels = mmap(NULL, 400 * 300 * 4, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    if (pixels == MAP_FAILED) return 4;
    for (int i = 0; i < 400 * 300; i++)
        ((uint32_t *)pixels)[i] = 0xff303840;
    struct wl_shm_pool *pool = wl_shm_create_pool(shm, fd, 400 * 300 * 4);
    buffer = wl_shm_pool_create_buffer(pool, 0, 400, 300, 400 * 4, WL_SHM_FORMAT_XRGB8888);
    wl_shm_pool_destroy(pool);
    close(fd);

    struct xdg_surface *xdg;
    struct xdg_toplevel *top = create_window(&xdg, argc, argv);
    run_commands(pointer, xdg, top);
    wl_display_disconnect(display);
    munmap(pixels, 400 * 300 * 4);
    return 0;
}
