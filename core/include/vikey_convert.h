#pragma once

#include <stdint.h>

/// Text conversions for the clipboard tools. Legacy encodings (TCVN3 / ABC,
/// VNI Windows) are byte fonts; on the clipboard each byte shows as the
/// Windows-1252 character with that byte value, and that is the form these
/// functions read and write.
enum {
    VK_CONV_REMOVE_ACCENTS = 0,
    VK_CONV_UNICODE_TO_TCVN3 = 1,
    VK_CONV_TCVN3_TO_UNICODE = 2,
    VK_CONV_UNICODE_TO_VNI = 3,
    VK_CONV_VNI_TO_UNICODE = 4,
};

/// Converts UTF-16 `text[0..len]`. Returns a new UTF-16 buffer and stores its
/// length in `*out_len`. Free it with `vk_string_free`. Returns NULL for an
/// unknown `kind`.
uint16_t *vk_convert(uint32_t kind, const uint16_t *text, uint32_t len, uint32_t *out_len);
void vk_string_free(uint16_t *text, uint32_t len);
