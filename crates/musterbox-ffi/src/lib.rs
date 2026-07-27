//! # musterbox-ffi
//!
//! The FFI crate of the `MusterBox` cross-engine SDK.
//!
//! ## Responsibility
//!
//! This crate provides:
//!
//! - Stable C ABI for cross-engine use
//! - Opaque handle management
//! - Panic containment
//! - Native memory ownership transfer
//! - Cross-engine binary interface
//!
//! ## Safety rules
//!
//! - All `unsafe` code in the SDK is isolated to this crate.
//! - No Rust references cross the FFI boundary.
//! - No unwinding across language boundaries.
//! - Fixed-width types only across FFI.
//! - ABI versioning must be tracked.
//! - Opaque handles prevent external code from interpreting internals.
//!
//! ## Current status
//!
//! No FFI functions are exposed in Step 1. This crate only defines the
//! foundation types and documents future safety requirements.

/// Opaque handle to an SDK instance.
///
/// The value behind this handle must never be exposed to foreign code.
/// All FFI operations go through this handle.
#[repr(C)]
pub struct SdkHandle {
    _private: [u8; 0],
}

/// FFI result codes.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FfiResult {
    /// Operation succeeded.
    Success = 0,
    /// Invalid argument.
    InvalidArgument = 1,
    /// SDK not initialized.
    NotInitialized = 2,
    /// Operation failed.
    OperationFailed = 3,
    /// Out of memory.
    OutOfMemory = 4,
    /// ABI version mismatch.
    AbiMismatch = 5,
}

/// ABI version for compatibility checking.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbiVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl AbiVersion {
    /// Current ABI version.
    pub const CURRENT: Self = Self {
        major: 1,
        minor: 0,
        patch: 0,
    };

    /// Check compatibility (same major version).
    #[must_use]
    pub const fn is_compatible(&self, other: &Self) -> bool {
        self.major == other.major
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffi_result_values_are_distinct() {
        let codes = [
            FfiResult::Success,
            FfiResult::InvalidArgument,
            FfiResult::NotInitialized,
            FfiResult::OperationFailed,
            FfiResult::OutOfMemory,
            FfiResult::AbiMismatch,
        ];
        let values: Vec<i32> = codes.iter().map(|c| *c as i32).collect();
        let unique: std::collections::HashSet<i32> = values.iter().copied().collect();
        assert_eq!(values.len(), unique.len());
    }

    #[test]
    fn abi_version_current() {
        let v = AbiVersion::CURRENT;
        assert_eq!(v.major, 1);
    }

    #[test]
    fn abi_version_compatibility() {
        let v1 = AbiVersion {
            major: 1,
            minor: 0,
            patch: 0,
        };
        let v2 = AbiVersion {
            major: 1,
            minor: 2,
            patch: 3,
        };
        let v3 = AbiVersion {
            major: 2,
            minor: 0,
            patch: 0,
        };
        assert!(v1.is_compatible(&v2));
        assert!(!v1.is_compatible(&v3));
    }
}
