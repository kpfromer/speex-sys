//! Static bump arena that backs the C-side `calloc`/`free` calls Speex makes
//! during init. Lets the crate be truly `no_std` without pulling in the
//! `alloc` crate or requiring a global allocator on the target.
//!
//! The arena is sized at compile time. See ARENA_SIZE below — if you need Q10,
//! bump this to 96 KB or more and re-measure.

use core::cell::UnsafeCell;
use core::ffi::c_void;
use core::sync::atomic::{AtomicUsize, Ordering};

/// Sized for worst case Q7 stereo 44.1k↔48k with headroom.
/// Q5 stereo uses ~25 KB, Q7 ~50 KB, Q10 can exceed 90 KB.
const ARENA_SIZE: usize = 64 * 1024;

#[repr(C, align(8))]
struct AlignedArena {
    data: UnsafeCell<[u8; ARENA_SIZE]>,
}

// Access is serialized by the single-instance rule enforced in Resampler::new.
// The arena is only touched during init and destroy, never on the hot path.
unsafe impl Sync for AlignedArena {}

static ARENA: AlignedArena = AlignedArena {
    data: UnsafeCell::new([0u8; ARENA_SIZE]),
};

static ARENA_OFFSET: AtomicUsize = AtomicUsize::new(0);

/// Reset the arena to empty and zero its contents. Called by Resampler::drop
/// after speex_resampler_destroy has finished walking its bookkeeping.
pub(crate) fn arena_reset() {
    ARENA_OFFSET.store(0, Ordering::Release);
    unsafe {
        core::ptr::write_bytes((*ARENA.data.get()).as_mut_ptr(), 0, ARENA_SIZE);
    }
}

/// True if there is a live resampler holding the arena.
pub(crate) fn arena_in_use() -> bool {
    ARENA_OFFSET.load(Ordering::Acquire) > 0
}

/// Peak offset seen by the caller. Useful for tuning ARENA_SIZE on the host.
#[allow(dead_code)]
pub fn arena_used_bytes() -> usize {
    ARENA_OFFSET.load(Ordering::Acquire)
}

fn bump(size: usize) -> *mut c_void {
    if size == 0 {
        return core::ptr::null_mut();
    }
    let align = 8;
    let offset = ARENA_OFFSET.load(Ordering::Acquire);
    let aligned = (offset + align - 1) & !(align - 1);
    let new_offset = match aligned.checked_add(size) {
        Some(v) => v,
        None => return core::ptr::null_mut(),
    };
    if new_offset > ARENA_SIZE {
        return core::ptr::null_mut();
    }
    ARENA_OFFSET.store(new_offset, Ordering::Release);
    unsafe { (*ARENA.data.get()).as_mut_ptr().add(aligned) as *mut c_void }
}

// --- C ABI shims ---
//
// build.rs passes `-Dcalloc=speex_rs_calloc`, `-Dfree=speex_rs_free`, and
// `-Drealloc=speex_rs_realloc`, so every reference Speex makes to a libc
// allocator resolves to these symbols instead.

#[no_mangle]
pub unsafe extern "C" fn speex_rs_calloc(nmemb: usize, size: usize) -> *mut c_void {
    let total = match nmemb.checked_mul(size) {
        Some(v) => v,
        None => return core::ptr::null_mut(),
    };
    let p = bump(total);
    if !p.is_null() {
        core::ptr::write_bytes(p as *mut u8, 0, total);
    }
    p
}

#[no_mangle]
pub unsafe extern "C" fn speex_rs_free(_ptr: *mut c_void) {
    // No-op. Memory is reclaimed when arena_reset() runs on Resampler drop.
}

#[no_mangle]
pub unsafe extern "C" fn speex_rs_realloc(_ptr: *mut c_void, size: usize) -> *mut c_void {
    // Speex resampler init doesn't actually call realloc, but the macro gets
    // declared regardless. Allocate a fresh region and return it; the old
    // region leaks until arena_reset.
    bump(size)
}
