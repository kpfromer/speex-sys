/* Stub replacing the autotools-generated header. Speex uses these
   typedefs for its public int sizes. We source them from <stdint.h>,
   which is available in both hosted and freestanding no_std targets. */
#ifndef SPEEXDSP_CONFIG_TYPES_H
#define SPEEXDSP_CONFIG_TYPES_H

#include <stdint.h>

typedef int16_t  spx_int16_t;
typedef uint16_t spx_uint16_t;
typedef int32_t  spx_int32_t;
typedef uint32_t spx_uint32_t;
typedef int64_t  spx_int64_t;
typedef uint64_t spx_uint64_t;

#endif
