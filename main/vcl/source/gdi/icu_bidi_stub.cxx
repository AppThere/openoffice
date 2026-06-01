#include "unicode/ubidi.h"
#include "unicode/uchar.h"
#include <vector>
#include <algorithm>

struct BiDiRun {
    int32_t logicalStart;
    int32_t length;
    UBiDiDirection direction;
};

struct UBiDi {
    std::vector<uint16_t> text;
    UBiDiLevel paraLevel;
    std::vector<BiDiRun> runs;
};

static bool isRTLChar(uint16_t c) {
    if (c >= 0x0590 && c <= 0x08FF) return true; // Hebrew, Arabic, Syriac, Thaana, Samaritan, Mandaic, etc.
    if (c >= 0xFB50 && c <= 0xFDFF) return true; // Arabic Presentation Forms-A
    if (c >= 0xFE70 && c <= 0xFEFF) return true; // Arabic Presentation Forms-B
    return false;
}

static bool isStrongLTR(uint16_t c) {
    if (c >= 'A' && c <= 'Z') return true;
    if (c >= 'a' && c <= 'z') return true;
    if (c >= 0x00C0 && c <= 0x04FF) return true; // Latin Extended, Greek, Cyrillic
    return false;
}

static void computeRuns(UBiDi* pBiDi) {
    pBiDi->runs.clear();
    if (pBiDi->text.empty()) return;

    int32_t len = static_cast<int32_t>(pBiDi->text.size());
    UBiDiDirection currentDir = (pBiDi->paraLevel & 1) ? UBIDI_RTL : UBIDI_LTR;
    
    int32_t runStart = 0;
    for (int32_t i = 0; i < len; ++i) {
        uint16_t c = pBiDi->text[i];
        UBiDiDirection charDir = currentDir;
        if (isRTLChar(c)) {
            charDir = UBIDI_RTL;
        } else if (isStrongLTR(c)) {
            charDir = UBIDI_LTR;
        }

        if (charDir != currentDir && i > runStart) {
            pBiDi->runs.push_back({runStart, i - runStart, currentDir});
            runStart = i;
            currentDir = charDir;
        } else {
            currentDir = charDir;
        }
    }
    if (runStart < len) {
        pBiDi->runs.push_back({runStart, len - runStart, currentDir});
    }
}

U_CAPI UBiDi* ubidi_openSized(int32_t maxLength, int32_t maxRunCount, UErrorCode *pErrorCode) {
    (void)maxLength;
    (void)maxRunCount;
    if (pErrorCode && *pErrorCode != U_ZERO_ERROR) return NULL;
    return new UBiDi();
}

U_CAPI void ubidi_close(UBiDi* pBiDi) {
    delete pBiDi;
}

U_CAPI void ubidi_setPara(UBiDi *pBiDi, const UChar *text, int32_t length, UBiDiLevel paraLevel, UBiDiLevel *embeddingLevels, UErrorCode *pErrorCode) {
    (void)embeddingLevels;
    if (pErrorCode && *pErrorCode != U_ZERO_ERROR) return;
    pBiDi->text.assign(text, text + length);
    pBiDi->paraLevel = paraLevel;
    computeRuns(pBiDi);
}

U_CAPI void ubidi_setLine(const UBiDi *pParaBiDi, int32_t start, int32_t limit, UBiDi *pLineBiDi, UErrorCode *pErrorCode) {
    if (pErrorCode && *pErrorCode != U_ZERO_ERROR) return;
    pLineBiDi->paraLevel = pParaBiDi->paraLevel;
    pLineBiDi->text.assign(pParaBiDi->text.begin() + start, pParaBiDi->text.begin() + limit);
    computeRuns(pLineBiDi);
}

U_CAPI int32_t ubidi_countRuns(UBiDi *pBiDi, UErrorCode *pErrorCode) {
    if (pErrorCode && *pErrorCode != U_ZERO_ERROR) return 0;
    return static_cast<int32_t>(pBiDi->runs.size());
}

U_CAPI UBiDiDirection ubidi_getVisualRun(UBiDi *pBiDi, int32_t runIndex, int32_t *pLogicalStart, int32_t *pLength) {
    if (runIndex < 0 || runIndex >= static_cast<int32_t>(pBiDi->runs.size())) {
        if (pLogicalStart) *pLogicalStart = 0;
        if (pLength) *pLength = 0;
        return UBIDI_LTR;
    }
    const BiDiRun& run = pBiDi->runs[runIndex];
    if (pLogicalStart) *pLogicalStart = run.logicalStart;
    if (pLength) *pLength = run.length;
    return run.direction;
}

U_CAPI UChar32 u_charMirror(UChar32 c) {
    switch (c) {
        case 0x0028: return 0x0029; // ( -> )
        case 0x0029: return 0x0028; // ) -> (
        case 0x005B: return 0x005D; // [ -> ]
        case 0x005D: return 0x005B; // ] -> [
        case 0x007B: return 0x007D; // { -> }
        case 0x007D: return 0x007B; // } -> {
        case 0x003C: return 0x003E; // < -> >
        case 0x003E: return 0x003C; // > -> <
        case 0x00AB: return 0x00BB; // « -> »
        case 0x00BB: return 0x00AB; // » -> «
        case 0x2039: return 0x203A; // ‹ -> ›
        case 0x203A: return 0x2039; // › -> ‹
        default: return c;
    }
}
