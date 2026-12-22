//! Gauge test framework support for OpenIDEA.

pub mod console;
pub mod editor;
pub mod gauge;
pub mod i18n;
mod jar;
mod libs;
pub mod paths;
pub mod plugin;
pub mod preview;
pub mod project;
mod run;
mod runner;
pub mod shown;

openidea_plugin::register_plugin!(
    plugin::Gauge,
    syntax,
    providers,
    completion_list,
    hover,
    diagnostics,
    language_features,
    indexing,
    views,
    execution_configurations,
    test_results,
    run_anything,
    run_configuration_completion,
    mcp,
);

/// Counts the memory in use, for the tests that measure what a large project takes.
#[cfg(test)]
pub(crate) mod counted {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicUsize, Ordering};

    pub static IN_USE: AtomicUsize = AtomicUsize::new(0);
    pub static PEAK: AtomicUsize = AtomicUsize::new(0);
    pub struct Counting;

    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let now = IN_USE.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
            PEAK.fetch_max(now, Ordering::Relaxed);
            unsafe { System.alloc(layout) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            IN_USE.fetch_sub(layout.size(), Ordering::Relaxed);
            unsafe { System.dealloc(ptr, layout) }
        }
    }

    #[global_allocator]
    static COUNTING: Counting = Counting;
}
