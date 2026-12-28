// Private Wayland keyboard listener and GTK key repeat handling.
#pragma once

static void keymap_event(void *d, struct zwp_input_method_keyboard_grab_v2 *g,
                         uint32_t format, int32_t fd, uint32_t size) {
    if (format != WL_KEYBOARD_KEYMAP_FORMAT_XKB_V1) { close(fd); return; }
    char *map = mmap(NULL, size, PROT_READ, MAP_PRIVATE, fd, 0);
    close(fd);
    if (map == MAP_FAILED) return;
    struct xkb_keymap *next = xkb_keymap_new_from_string(context, map, XKB_KEYMAP_FORMAT_TEXT_V1, 0);
    munmap(map, size);
    if (!next) return;
    if (keys) xkb_state_unref(keys);
    if (keymap) xkb_keymap_unref(keymap);
    keymap = next;
    keys = xkb_state_new(keymap);
}
static GdkModifierType mods(void) {
    GdkModifierType m = 0;
    if (xkb_state_mod_name_is_active(keys, XKB_MOD_NAME_SHIFT, XKB_STATE_MODS_EFFECTIVE)) m |= GDK_SHIFT_MASK;
    if (xkb_state_mod_name_is_active(keys, XKB_MOD_NAME_CTRL, XKB_STATE_MODS_EFFECTIVE)) m |= GDK_CONTROL_MASK;
    if (xkb_state_mod_name_is_active(keys, XKB_MOD_NAME_ALT, XKB_STATE_MODS_EFFECTIVE)) m |= GDK_MOD1_MASK;
    if (xkb_state_mod_name_is_active(keys, XKB_MOD_NAME_LOGO, XKB_STATE_MODS_EFFECTIVE)) m |= GDK_SUPER_MASK;
    return m;
}
static void dispatch_key(uint32_t key, gboolean pressed, uint32_t time) {
    if (!window || !keys) return;
    GdkEvent *event = gdk_event_new(pressed ? GDK_KEY_PRESS : GDK_KEY_RELEASE);
    event->key.window = g_object_ref(gtk_widget_get_window(window));
    event->key.send_event = TRUE;
    event->key.time = time;
    event->key.state = mods();
    event->key.keyval = xkb_state_key_get_one_sym(keys, key + 8);
    event->key.hardware_keycode = key + 8;
    event->key.group = xkb_state_key_get_layout(keys, key + 8);
    char text[128];
    int n = xkb_state_key_get_utf8(keys, key + 8, text, sizeof(text));
    event->key.string = g_strndup(text, n > 0 ? MIN(n, 127) : 0);
    event->key.length = strlen(event->key.string);
    GdkDevice *device = gdk_seat_get_keyboard(gdk_display_get_default_seat(gdk_display_get_default()));
    gdk_event_set_device(event, device);
    gtk_widget_event(window, event);
    gdk_event_free(event);
}
static gboolean repeat(void *d) {
    if (!window) { repeat_timer = 0; return G_SOURCE_REMOVE; }
    dispatch_key(repeating_key, TRUE, GDK_CURRENT_TIME);
    return G_SOURCE_CONTINUE;
}
static gboolean begin_repeat(void *d) {
    repeat_timer = 0;
    if (!window) return G_SOURCE_REMOVE;
    dispatch_key(repeating_key, TRUE, GDK_CURRENT_TIME);
    if (window) repeat_timer = g_timeout_add(MAX(1, 1000 / repeat_rate), repeat, NULL);
    return G_SOURCE_REMOVE;
}
static void key_event(void *d, struct zwp_input_method_keyboard_grab_v2 *g,
                     uint32_t s, uint32_t time, uint32_t key, uint32_t state) {
    gboolean pressed = state == WL_KEYBOARD_KEY_STATE_PRESSED;
    if (pressed || key == repeating_key) stop_repeat();
    dispatch_key(key, pressed, time);
    if (pressed && window && keymap && repeat_rate > 0 && xkb_keymap_key_repeats(keymap, key + 8)) {
        repeating_key = key;
        repeat_timer = g_timeout_add(MAX(1, repeat_delay), begin_repeat, NULL);
    }
}
static void modifiers(void *d, struct zwp_input_method_keyboard_grab_v2 *g,
                      uint32_t s, uint32_t depressed, uint32_t latched, uint32_t locked, uint32_t group) {
    if (keys) xkb_state_update_mask(keys, depressed, latched, locked, 0, 0, group);
}
static void repeat_info(void *d, struct zwp_input_method_keyboard_grab_v2 *g, int32_t r, int32_t delay) {
    repeat_rate = r; repeat_delay = delay;
}
static const struct zwp_input_method_keyboard_grab_v2_listener grab_listener = {
    .keymap = keymap_event, .key = key_event, .modifiers = modifiers, .repeat_info = repeat_info
};
