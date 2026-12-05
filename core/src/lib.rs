//! C ABI for the macOS host. See `include/vikey.h`.

mod engine;

pub use engine::{Edit, Engine, Method, MAX_WORD};

pub const VK_TEXT_CAP: usize = 32;
const _: () = assert!(MAX_WORD <= VK_TEXT_CAP, "an edit never exceeds one word");

#[repr(C)]
pub struct VkEdit {
    pub backspaces: u32,
    pub len: u32,
    /// UTF-16, ready for `CGEventKeyboardSetUnicodeString`.
    pub text: [u16; VK_TEXT_CAP],
}

#[unsafe(no_mangle)]
pub extern "C" fn vk_engine_new() -> *mut Engine {
    Box::into_raw(Box::new(Engine::new(Method::Telex, true)))
}

/// # Safety
/// `engine` comes from `vk_engine_new` and is not used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vk_engine_free(engine: *mut Engine) {
    if !engine.is_null() {
        drop(unsafe { Box::from_raw(engine) });
    }
}

/// # Safety
/// `engine` comes from `vk_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vk_engine_set_method(engine: *mut Engine, method: u32) {
    let method = if method == 1 { Method::Vni } else { Method::Telex };
    unsafe { &mut *engine }.set_method(method);
}

/// # Safety
/// `engine` comes from `vk_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vk_engine_set_modern_tone(engine: *mut Engine, modern: bool) {
    unsafe { &mut *engine }.set_modern_tone(modern);
}

/// # Safety
/// `engine` comes from `vk_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vk_engine_reset(engine: *mut Engine) {
    unsafe { &mut *engine }.reset();
}

/// Returns true and fills `out` when the host must swallow the key and apply
/// `out` instead. Returns false when the key passes through unchanged.
///
/// # Safety
/// `engine` comes from `vk_engine_new`; `out` is valid for writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vk_engine_key(engine: *mut Engine, codepoint: u32, out: *mut VkEdit) -> bool {
    let engine = unsafe { &mut *engine };
    let edit = match char::from_u32(codepoint) {
        Some(c) => engine.key(c),
        None => {
            engine.reset();
            None
        }
    };
    unsafe { write_edit(edit, out) }
}

/// Same contract as `vk_engine_key`, for the delete key.
///
/// # Safety
/// `engine` comes from `vk_engine_new`; `out` is valid for writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vk_engine_backspace(engine: *mut Engine, out: *mut VkEdit) -> bool {
    let edit = unsafe { &mut *engine }.backspace();
    unsafe { write_edit(edit, out) }
}

unsafe fn write_edit(edit: Option<Edit>, out: *mut VkEdit) -> bool {
    let Some(edit) = edit else {
        return false;
    };
    let out = unsafe { &mut *out };
    out.backspaces = edit.backspaces as u32;
    let mut len = 0;
    for unit in edit.text.encode_utf16() {
        out.text[len] = unit;
        len += 1;
    }
    out.len = len as u32;
    true
}
