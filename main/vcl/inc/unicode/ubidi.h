#ifndef INCLUDED_UNICODE_UBIDI_H
#define INCLUDED_UNICODE_UBIDI_H

#include <stdint.h>

#ifndef U_CAPI
#define U_CAPI extern "C"
#endif

typedef int UErrorCode;
#define U_ZERO_ERROR 0

typedef uint8_t UBiDiLevel;
#define UBIDI_DEFAULT_LTR 0xfe
#define UBIDI_DEFAULT_RTL 0xff

typedef int UBiDiDirection;
enum {
    UBIDI_LTR = 0,
    UBIDI_RTL = 1,
    UBIDI_MIXED = 2,
    UBIDI_NEUTRAL = 3
};

typedef uint16_t UChar;

struct UBiDi;

U_CAPI UBiDi* ubidi_openSized(int32_t maxLength, int32_t maxRunCount, UErrorCode *pErrorCode);
U_CAPI void ubidi_setPara(UBiDi *pBiDi, const UChar *text, int32_t length, UBiDiLevel paraLevel, UBiDiLevel *embeddingLevels, UErrorCode *pErrorCode);
U_CAPI void ubidi_setLine(const UBiDi *pParaBiDi, int32_t start, int32_t limit, UBiDi *pLineBiDi, UErrorCode *pErrorCode);
U_CAPI int32_t ubidi_countRuns(UBiDi *pBiDi, UErrorCode *pErrorCode);
U_CAPI UBiDiDirection ubidi_getVisualRun(UBiDi *pBiDi, int32_t runIndex, int32_t *pLogicalStart, int32_t *pLength);
U_CAPI void ubidi_close(UBiDi *pBiDi);

#endif
