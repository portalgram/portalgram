#pragma once
#include <stdint.h>
#include <stddef.h>
#ifdef _WIN32
#define PG_MEDIA_API __declspec(dllexport)
#else
#define PG_MEDIA_API __attribute__((visibility("default")))
#endif

typedef int (*PgRead)(void *, uint8_t *, int);
typedef int64_t (*PgSeek)(void *, int64_t, int);
typedef struct PgMedia PgMedia;

typedef struct PgMediaInfo {
    uint32_t width;
    uint32_t height;
    int64_t duration_us;
    uint32_t audio;
    int32_t rotation;
} PgMediaInfo;

typedef struct PgMediaFrame {
    uint32_t kind;
    uint32_t width;
    uint32_t height;
    uint32_t length;
    int64_t timestamp_us;
    int64_t duration_us;
    const uint8_t *data;
} PgMediaFrame;

PG_MEDIA_API PgMedia *pg_media_open(void *input, PgRead read, PgSeek seek, PgMediaInfo *info, char *error, size_t capacity);
PG_MEDIA_API uint32_t pg_media_version(void);
PG_MEDIA_API int pg_media_next(PgMedia *, PgMediaFrame *);
PG_MEDIA_API int pg_media_seek(PgMedia *, int64_t timestamp_us);
PG_MEDIA_API void pg_media_close(PgMedia *);
PG_MEDIA_API void pg_media_error(PgMedia *, char *, size_t);
