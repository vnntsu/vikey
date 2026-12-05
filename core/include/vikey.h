#pragma once

#include <stdbool.h>
#include <stdint.h>

#define VK_TEXT_CAP 32

enum { VK_METHOD_TELEX = 0, VK_METHOD_VNI = 1 };

typedef struct VkEngine VkEngine;

/// Delete `backspaces` characters, then type `text[0..len]` (UTF-16).
typedef struct {
    uint32_t backspaces;
    uint32_t len;
    uint16_t text[VK_TEXT_CAP];
} VkEdit;

VkEngine *vk_engine_new(void);
void vk_engine_free(VkEngine *engine);
void vk_engine_set_method(VkEngine *engine, uint32_t method);
void vk_engine_set_modern_tone(VkEngine *engine, bool modern);
void vk_engine_reset(VkEngine *engine);

/// True: swallow the key and apply `out`. False: let the key through.
bool vk_engine_key(VkEngine *engine, uint32_t codepoint, VkEdit *out);
bool vk_engine_backspace(VkEngine *engine, VkEdit *out);
