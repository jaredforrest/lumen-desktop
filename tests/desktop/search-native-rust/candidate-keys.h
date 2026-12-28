#pragma once
static void keymap(void *d, struct zwp_input_method_keyboard_grab_v2 *g,
                   uint32_t f, int32_t fd, uint32_t size) {
  (void)d;
  (void)g;
  (void)f;
  (void)size;
  close(fd);
}
static void key(void *d, struct zwp_input_method_keyboard_grab_v2 *g,
                uint32_t s, uint32_t time, uint32_t key, uint32_t state) {
  (void)d;
  (void)g;
  (void)s;
  (void)time;
  if (!state || !composing)
    return;
  if (key == 28) {
    zwp_input_method_v2_commit_string(method, "日本語");
    zwp_input_method_v2_set_preedit_string(method, "", 0, 0);
    zwp_input_method_v2_commit(method, serial);
    composing = 0;
    puts("candidate commit");
  } else if (key == 1) {
    zwp_input_method_v2_set_preedit_string(method, "", 0, 0);
    zwp_input_method_v2_commit(method, serial);
    composing = 0;
    puts("candidate cancel");
  } else if (key == 103 || key == 108 || key == 105 || key == 106)
    printf("candidate arrow %u\n", key);
  fflush(stdout);
}
static void modifiers(void *d, struct zwp_input_method_keyboard_grab_v2 *g,
                      uint32_t s, uint32_t a, uint32_t b, uint32_t c,
                      uint32_t e) {
  (void)d;
  (void)g;
  (void)s;
  (void)a;
  (void)b;
  (void)c;
  (void)e;
}
static void repeat(void *d, struct zwp_input_method_keyboard_grab_v2 *g,
                   int32_t r, int32_t delay) {
  (void)d;
  (void)g;
  (void)r;
  (void)delay;
}
static const struct zwp_input_method_keyboard_grab_v2_listener keys = {
    keymap, key, modifiers, repeat};
