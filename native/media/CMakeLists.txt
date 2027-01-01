cmake_minimum_required(VERSION 3.16)
project(PortalMedia LANGUAGES C)
set(PORTALGRAM_LIBRARIES "" CACHE PATH "Prepared official media dependencies")
if(NOT EXISTS "${PORTALGRAM_LIBRARIES}/ffmpeg/libavformat/avformat.h")
    message(FATAL_ERROR "Set PORTALGRAM_LIBRARIES to the prepared dependency root")
endif()
add_library(PortalMedia SHARED decoder.c)
add_executable(portal_media_fixture EXCLUDE_FROM_ALL fixture.c)
target_include_directories(portal_media_fixture PRIVATE "${PORTALGRAM_LIBRARIES}/ffmpeg")
target_include_directories(PortalMedia PRIVATE "${PORTALGRAM_LIBRARIES}/ffmpeg")
target_compile_features(PortalMedia PRIVATE c_std_11)
foreach(library avformat avcodec avutil swscale swresample)
    target_link_libraries(PortalMedia PRIVATE "${PORTALGRAM_LIBRARIES}/ffmpeg/lib${library}/${library}.lib")
    target_link_libraries(portal_media_fixture PRIVATE "${PORTALGRAM_LIBRARIES}/ffmpeg/lib${library}/${library}.lib")
endforeach()
target_link_libraries(PortalMedia PRIVATE
    "${PORTALGRAM_LIBRARIES}/local/lib/openh264.lib"
    "${PORTALGRAM_LIBRARIES}/local/lib/opus.lib"
    "${PORTALGRAM_LIBRARIES}/local/lib/dav1d.lib"
    "${PORTALGRAM_LIBRARIES}/libvpx/x64/Release/vpxmt.lib"
    bcrypt ole32 ws2_32 secur32 user32 mfplat mfuuid strmiids)
target_link_libraries(portal_media_fixture PRIVATE
    "${PORTALGRAM_LIBRARIES}/local/lib/openh264.lib"
    "${PORTALGRAM_LIBRARIES}/local/lib/opus.lib"
    "${PORTALGRAM_LIBRARIES}/local/lib/dav1d.lib"
    "${PORTALGRAM_LIBRARIES}/libvpx/x64/Release/vpxmt.lib"
    bcrypt ole32 ws2_32 secur32 user32 mfplat mfuuid strmiids)
