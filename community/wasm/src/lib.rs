//! The lean group engine for a page or an app: a request ([`group_json`]: fold, layers, check, walk) written at
//! [`group_input`], answered by [`group_call`], read at [`group_output`]. It moves bytes and nothing else; every answer
//! is `group`'s.
use std::cell::RefCell;

use eudoxia_community::group::group_json;

thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Room for a group request of `len` bytes; the caller writes it there.
#[no_mangle]
pub extern "C" fn group_input(len: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|b| {
        *b = vec![0; len];
        b.as_mut_ptr()
    })
}

/// Answer the group request written at [`group_input`] ([`group_json`]); the answer's length. Bytes that are not UTF-8
/// are read lossily, and refused as `group_json` refuses anything it can't read.
#[no_mangle]
pub extern "C" fn group_call() -> usize {
    let out = INPUT.with_borrow(|b| group_json(&String::from_utf8_lossy(b)));
    OUTPUT.with_borrow_mut(|o| {
        *o = out.into_bytes();
        o.len()
    })
}

/// Where the last group answer is.
#[no_mangle]
pub extern "C" fn group_output() -> *const u8 {
    OUTPUT.with_borrow(|o| o.as_ptr())
}
