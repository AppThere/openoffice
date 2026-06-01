#ifndef INCLUDED_UNICODE_UCHAR_H
#define INCLUDED_UNICODE_UCHAR_H

#include <stdint.h>

#ifndef U_CAPI
#define U_CAPI extern "C"
#endif

typedef int32_t UChar32;

U_CAPI UChar32 u_charMirror(UChar32 c);

#endif
