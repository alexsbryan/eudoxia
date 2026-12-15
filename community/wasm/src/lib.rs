//! [`decide_json`] for a page or an app: the request written at [`decide_input`], answered by [`decide_call`], read
//! at [`decide_output`]; and canon's own calls ([`canon`]) the same way, by `canon_*`, on the same canon. It moves
//! bytes and nothing else; every answer is `lend::house::decide`'s or canon-core's.
use std::cell::RefCell;

use eudoxia_community::lend::house::decide_json;

pub mod canon;

thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static CANON_IN: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static CANON_OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Room for a request of `len` bytes; the caller writes it there.
#[no_mangle]
pub extern "C" fn decide_input(len: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|b| {
        *b = vec![0; len];
        b.as_mut_ptr()
    })
}

/// Answer the request written at [`decide_input`]; the answer's length. Bytes that are not UTF-8 are a malformed
/// question, as `decide_json` says of anything it can't read.
#[no_mangle]
pub extern "C" fn decide_call() -> usize {
    let out = INPUT.with_borrow(|b| decide_json(&String::from_utf8_lossy(b)));
    OUTPUT.with_borrow_mut(|o| {
        *o = out.into_bytes();
        o.len()
    })
}

/// Where the last answer is.
#[no_mangle]
pub extern "C" fn decide_output() -> *const u8 {
    OUTPUT.with_borrow(|o| o.as_ptr())
}

/// Room for a canon request of `len` bytes; the caller writes it there.
#[no_mangle]
pub extern "C" fn canon_input(len: usize) -> *mut u8 {
    CANON_IN.with_borrow_mut(|b| {
        *b = vec![0; len];
        b.as_mut_ptr()
    })
}

/// Answer the canon request written at [`canon_input`] ([`canon::respond`]); the answer's length.
#[no_mangle]
pub extern "C" fn canon_call() -> usize {
    let out = CANON_IN.with_borrow(|b| canon::respond(b));
    CANON_OUT.with_borrow_mut(|o| {
        *o = out.into_bytes();
        o.len()
    })
}

/// Where the last canon answer is.
#[no_mangle]
pub extern "C" fn canon_output() -> *const u8 {
    CANON_OUT.with_borrow(|o| o.as_ptr())
}
