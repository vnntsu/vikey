#pragma once

#include <stdbool.h>
#include <stdint.h>

enum { VK_METHOD_TELEX = 0, VK_METHOD_VNI = 1 };

typedef struct VkEngine VkEngine;

/// One rewrite of the text before the cursor.
/// Delete `backspaces` characters, then type `text[0..len]` (UTF-16).
/// When `replay` is true, deliver the original key after the edit (the edit
/// happened on a word break such as space or Return). When it is false, the
/// edit already contains the key's effect, so the host drops the key.
typedef struct {
    uint32_t backspaces;
    uint32_t len;
    /// Owned by the engine. Valid until the next call on the same engine.
    const uint16_t *text;
    bool replay;
} VkEdit;

VkEngine *vk_engine_new(void);
void vk_engine_free(VkEngine *engine);
void vk_engine_set_method(VkEngine *engine, uint32_t method);
void vk_engine_set_modern_tone(VkEngine *engine, bool modern);

/// At a word break, put back the typed keys when the word is not a real
/// Vietnamese syllable ("class" stays "class"). Default: true.
void vk_engine_set_restore_english(VkEngine *engine, bool on);
/// Telex only: "[" types "ơ" and "]" types "ư". Default: false.
void vk_engine_set_brackets(VkEngine *engine, bool on);
/// True: a mark key may act on a letter further back ("tana" -> "tân").
/// False: aa/aw/ee/oo/ow/uw/dd (VNI 6/7/8/9) act only on the letter right
/// before them. Tone keys work anywhere in both modes. Default: true.
void vk_engine_set_free_marking(VkEngine *engine, bool on);

/// Macros expand on a word break when the typed keys of the word equal `key`
/// exactly (case-sensitive). Later additions replace earlier ones.
void vk_engine_clear_macros(VkEngine *engine);
void vk_engine_add_macro(VkEngine *engine, const uint16_t *key, uint32_t key_len,
                         const uint16_t *text, uint32_t text_len);

/// Forget the current word and any saved previous word.
void vk_engine_reset(VkEngine *engine);

/// True: drop the key and apply `out` (then replay the key if out->replay).
/// False: let the key through unchanged.
bool vk_engine_key(VkEngine *engine, uint32_t codepoint, VkEdit *out);
bool vk_engine_backspace(VkEngine *engine, VkEdit *out);
