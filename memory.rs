//! The process's memory use (resident set), for the memory benchmark and the startup log.

/// Current and peak resident memory in bytes, if the system reports them.
pub fn rss() -> Option<(u64, u64)> {
    imp::rss()
}

pub fn mb(bytes: u64) -> u64 {
    bytes / (1 << 20)
}

#[cfg(windows)]
mod imp {
    /// PROCESS_MEMORY_COUNTERS from psapi.h
    #[repr(C)]
    #[derive(Default)]
    struct Counters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32GetProcessMemoryInfo(process: isize, counters: *mut Counters, cb: u32) -> i32;
    }

    pub fn rss() -> Option<(u64, u64)> {
        let mut c = Counters { cb: std::mem::size_of::<Counters>() as u32, ..Default::default() };
        // SAFETY: plain Win32 call with a correctly sized struct
        let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
        (ok != 0).then_some((c.working_set_size as u64, c.peak_working_set_size as u64))
    }
}

#[cfg(target_os = "linux")]
mod imp {
    pub fn rss() -> Option<(u64, u64)> {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        let kb = |key: &str| {
            status.lines().find_map(|l| l.strip_prefix(key)).and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<u64>().ok())
        };
        Some((kb("VmRSS:")? * 1024, kb("VmHWM:")? * 1024))
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod imp {
    pub fn rss() -> Option<(u64, u64)> {
        None
    }
}
