#ifndef PICTRIX_LIBRAW_SHIM_H
#define PICTRIX_LIBRAW_SHIM_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define PICTRIX_LIBRAW_CFA_CAPACITY 36
#define PICTRIX_LIBRAW_TEXT_CAPACITY 128

typedef struct {
  uint32_t raw_width;
  uint32_t raw_height;
  uint32_t width;
  uint32_t height;
  uint32_t left_margin;
  uint32_t top_margin;
  uint32_t raw_pitch;
  int32_t flip;
  double pixel_aspect;
  uint32_t filters;
  int32_t colors;
  uint32_t cfa_period;
  uint8_t cfa_channels[PICTRIX_LIBRAW_CFA_CAPACITY];
  char cdesc[4];
  char make[PICTRIX_LIBRAW_TEXT_CAPACITY];
  char model[PICTRIX_LIBRAW_TEXT_CAPACITY];
  char lens_make[PICTRIX_LIBRAW_TEXT_CAPACITY];
  char lens_model[PICTRIX_LIBRAW_TEXT_CAPACITY];
  float iso_speed;
  float shutter;
  float aperture;
  float focal_len;
  int64_t timestamp;
  float gps_latitude[3];
  float gps_longitude[3];
  char gps_latitude_ref;
  char gps_longitude_ref;
  char gps_parsed;
  uint32_t black;
  uint32_t cblack[4];
  uint32_t patterned_black;
  uint32_t maximum;
  int64_t linear_max[4];
  float cam_mul[4];
  float pre_mul[4];
  float cam_xyz[4][3];
  uint16_t dng_illuminant[2];
  float dng_colormatrix[2][4][3];
  uint32_t raw_bps;
} PictrixLibRawHeader;

size_t pictrix_libraw_header_size(void);
void *pictrix_libraw_init(void);
void pictrix_libraw_close(void *context);
int pictrix_libraw_open(void *context, const char *path);
#ifdef _WIN32
int pictrix_libraw_open_wide(void *context, const uint16_t *path);
#endif
int pictrix_libraw_read_header(void *context, PictrixLibRawHeader *header);
int pictrix_libraw_unpack(void *context);
int pictrix_libraw_copy_samples(void *context, uint16_t *destination,
                                size_t capacity, size_t row_samples);
const char *pictrix_libraw_error_message(int code);

#ifdef __cplusplus
}
#endif

#endif
