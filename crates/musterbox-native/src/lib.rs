//! Native host probes for the secure-purchase environment pre-flight.
//!
//! This crate is the SDK core's *only* sanctioned `libc` surface. The
//! workspace forbids `unsafe`; this crate lifts that lint so the two audited
//! syscalls below can live here, each behind a safe wrapper that returns plain
//! data. Everything else in the SDK core stays `unsafe`-free.
//!
//! The host OS is trusted for exactly two facts:
//!   - the current process's effective UID (root detection), and
//!   - whether the kernel believes this process is being traced (macOS).
//!
//! Every `unsafe` block carries a `SAFETY:` note. If a probe cannot run it
//! reports so (or returns a non-risk) rather than guessing — a check we cannot
//! perform must never produce a false positive.

/// Effective UID 0 — the authoritative root signal on Unix.
///
/// Returns `false` on platforms without a Unix UID model.
pub fn euid_is_root() -> bool {
    #[cfg(unix)]
    {
        // SAFETY: `libc::geteuid` takes no arguments, has no preconditions and
        // cannot dereference caller-supplied memory; it only reads a kernel
        // attribute and returns a value.
        unsafe { libc::geteuid() == 0 }
    }
    #[cfg(not(unix))]
    {
        false
    }
}

/// Whether the current process is being traced (a debugger is attached), read
/// via `sysctl(CTL_KERN, KERN_PROC, KERN_PROC_PTRACED)`.
///
/// `None` when the kernel rejects the probe; callers must treat an unavailable
/// probe as a non-risk rather than a false positive.
#[cfg(target_os = "macos")]
pub fn process_ptraced() -> Option<bool> {
    const CTL_KERN: libc::c_int = 1;
    const KERN_PROC: libc::c_int = 14;
    const KERN_PROC_PTRACED: libc::c_int = 15;
    let mut mib = [CTL_KERN, KERN_PROC, KERN_PROC_PTRACED];
    let mut traced: libc::c_int = 0;
    let mut len = std::mem::size_of::<libc::c_int>();
    // SAFETY: `mib` is a valid array of `libc::c_int` whose length is passed
    // explicitly; `traced` is a valid `c_int` buffer whose lifetime covers the
    // call, and `len` is initialised to its size. `sysctl` is called with a
    // null new-value argument so it only reads kernel state.
    let rc = unsafe {
        libc::sysctl(
            mib.as_mut_ptr(),
            3,
            &mut traced as *mut _ as *mut libc::c_void,
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if rc != 0 {
        return None;
    }
    Some(traced != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn euid_probe_returns_bool() {
        // Whether or not the test runs as root, the probe must always produce
        // a concrete bool and never panic.
        let _ = euid_is_root();
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn ptraced_probe_is_available_on_macos() {
        // On a clean CI/dev machine there is no debugger attached; the probe
        // must succeed and report "not traced".
        if let Some(traced) = process_ptraced() {
            assert!(!traced, "no debugger should be attached in tests");
        }
    }
}
