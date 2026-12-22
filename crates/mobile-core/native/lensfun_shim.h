#ifndef PICTRIX_LENSFUN_SHIM_H
#define PICTRIX_LENSFUN_SHIM_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define PICTRIX_LENSFUN_TEXT_CAPACITY 128
#define PICTRIX_LENSFUN_MOUNT_CAPACITY 64

typedef struct {
  char maker[PICTRIX_LENSFUN_TEXT_CAPACITY];
  char model[PICTRIX_LENSFUN_TEXT_CAPACITY];
  char mount[PICTRIX_LENSFUN_MOUNT_CAPACITY];
  float crop_factor;
  int32_t score;
} PictrixLensfunCamera;

typedef struct {
  char maker[PICTRIX_LENSFUN_TEXT_CAPACITY];
  char model[PICTRIX_LENSFUN_TEXT_CAPACITY];
  char mount[PICTRIX_LENSFUN_MOUNT_CAPACITY];
  float crop_factor;
  float min_focal;
  float max_focal;
  float min_aperture;
  float max_aperture;
  int32_t score;
} PictrixLensfunProfile;

typedef struct {
  uint32_t camera_found;
  PictrixLensfunCamera camera;
  uint32_t compatible;
  uint32_t truncated;
  uint32_t profile_count;
  uint32_t total_count;
} PictrixLensfunMatch;

size_t pictrix_lensfun_match_size(void);
size_t pictrix_lensfun_profile_size(void);
void *pictrix_lensfun_create(void);
void pictrix_lensfun_destroy(void *context);
int pictrix_lensfun_load_default(void *context);
int pictrix_lensfun_load(void *context, const char *path, int directory);
int pictrix_lensfun_match(
    void *context, const char *camera_maker, const char *camera_model,
    const char *lens_maker, const char *lens_model,
    PictrixLensfunMatch *match, PictrixLensfunProfile *profiles,
    size_t capacity);

#ifdef __cplusplus
}
#endif

#endif
