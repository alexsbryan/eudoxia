//! [`decide_json`] for a page or an app: the request written at [`decide_input`], answered by [`decide_call`], read
//! at [`decide_output`]; a house's raw record read and decided ([`record_json`]) the same way, by `record_*`; and
//! canon's own calls ([`canon`]) by `canon_*`, on the same canon; and the lean engine's three calls ([`group_json`]:
//! fold, layers, check) by `group_*`. It moves bytes and nothing else; every answer is `lend::house`'s, `group`'s or
//! canon-core's.
use std::cell::RefCell;

use eudoxia_community::group::group_json;
use eudoxia_community::lend::house::{decide_json, record_json};

pub mod canon;

thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static CANON_IN: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static CANON_OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static RECORD_IN: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static RECORD_OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static GROUP_IN: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static GROUP_OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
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

/// Room for a record request of `len` bytes; the caller writes it there.
#[no_mangle]
pub extern "C" fn record_input(len: usize) -> *mut u8 {
    RECORD_IN.with_borrow_mut(|b| {
        *b = vec![0; len];
        b.as_mut_ptr()
    })
}

/// Answer the record request written at [`record_input`] ([`record_json`]); the answer's length. Bytes that are not
/// UTF-8 are read lossily, and refused as `record_json` refuses anything it can't read.
#[no_mangle]
pub extern "C" fn record_call() -> usize {
    let out = RECORD_IN.with_borrow(|b| record_json(&String::from_utf8_lossy(b)));
    RECORD_OUT.with_borrow_mut(|o| {
        *o = out.into_bytes();
        o.len()
    })
}

/// Where the last record answer is.
#[no_mangle]
pub extern "C" fn record_output() -> *const u8 {
    RECORD_OUT.with_borrow(|o| o.as_ptr())
}

/// Room for a group request of `len` bytes; the caller writes it there.
#[no_mangle]
pub extern "C" fn group_input(len: usize) -> *mut u8 {
    GROUP_IN.with_borrow_mut(|b| {
        *b = vec![0; len];
        b.as_mut_ptr()
    })
}

/// Answer the group request written at [`group_input`] ([`group_json`]); the answer's length. Bytes that are not UTF-8
/// are read lossily, and refused as `group_json` refuses anything it can't read.
#[no_mangle]
pub extern "C" fn group_call() -> usize {
    let out = GROUP_IN.with_borrow(|b| group_json(&String::from_utf8_lossy(b)));
    GROUP_OUT.with_borrow_mut(|o| {
        *o = out.into_bytes();
        o.len()
    })
}

/// Where the last group answer is.
#[no_mangle]
pub extern "C" fn group_output() -> *const u8 {
    GROUP_OUT.with_borrow(|o| o.as_ptr())
}
