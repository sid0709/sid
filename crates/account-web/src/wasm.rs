//! The WebAssembly face of [`crate::run`]. The page writes a JSON request into a buffer from `sid_alloc`, calls
//! `sid_call`, reads the answer it points at and gives both buffers back with `sid_free`.
//!
//! Random numbers come from the page (`crypto.getRandomValues`) through the import `sid.random`: `getrandom` reaches it
//! through its custom backend, so the module is built with `--cfg getrandom_backend="custom"`
//! (`sid-server/web/scripts/account-wasm.mjs`).

use std::ptr::slice_from_raw_parts_mut;

#[link(wasm_import_module = "sid")]
unsafe extern "C" {
    /// Fills `len` bytes at `ptr` with cryptographically secure random bytes.
    fn random(ptr: *mut u8, len: usize);
}

/// The backend `getrandom` 0.4 calls (the symbol kept 0.3's name).
///
/// # Safety
/// `dest` must point at `len` writable bytes, as `getrandom` guarantees.
#[unsafe(no_mangle)]
unsafe extern "Rust" fn __getrandom_v03_custom(
    dest: *mut u8,
    len: usize,
) -> Result<(), getrandom::Error> {
    // SAFETY: `getrandom` hands a writable buffer of `len` bytes, and the page fills exactly that range.
    unsafe { random(dest, len) };
    Ok(())
}

/// Room for `len` bytes, for the page to write a request into.
#[unsafe(no_mangle)]
pub extern "C" fn sid_alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()).cast()
}

/// Gives back a buffer from `sid_alloc`, or an answer from `sid_call`.
///
/// # Safety
/// `ptr` and `len` must describe a buffer this module handed out, and each is freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sid_free(ptr: *mut u8, len: usize) {
    // SAFETY: by the contract above, this is a boxed slice of exactly `len` bytes that nobody freed yet.
    drop(unsafe { Box::from_raw(slice_from_raw_parts_mut(ptr, len)) });
}

/// Runs the UTF-8 JSON request at `ptr` and says where its answer is: the pointer in the high 32 bits, the length in the
/// low 32. The page frees the answer with `sid_free`.
///
/// # Safety
/// `ptr` and `len` must describe a buffer from `sid_alloc` that holds the request.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sid_call(ptr: *const u8, len: usize) -> u64 {
    // SAFETY: the page wrote the request into a buffer of this length that `sid_alloc` gave it.
    let request = unsafe { std::slice::from_raw_parts(ptr, len) };
    let answer = match std::str::from_utf8(request) {
        Ok(request) => crate::run(request),
        Err(_) => r#"{"error":"The request is not UTF-8."}"#.to_owned(),
    };
    let answer = Box::into_raw(answer.into_bytes().into_boxed_slice());
    ((answer.cast::<u8>() as usize as u64) << 32) | answer.len() as u64
}
