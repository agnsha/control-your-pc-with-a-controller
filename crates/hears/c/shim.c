/* The few things the app asks of whisper.cpp. Its large structs stay here,
 * so no bindings have to be generated. */
#include <stdbool.h>
#include <string.h>

#include "whisper.h"

static void quiet(enum ggml_log_level level, const char *text, void *data) {
    (void)level, (void)text, (void)data;
}

static bool stop_asked(void *flag) {
    return *(const volatile unsigned char *)flag != 0;
}

static bool go_on(struct whisper_context *context, struct whisper_state *state, void *flag) {
    (void)context, (void)state;
    return !stop_asked(flag);
}

void *hears_load(const char *path) {
    struct whisper_context_params params = whisper_context_default_params();
    params.use_gpu = false;
    whisper_log_set(quiet, NULL);
    return whisper_init_from_file_with_params(path, params);
}

/* 16 kHz mono in, UTF-8 out. Returns the number of bytes, or -1.
 * audio_ctx is how much of the model's 30 seconds is used, 0 for all.
 * hint holds words that are likely to be said, or is empty. */
int hears_run(void *context, const float *samples, int count, int threads,
              int audio_ctx, const char *hint, void *stop, char *out, int room) {
    struct whisper_full_params params = whisper_full_default_params(WHISPER_SAMPLING_GREEDY);
    int used = 0;
    params.n_threads = threads;
    params.language = "auto";
    params.initial_prompt = hint[0] ? hint : NULL;
    params.no_context = true;
    params.no_timestamps = true;
    params.print_progress = false;
    params.print_realtime = false;
    params.print_timestamps = false;
    params.suppress_nst = true;
    params.audio_ctx = audio_ctx;
    /* whisper.cpp asks the first before each long step, the second inside
     * the short ones. */
    params.encoder_begin_callback = go_on;
    params.encoder_begin_callback_user_data = stop;
    params.abort_callback = stop_asked;
    params.abort_callback_user_data = stop;
    if (whisper_full(context, params, samples, count) != 0) {
        return -1;
    }
    for (int i = 0; i < whisper_full_n_segments(context); i++) {
        const char *text = whisper_full_get_segment_text(context, i);
        int length = (int)strlen(text);
        if (length > room - used) {
            break;
        }
        memcpy(out + used, text, (size_t)length);
        used += length;
    }
    return used;
}

void hears_free(void *context) {
    whisper_free(context);
}
