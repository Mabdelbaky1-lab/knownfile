//! The module for the page. One page, one thread: the places below are used by one call at a time.
//!
//! Memory: a question and all that is worked out for it live in one stretch that only grows. The next question starts it anew.

use crate::sha::Sha;
use alloc::vec;
use core::alloc::{GlobalAlloc, Layout};
use core::arch::wasm32::{memory_grow, memory_size};
use core::ptr::{addr_of, addr_of_mut, copy, null_mut};

const SIZE: usize = 1 << 20;
static mut BUF: [u8; SIZE] = [0; SIZE];
static mut SHA: Sha = Sha::new();
static mut OUT: [u8; 32] = [0; 32];
static mut QUESTION: &mut [u8] = &mut [];
static mut ANSWER: &str = "";

/// Gives out memory from the end of the module's own memory and takes nothing back.
struct Stretch;
static mut FREE: usize = 0;
static mut LIMIT: usize = 0;
extern "C" {
    static __heap_base: u8;
}
unsafe impl GlobalAlloc for Stretch {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        unsafe {
            if LIMIT == 0 {
                FREE = addr_of!(__heap_base) as usize;
                LIMIT = memory_size(0) << 16;
            }
            let at = (FREE + l.align() - 1) & !(l.align() - 1);
            let Some(end) = at.checked_add(l.size()) else { return null_mut() };
            if end > LIMIT {
                let pages = (end - LIMIT).div_ceil(1 << 16).max(16);
                if memory_grow(0, pages) == usize::MAX {
                    return null_mut();
                }
                LIMIT = memory_size(0) << 16;
            }
            FREE = end;
            at as *mut u8
        }
    }
    unsafe fn dealloc(&self, _: *mut u8, _: Layout) {}
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        unsafe {
            if p as usize + l.size() == FREE {
                FREE = p as usize; // the last piece can grow where it is
            }
            let new = self.alloc(Layout::from_size_align_unchecked(size, l.align()));
            if !new.is_null() && new != p {
                copy(p, new, l.size().min(size));
            }
            new
        }
    }
}
#[global_allocator]
static MEMORY: Stretch = Stretch;

/// Never reached as far as the tests can tell. The page sees an error, opens the module anew and gives no answer.
#[panic_handler]
fn stop(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

// SAFETY, for all of them: a module without threads runs one call after the other, and no reference outlives its call.

/// Place for at most 1 MiB of the file.
#[no_mangle]
pub extern "C" fn buf() -> *mut u8 {
    addr_of_mut!(BUF).cast()
}
#[no_mangle]
pub extern "C" fn start() {
    unsafe { SHA = Sha::new() }
}
#[no_mangle]
pub extern "C" fn add(n: usize) {
    unsafe {
        let sha = &mut *addr_of_mut!(SHA);
        sha.add(core::slice::from_raw_parts(addr_of!(BUF).cast(), n.min(SIZE)))
    }
}
/// 32 bytes for the picture that grows. Not a fingerprint.
#[no_mangle]
pub extern "C" fn peek() -> *const u8 {
    unsafe {
        let sha = &*addr_of!(SHA);
        OUT = sha.peek()
    }
    addr_of!(OUT).cast()
}
/// The fingerprint, 32 bytes. After that a new file can begin.
#[no_mangle]
pub extern "C" fn end() -> *const u8 {
    unsafe { OUT = core::ptr::replace(addr_of_mut!(SHA), Sha::new()).end() }
    addr_of!(OUT).cast()
}

/// Place for a question of `n` bytes. The memory of the question before is free from here on.
#[no_mangle]
pub extern "C" fn room(n: usize) -> *mut u8 {
    unsafe {
        ANSWER = "";
        LIMIT = 0;
        let q = vec![0; n].leak();
        let at = q.as_mut_ptr();
        QUESTION = q;
        at
    }
}
/// Answers the question that lies at `room`. The answer stays until the next `room`.
#[no_mangle]
pub extern "C" fn ask() -> *const u8 {
    unsafe {
        let q: &[u8] = &*addr_of!(*QUESTION);
        let answer: &'static str = crate::ask(core::str::from_utf8(q).unwrap_or("")).leak();
        ANSWER = answer;
        answer.as_ptr()
    }
}
#[no_mangle]
pub extern "C" fn len() -> usize {
    unsafe {
        let answer: &str = *addr_of!(ANSWER);
        answer.len()
    }
}
