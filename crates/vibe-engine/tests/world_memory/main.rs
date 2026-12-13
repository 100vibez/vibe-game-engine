//! The memory of an open world depends on what is loaded (REQ-SCENE-041).
//!
//! The program has an allocator that counts the bytes in use, for the whole program. So
//! its tests run one at a time.

mod bytes;
mod counted;
mod entries;
mod measure;
mod plots;
#[path = "../town_pack/mod.rs"]
mod town_pack;

use std::sync::{Mutex, MutexGuard, PoisonError};

#[global_allocator]
static COUNTED: counted::Counted = counted::Counted;

/// Holds the other tests of the program back while one runs.
fn alone() -> MutexGuard<'static, ()> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner)
}
