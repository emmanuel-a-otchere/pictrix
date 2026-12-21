#include "lensfun_shim.h"

#include <string.h>

#if defined(__has_include)
#if __has_include(<lensfun/lensfun.h>)
#include <lensfun/lensfun.h>
#else
#include <lensfun.h>
#endif
#else
#include <lensfun/lensfun.h>
#endif

#define PICTRIX_LENSFUN_INVALID_ARGUMENT 1
#define PICTRIX_LENSFUN_LOAD_FAILED 2

#if LF_VERSION_MAJOR == 0 && LF_VERSION_MINOR == 3 && LF_VERSION_MICRO >= 99
#define PICTRIX_LENSFUN_MODERN_API 1
#else
#define PICTRIX_LENSFUN_MODERN_API 0
#endif

static void copy_string(char *destination, size_t capacity, const char *source) {
  size_t index = 0;
  if (capacity == 0) {
    return;
  }
  if (source != NULL) {
    while (index + 1 < capacity && source[index] != '\0') {
      destination[index] = source[index];
      ++index;
    }
  }
  destination[index] = '\0';
}

static lfDatabase *create_database(void) {
#if PICTRIX_LENSFUN_MODERN_API
  return lf_db_create();
#else
  return lf_db_new();
#endif
}

static const lfLens **find_lenses(const lfDatabase *database,
                                  const lfCamera *camera, const char *maker,
                                  const char *model, int flags) {
#if PICTRIX_LENSFUN_MODERN_API
  return lf_db_find_lenses(database, camera, maker, model, flags);
#else
  return lf_db_find_lenses_hd(database, camera, maker, model, flags);
#endif
}

static const lfCamera *find_camera(const lfDatabase *database,
                                   const char *maker, const char *model) {
  const lfCamera **list;
  const lfCamera *found = NULL;
  if (model == NULL || model[0] == '\0') {
    return NULL;
  }
  list = lf_db_find_cameras(database, maker, model);
  if (list != NULL) {
    found = list[0];
    lf_free(list);
  }
  if (found != NULL) {
    return found;
  }
  list = lf_db_find_cameras_ext(
      database, maker, model, LF_SEARCH_LOOSE | LF_SEARCH_SORT_AND_UNIQUIFY);
  if (list != NULL) {
    found = list[0];
    lf_free(list);
  }
  return found;
}

static void copy_camera(PictrixLensfunCamera *output, const lfCamera *camera) {
  memset(output, 0, sizeof(*output));
  copy_string(output->maker, sizeof(output->maker), camera->Maker);
  copy_string(output->model, sizeof(output->model), camera->Model);
  copy_string(output->mount, sizeof(output->mount), camera->Mount);
  output->crop_factor = camera->CropFactor;
  output->score = camera->Score;
}

static void copy_profile(PictrixLensfunProfile *output, const lfLens *lens) {
  memset(output, 0, sizeof(*output));
  copy_string(output->maker, sizeof(output->maker), lens->Maker);
  copy_string(output->model, sizeof(output->model), lens->Model);
  if (lens->Mounts != NULL) {
    copy_string(output->mount, sizeof(output->mount), lens->Mounts[0]);
  }
  output->crop_factor = lens->CropFactor;
  output->min_focal = lens->MinFocal;
  output->max_focal = lens->MaxFocal;
  output->min_aperture = lens->MinAperture;
  output->max_aperture = lens->MaxAperture;
  output->score = lens->Score;
}

size_t pictrix_lensfun_match_size(void) { return sizeof(PictrixLensfunMatch); }

size_t pictrix_lensfun_profile_size(void) {
  return sizeof(PictrixLensfunProfile);
}

void *pictrix_lensfun_create(void) { return create_database(); }

void pictrix_lensfun_destroy(void *context) {
  if (context != NULL) {
    lf_db_destroy((lfDatabase *)context);
  }
}

int pictrix_lensfun_load_default(void *context) {
  if (context == NULL) {
    return PICTRIX_LENSFUN_INVALID_ARGUMENT;
  }
  return lf_db_load((lfDatabase *)context) == LF_NO_ERROR
             ? 0
             : PICTRIX_LENSFUN_LOAD_FAILED;
}

int pictrix_lensfun_load(void *context, const char *path, int directory) {
  if (context == NULL || path == NULL) {
    return PICTRIX_LENSFUN_INVALID_ARGUMENT;
  }
#if PICTRIX_LENSFUN_MODERN_API
  (void)directory;
  return lf_db_load_path((lfDatabase *)context, path) == LF_NO_ERROR
             ? 0
             : PICTRIX_LENSFUN_LOAD_FAILED;
#else
  if (directory) {
    return lf_db_load_directory((lfDatabase *)context, path)
               ? 0
               : PICTRIX_LENSFUN_LOAD_FAILED;
  }
  return lf_db_load_file((lfDatabase *)context, path) == LF_NO_ERROR
             ? 0
             : PICTRIX_LENSFUN_LOAD_FAILED;
#endif
}

int pictrix_lensfun_match(
    void *context, const char *camera_maker, const char *camera_model,
    const char *lens_maker, const char *lens_model,
    PictrixLensfunMatch *match, PictrixLensfunProfile *profiles,
    size_t capacity) {
  lfDatabase *database = (lfDatabase *)context;
  const lfCamera *camera;
  const lfLens **list = NULL;
  size_t total = 0;
  size_t count;
  size_t index;
  int compatible = 0;

  if (database == NULL || camera_maker == NULL || camera_model == NULL ||
      lens_model == NULL || match == NULL || (capacity != 0 && profiles == NULL)) {
    return PICTRIX_LENSFUN_INVALID_ARGUMENT;
  }
  memset(match, 0, sizeof(*match));
  camera = find_camera(database, camera_maker, camera_model);
  if (camera != NULL) {
    match->camera_found = 1;
    copy_camera(&match->camera, camera);
    list = find_lenses(database, camera, lens_maker, lens_model,
                       LF_SEARCH_LOOSE | LF_SEARCH_SORT_AND_UNIQUIFY);
    if (list != NULL && list[0] != NULL) {
      compatible = 1;
    } else {
      if (list != NULL) {
        lf_free(list);
      }
      list = NULL;
    }
  }
  if (list == NULL) {
    list = find_lenses(database, NULL, lens_maker, lens_model,
                       LF_SEARCH_LOOSE | LF_SEARCH_SORT_AND_UNIQUIFY);
  }
  if (list != NULL) {
    while (list[total] != NULL) {
      ++total;
    }
    count = total < capacity ? total : capacity;
    for (index = 0; index < count; ++index) {
      copy_profile(&profiles[index], list[index]);
    }
    match->profile_count = (uint32_t)count;
    match->total_count =
        total > UINT32_MAX ? UINT32_MAX : (uint32_t)total;
    match->truncated = total > count;
    match->compatible = compatible;
    lf_free(list);
  }
  return 0;
}
