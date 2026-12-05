//! C ABI for the macOS host. See `include/vikey.h`.

mod convert;
mod engine;
pub mod syllable;

pub use engine::{Edit, Engine, Method, MAX_WORD};

/// The engine plus the buffer that `VkEdit.text` points into.
pub struct VkEngine {
    engine: Engine,
    /// UTF-16 of the last edit. Rewritten by the next edit only, so the
    /// pointer stays valid until the next call on this engine.
    text: Vec<u16>,
}

#[repr(C)]
pub struct VkEdit {
    pub backspaces: u32,
    pub len: u32,
    /// UTF-16, ready for `CGEventKeyboardSetUnicodeString`.
    pub text: *const u16,
    pub replay: bool,
}

#[unsafe(no_mangle)]
pub extern "C" fn vk_engine_new() -> *mut VkEngine {
    Box::into_raw(Box::new(VkEngine {
        engine: Engine::new(Method::Telex, true),
        text: Vec::new(),
    }))
}

/// # Safety
/// `engine` comes from `vk_engine_new` and is not used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vk_engine_free(engine: *mut VkEngine) {
    if !engine.is_null() {
        drop(unsafe { Box::from_raw(engine) });
    }
}

/// # Safety
/// `engine` comes from `vk_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vk_engine_set_method(engine: *mut VkEngine, method: u32) {
    let method = if method == 1 { Method::Vni } else { Method::Telex };
    unsafe { &mut *engine }.engine.set_method(method);
}

/// # Safety
/// `engine` comes from `vk_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vk_engine_set_modern_tone(engine: *mut VkEngine, modern: bool) {
    unsafe { &mut *engine }.engine.set_modern_tone(modern);
}

/// # Safety
/// `engine` comes from `vk_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vk_engine_set_restore_english(engine: *mut VkEngine, on: bool) {
    unsafe { &mut *engine }.engine.set_restore_english(on);
}

/// # Safety
/// `engine` comes from `vk_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vk_engine_set_brackets(engine: *mut VkEngine, on: bool) {
    unsafe { &mut *engine }.engine.set_brackets(on);
}

/// # Safety
/// `engine` comes from `vk_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vk_engine_set_free_marking(engine: *mut VkEngine, on: bool) {
    unsafe { &mut *engine }.engine.set_free_marking(on);
}

/// # Safety
/// `engine` comes from `vk_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vk_engine_clear_macros(engine: *mut VkEngine) {
    unsafe { &mut *engine }.engine.clear_macros();
}

/// Ignores the macro when `key` or `text` is not valid UTF-16.
///
/// # Safety
/// `engine` comes from `vk_engine_new`. `key` and `text` are valid for
/// `key_len` and `text_len` reads (either may be null when its length is 0).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vk_engine_add_macro(
    engine: *mut VkEngine,
    key: *const u16,
    key_len: u32,
    text: *const u16,
    text_len: u32,
) {
    let (Some(key), Some(text)) = (unsafe { utf16(key, key_len) }, unsafe { utf16(text, text_len) }) else {
        return;
    };
    unsafe { &mut *engine }.engine.add_macro(&key, &text);
}

/// # Safety
/// `engine` comes from `vk_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vk_engine_reset(engine: *mut VkEngine) {
    unsafe { &mut *engine }.engine.reset();
}

/// Returns true and fills `out` when the host must swallow the key and apply
/// `out` instead. Returns false when the key passes through unchanged.
///
/// # Safety
/// `engine` comes from `vk_engine_new`; `out` is valid for writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vk_engine_key(engine: *mut VkEngine, codepoint: u32, out: *mut VkEdit) -> bool {
    let engine = unsafe { &mut *engine };
    let edit = match char::from_u32(codepoint) {
        Some(c) => engine.engine.key(c),
        None => {
            engine.engine.reset();
            None
        }
    };
    unsafe { engine.write_edit(edit, out) }
}

/// Same contract as `vk_engine_key`, for the delete key.
///
/// # Safety
/// `engine` comes from `vk_engine_new`; `out` is valid for writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vk_engine_backspace(engine: *mut VkEngine, out: *mut VkEdit) -> bool {
    let engine = unsafe { &mut *engine };
    let edit = engine.engine.backspace();
    unsafe { engine.write_edit(edit, out) }
}

impl VkEngine {
    unsafe fn write_edit(&mut self, edit: Option<Edit>, out: *mut VkEdit) -> bool {
        let Some(edit) = edit else {
            return false;
        };
        self.text.clear();
        self.text.extend(edit.text.encode_utf16());
        unsafe {
            out.write(VkEdit {
                backspaces: edit.backspaces as u32,
                len: self.text.len() as u32,
                text: self.text.as_ptr(),
                replay: edit.replay,
            })
        };
        true
    }
}

/// # Safety
/// `ptr` is valid for `len` reads, or `len` is 0.
unsafe fn utf16(ptr: *const u16, len: u32) -> Option<String> {
    if len == 0 {
        return Some(String::new());
    }
    String::from_utf16(unsafe { std::slice::from_raw_parts(ptr, len as usize) }).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit_text(out: &VkEdit) -> String {
        String::from_utf16(unsafe { std::slice::from_raw_parts(out.text, out.len as usize) }).unwrap()
    }

    #[test]
    fn text_pointer_round_trip() {
        let engine = vk_engine_new();
        let mut out = VkEdit { backspaces: 0, len: 0, text: std::ptr::null(), replay: false };
        unsafe {
            assert!(!vk_engine_key(engine, 'a' as u32, &mut out));
            assert!(vk_engine_key(engine, 's' as u32, &mut out));
            assert_eq!((out.backspaces, edit_text(&out).as_str(), out.replay), (1, "á", false));

            let key: Vec<u16> = "vn".encode_utf16().collect();
            let text: Vec<u16> = "Việt Nam 🇻🇳".encode_utf16().collect();
            vk_engine_add_macro(engine, key.as_ptr(), key.len() as u32, text.as_ptr(), text.len() as u32);
            // A lone surrogate is invalid UTF-16; the macro is ignored.
            let bad = [0xD800u16];
            vk_engine_add_macro(engine, key.as_ptr(), key.len() as u32, bad.as_ptr(), 1);

            vk_engine_reset(engine);
            assert!(!vk_engine_key(engine, 'v' as u32, &mut out));
            assert!(!vk_engine_key(engine, 'n' as u32, &mut out));
            assert!(vk_engine_key(engine, ' ' as u32, &mut out));
            assert_eq!((out.backspaces, edit_text(&out).as_str(), out.replay), (2, "Việt Nam 🇻🇳", true));
            vk_engine_free(engine);
        }
    }
}
