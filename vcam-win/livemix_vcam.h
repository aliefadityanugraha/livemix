#pragma once

#include <stdint.h>

// Shared memory contract matching app/src/vcam.rs
#define LIVEMIX_VCAM_MAP_NAME   L"Local\\LiveMixVirtualCamV1"
#define LIVEMIX_VCAM_CLSID_STR  L"{E5B8A1F2-4D9C-4A31-9B7E-1C2D3E4F5A6B}"
#define LIVEMIX_VCAM_FRIENDLY   L"LiveMix Virtual Camera"
#define LIVEMIX_VCAM_MAGIC      0x4C4D5643u // "LMVC"
#define LIVEMIX_VCAM_VERSION    1u
#define LIVEMIX_VCAM_MAX_W      1920u
#define LIVEMIX_VCAM_MAX_H      1080u
#define LIVEMIX_VCAM_MAX_FRAME  ((size_t)LIVEMIX_VCAM_MAX_W * (size_t)LIVEMIX_VCAM_MAX_H * 3u / 2u)
#define LIVEMIX_VCAM_SLOTS      2u
#define LIVEMIX_VCAM_HDR_BYTES  64u
#define LIVEMIX_VCAM_MAP_SIZE   (LIVEMIX_VCAM_HDR_BYTES + LIVEMIX_VCAM_MAX_FRAME * LIVEMIX_VCAM_SLOTS)

// {E5B8A1F2-4D9C-4A31-9B7E-1C2D3E4F5A6B}
static const GUID CLSID_LiveMixVirtualCam = {
    0xe5b8a1f2, 0x4d9c, 0x4a31, { 0x9b, 0x7e, 0x1c, 0x2d, 0x3e, 0x4f, 0x5a, 0x6b }
};

#pragma pack(push, 1)
typedef struct LiveMixVcamHeader {
    uint32_t magic;
    uint32_t version;
    uint32_t width;
    uint32_t height;
    uint32_t fps_num;
    uint32_t fps_den;
    uint32_t stride_y;
    uint32_t active_slot;
    uint64_t seq;
    uint64_t timestamp_100ns;
    uint8_t  reserved[16];
} LiveMixVcamHeader;
#pragma pack(pop)

static_assert(sizeof(LiveMixVcamHeader) == LIVEMIX_VCAM_HDR_BYTES, "VcamHeader must be 64 bytes");
