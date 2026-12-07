//! Custom allocator implementation.
//!
//! On Unix, allocator features take precedence in this order: jemalloc, snmalloc, mimalloc, and
//! dlmalloc. Dlmalloc is available on Linux and macOS. The system allocator is the fallback.

std::cfg_select! {
    all(feature = "jemalloc", unix) => {
        type AllocatorInner = tikv_jemallocator::Jemalloc;
    }
    all(feature = "snmalloc", unix) => {
        type AllocatorInner = snmalloc_rs::SnMalloc;
    }
    all(feature = "mimalloc", unix) => {
        type AllocatorInner = mimalloc::MiMalloc;
    }
    all(feature = "dlmalloc", any(target_os = "linux", target_os = "macos")) => {
        type AllocatorInner = dlmalloc::GlobalDlmalloc;
    }
    _ => {
        type AllocatorInner = std::alloc::System;
    }
}

// Re-export jemalloc-sys so that binaries can `use` it in main.rs to make it
// visible to the linker, which is required for `override_allocator_on_supported_platforms`.
#[cfg(all(feature = "jemalloc", unix))]
pub use tikv_jemalloc_sys;

// Keep unused dependency checks satisfied when Cargo enables several allocators.
#[cfg(all(feature = "snmalloc", feature = "jemalloc", unix))]
use snmalloc_rs as _;

#[cfg(all(feature = "mimalloc", any(feature = "jemalloc", feature = "snmalloc"), unix))]
use mimalloc as _;

#[cfg(all(
    feature = "dlmalloc",
    any(feature = "jemalloc", feature = "snmalloc", feature = "mimalloc"),
    any(target_os = "linux", target_os = "macos")
))]
use dlmalloc as _;

std::cfg_select! {
    feature = "tracy-allocator" => {
        type AllocatorWrapper = tracy_client::ProfiledAllocator<AllocatorInner>;
        const fn new_allocator_wrapper() -> AllocatorWrapper {
            AllocatorWrapper::new(AllocatorInner {}, 100)
        }
    }
    _ => {
        type AllocatorWrapper = AllocatorInner;
        const fn new_allocator_wrapper() -> AllocatorWrapper {
            AllocatorInner {}
        }
    }
}

/// Custom allocator.
pub type Allocator = AllocatorWrapper;

/// Creates a new [custom allocator][Allocator].
pub const fn new_allocator() -> Allocator {
    new_allocator_wrapper()
}
