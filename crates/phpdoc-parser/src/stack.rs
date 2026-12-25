//! Room on the call stack for nodes that are nested deeply.
//!
//! PHP keeps the frames of its functions on the heap, so the parser reads
//! 100,000 nested types. A Rust thread has a stack of a fixed size, and a
//! full stack stops the process. [`with_room`] is called once for each level
//! of nesting: it continues on a new part of stack from the heap when the
//! thread's own is nearly full.
//!
//! Upstream: none

/// The stack that must be free when a level starts.
const RED_ZONE: usize = 128 * 1024;

/// The size of each new part of the stack.
const SEGMENT: usize = 4 * 1024 * 1024;

/// Runs `call` with at least [`RED_ZONE`] bytes of free stack.
pub fn with_room<T>(call: impl FnOnce() -> T) -> T {
    stacker::maybe_grow(RED_ZONE, SEGMENT, call)
}
