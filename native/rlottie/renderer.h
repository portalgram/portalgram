#pragma once
#include <cstddef>
#include <cstdint>

#ifdef _WIN32
#ifdef PortalLottie_EXPORTS
#define PG_LOTTIE_API __declspec(dllexport)
#else
#define PG_LOTTIE_API __declspec(dllimport)
#endif
#else
#define PG_LOTTIE_API
#endif

struct PgLottieColor {std::uint32_t from;std::uint32_t to;};
extern "C" {
PG_LOTTIE_API void *pg_lottie_new(const char *json,std::size_t length,const PgLottieColor *colors,std::size_t count,int modifier);
PG_LOTTIE_API void pg_lottie_drop(void *animation);
PG_LOTTIE_API int pg_lottie_info(void *animation,std::size_t *width,std::size_t *height,double *rate,std::size_t *frames);
PG_LOTTIE_API int pg_lottie_render(void *animation,std::size_t frame,std::uint32_t *pixels,std::size_t width,std::size_t height,std::size_t stride);
}
