#include "libraw_shim.h"

#include <string.h>

#if defined(__has_include)
#if __has_include(<libraw/libraw.h>)
#include <libraw/libraw.h>
#else
#include <libraw.h>
#endif
#else
#include <libraw/libraw.h>
#endif

#define PICTRIX_SHIM_INVALID_ARGUMENT 1
#define PICTRIX_SHIM_INVALID_BUFFER 2
#define PICTRIX_SHIM_UNSUPPORTED_CFA 3

static void copy_text(char *destination, size_t destination_size,
                      const char *source, size_t source_size) {
  size_t length = 0;
  if (destination_size == 0) {
    return;
  }
  if (source != NULL) {
    while (length < source_size && source[length] != '\0') {
      ++length;
    }
  }
  if (length >= destination_size) {
    length = destination_size - 1;
  }
  if (length > 0) {
    memcpy(destination, source, length);
  }
  destination[length] = '\0';
}

#define COPY_TEXT(field, source)                                               \
  copy_text(field, sizeof(field), source, sizeof(source))

size_t pictrix_libraw_header_size(void) { return sizeof(PictrixLibRawHeader); }

void *pictrix_libraw_init(void) { return libraw_init(0); }

void pictrix_libraw_close(void *context) {
  if (context != NULL) {
    libraw_close((libraw_data_t *)context);
  }
}

int pictrix_libraw_open(void *context, const char *path) {
  if (context == NULL || path == NULL) {
    return PICTRIX_SHIM_INVALID_ARGUMENT;
  }
  return libraw_open_file((libraw_data_t *)context, path);
}

#ifdef _WIN32
int pictrix_libraw_open_wide(void *context, const uint16_t *path) {
  if (context == NULL || path == NULL || sizeof(wchar_t) != sizeof(uint16_t)) {
    return PICTRIX_SHIM_INVALID_ARGUMENT;
  }
  return libraw_open_wfile((libraw_data_t *)context, (const wchar_t *)path);
}
#endif

int pictrix_libraw_read_header(void *context, PictrixLibRawHeader *header) {
  libraw_data_t *raw = (libraw_data_t *)context;
  libraw_image_sizes_t *sizes;
  libraw_iparams_t *iparams;
  libraw_colordata_t *color;
  libraw_imgother_t *other;
  uint32_t period;
  uint32_t y;
  uint32_t x;
  uint32_t rows;
  uint32_t columns;
  uint32_t pattern_values;
  uint32_t index;

  if (raw == NULL || header == NULL) {
    return PICTRIX_SHIM_INVALID_ARGUMENT;
  }
  memset(header, 0, sizeof(*header));
  sizes = &raw->rawdata.sizes;
  iparams = &raw->rawdata.iparams;
  color = &raw->rawdata.color;
  other = &raw->other;

  header->raw_width = sizes->raw_width;
  header->raw_height = sizes->raw_height;
  header->width = sizes->width;
  header->height = sizes->height;
  header->left_margin = sizes->left_margin;
  header->top_margin = sizes->top_margin;
  header->raw_pitch = sizes->raw_pitch;
  header->flip = sizes->flip;
  header->pixel_aspect = sizes->pixel_aspect;
  header->filters = iparams->filters;
  header->colors = iparams->colors;
  memcpy(header->cdesc, iparams->cdesc, sizeof(header->cdesc));
  COPY_TEXT(header->make, iparams->make);
  COPY_TEXT(header->model, iparams->model);
  COPY_TEXT(header->lens_make, raw->lens.LensMake);
  COPY_TEXT(header->lens_model, raw->lens.Lens);
  header->iso_speed = other->iso_speed;
  header->shutter = other->shutter;
  header->aperture = other->aperture;
  header->focal_len = other->focal_len;
  header->timestamp = (int64_t)other->timestamp;
  memcpy(header->gps_latitude, other->parsed_gps.latitude,
         sizeof(header->gps_latitude));
  memcpy(header->gps_longitude, other->parsed_gps.longitude,
         sizeof(header->gps_longitude));
  header->gps_latitude_ref = other->parsed_gps.latref;
  header->gps_longitude_ref = other->parsed_gps.longref;
  header->gps_parsed = other->parsed_gps.gpsparsed;
  header->black = color->black;
  memcpy(header->cblack, color->cblack, sizeof(header->cblack));
  header->maximum = color->maximum;
  for (index = 0; index < 4; ++index) {
    header->linear_max[index] = (int64_t)color->linear_max[index];
    header->cam_mul[index] = color->cam_mul[index];
    header->pre_mul[index] = color->pre_mul[index];
    memcpy(header->cam_xyz[index], color->cam_xyz[index],
           sizeof(header->cam_xyz[index]));
  }
  for (index = 0; index < 2; ++index) {
    header->dng_illuminant[index] = color->dng_color[index].illuminant;
    for (int row = 0; row < 4; ++row) {
      memcpy(header->dng_colormatrix[index][row],
             color->dng_color[index].colormatrix[row],
             sizeof(header->dng_colormatrix[index][row]));
    }
  }
  header->raw_bps = color->raw_bps;

  rows = color->cblack[4];
  columns = color->cblack[5];
  if (rows != 0 && columns != 0) {
    if (rows > 64 || columns > 64 || rows > (UINT32_MAX - 6) / columns) {
      return PICTRIX_SHIM_INVALID_BUFFER;
    }
    pattern_values = rows * columns;
    if (pattern_values > LIBRAW_CBLACK_SIZE - 6) {
      return PICTRIX_SHIM_INVALID_BUFFER;
    }
    for (index = 0; index < pattern_values; ++index) {
      if (color->cblack[index + 6] != 0) {
        header->patterned_black = 1;
        break;
      }
    }
  }

  if (iparams->filters == 9) {
    period = 6;
  } else if (iparams->filters >= 1000) {
    period = 2;
  } else if (iparams->filters == 0 && iparams->colors == 1) {
    period = 1;
  } else {
    period = 0;
  }
  header->cfa_period = period;
  if (period == 0) {
    return PICTRIX_SHIM_UNSUPPORTED_CFA;
  }
  for (y = 0; y < period; ++y) {
    for (x = 0; x < period; ++x) {
      int channel = libraw_COLOR(raw, (int)y, (int)x);
      if (channel < 0 || channel >= 4) {
        return PICTRIX_SHIM_UNSUPPORTED_CFA;
      }
      header->cfa_channels[y * period + x] = (uint8_t)channel;
    }
  }
  return LIBRAW_SUCCESS;
}

int pictrix_libraw_unpack(void *context) {
  if (context == NULL) {
    return PICTRIX_SHIM_INVALID_ARGUMENT;
  }
  return libraw_unpack((libraw_data_t *)context);
}

int pictrix_libraw_copy_samples(void *context, uint16_t *destination,
                                size_t capacity, size_t row_samples) {
  libraw_data_t *raw = (libraw_data_t *)context;
  libraw_rawdata_t *rawdata;
  size_t row_bytes;
  size_t pitch;
  size_t sample_count;
  size_t y;

  if (raw == NULL || destination == NULL) {
    return PICTRIX_SHIM_INVALID_ARGUMENT;
  }
  rawdata = &raw->rawdata;
  if (rawdata->raw_image == NULL || row_samples == 0 ||
      row_samples != rawdata->sizes.raw_width ||
      row_samples > SIZE_MAX / sizeof(uint16_t)) {
    return PICTRIX_SHIM_INVALID_BUFFER;
  }
  row_bytes = row_samples * sizeof(uint16_t);
  pitch = rawdata->sizes.raw_pitch == 0 ? row_bytes : rawdata->sizes.raw_pitch;
  if (pitch < row_bytes || pitch % sizeof(uint16_t) != 0 ||
      rawdata->sizes.raw_height > SIZE_MAX / row_samples ||
      (pitch != 0 && rawdata->sizes.raw_height > SIZE_MAX / pitch)) {
    return PICTRIX_SHIM_INVALID_BUFFER;
  }
  sample_count = row_samples * rawdata->sizes.raw_height;
  if (capacity < sample_count) {
    return PICTRIX_SHIM_INVALID_BUFFER;
  }
  for (y = 0; y < rawdata->sizes.raw_height; ++y) {
    const uint16_t *source =
        (const uint16_t *)((const unsigned char *)rawdata->raw_image + y * pitch);
    memcpy(destination + y * row_samples, source, row_bytes);
  }
  return LIBRAW_SUCCESS;
}

const char *pictrix_libraw_error_message(int code) {
  return libraw_strerror(code);
}
