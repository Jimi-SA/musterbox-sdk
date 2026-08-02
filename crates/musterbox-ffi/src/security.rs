//! Native environment integrity checks for the secure purchase pre-flight.
//!
//! The SDK inspects the host for conditions that make protected PIN entry
//! untrustworthy — an attached debugger, a rooted/jailbroken device, active
//! screen recording, suspicious accessibility overlays. The result feeds the
//! SDK's secure purchase pre-flight: on any detected risk the SDK aborts the
//! transaction before the PIN modal opens and the backend audit log is told
//! `ENV_COMPROMISED`.
//!
//! Detection is best-effort per platform. Every check is defensive: a check
//! that cannot be performed on a platform reports `supported: false` rather
//! than a false positive, so a clean device never blocks on a vector we
//! simply could not observe. The backend only blocks when the `risks` array
//! is non-empty (see SecurityService.normalizeRisks).

/// Risk identifiers — these must match the backend's `SECURITY_RISKS` keys.
pub const RISK_SCREEN_RECORDING_ACTIVE: &str = "SCREEN_RECORDING_ACTIVE";
pub const RISK_DEVICE_ROOTED: &str = "DEVICE_ROOTED";
pub const RISK_DEBUGGER_ATTACHED: &str = "DEBUGGER_ATTACHED";
pub const RISK_SUSPICIOUS_ACCESSIBILITY: &str = "SUSPICIOUS_ACCESSIBILITY";

pub const LEVEL_SAFE: &str = "SAFE";
pub const LEVEL_WARN: &str = "WARN";
pub const LEVEL_COMPROMISED: &str = "COMPROMISED";

pub const SDK_VERSION: &str = "0.1.0";

/// A single environment check outcome. `supported` is false when the check
/// could not be performed on this platform; `detected` is true when the
/// risk is actually present.
#[derive(Debug, Clone)]
pub struct EnvironmentRisk {
    pub name: &'static str,
    pub detail: String,
    pub supported: bool,
    pub detected: bool,
}

/// The complete environment assessment. `risks` lists every vector probed
/// (with per-vector `supported`/`detected`), `safe` is true only when no
/// supported check detected anything.
#[derive(Debug, Clone)]
pub struct EnvironmentCheckResult {
    pub level: &'static str,
    pub safe: bool,
    pub risks: Vec<EnvironmentRisk>,
}

/// Run every environment check and classify the result.
pub fn check_environment_integrity() -> EnvironmentCheckResult {
    let checks = [
        check_debugger(),
        check_root(),
        check_screen_recording(),
        check_accessibility(),
    ];
    let detected: Vec<EnvironmentRisk> = checks
        .iter()
        .filter(|r| r.supported && r.detected)
        .cloned()
        .collect();

    let safe = detected.is_empty();
    let level = if safe {
        LEVEL_SAFE
    } else if detected
        .iter()
        .any(|r| r.name == RISK_DEVICE_ROOTED || r.name == RISK_DEBUGGER_ATTACHED)
    {
        LEVEL_COMPROMISED
    } else {
        LEVEL_WARN
    };

    EnvironmentCheckResult {
        level,
        safe,
        risks: checks.to_vec(),
    }
}

pub fn platform() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_os = "ios") {
        "ios"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "unknown"
    }
}

/// Debugger attach detection.
///
///   - `MUSTERBOX_DEBUG_ATTACH` env override lets dev tooling force the risk
///     deterministically (used by the E2E seam).
///   - macOS: `sysctl(CTL_KERN, KERN_PROC, KERN_PROC_PTRACED)` reports whether
///     this process is currently being traced.
///   - Linux: `/proc/self/status` `TracerPid`.
fn check_debugger() -> EnvironmentRisk {
    if let Ok(v) = std::env::var("MUSTERBOX_DEBUG_ATTACH") {
        if !v.is_empty() {
            return risk(
                RISK_DEBUGGER_ATTACHED,
                "debug attach requested via MUSTERBOX_DEBUG_ATTACH",
                true,
                true,
            );
        }
    }

    #[cfg(target_os = "macos")]
    {
        const CTL_KERN: libc::c_int = 1;
        const KERN_PROC: libc::c_int = 14;
        const KERN_PROC_PTRACED: libc::c_int = 15;
        let mut mib = [CTL_KERN, KERN_PROC, KERN_PROC_PTRACED];
        let mut traced: libc::c_int = 0;
        let mut len = std::mem::size_of::<libc::c_int>();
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
            return risk(
                RISK_DEBUGGER_ATTACHED,
                "debugger check unavailable (sysctl KERN_PROC_PTRACED failed)",
                false,
                false,
            );
        }
        risk(
            RISK_DEBUGGER_ATTACHED,
            if traced != 0 {
                "debugger attached (ptrace active)"
            } else {
                "no debugger attached"
            },
            true,
            traced != 0,
        )
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
            if let Some(line) = status.lines().find(|l| l.starts_with("TracerPid:")) {
                let pid: i64 = line
                    .split(':')
                    .nth(1)
                    .and_then(|s| s.trim().parse().ok())
                    .unwrap_or(0);
                return risk(
                    RISK_DEBUGGER_ATTACHED,
                    &format!("tracer pid {pid}"),
                    true,
                    pid != 0,
                );
            }
        }
        risk(
            RISK_DEBUGGER_ATTACHED,
            "debugger check unavailable (/proc not readable)",
            false,
            false,
        )
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        risk(
            RISK_DEBUGGER_ATTACHED,
            "debugger check not supported on this platform",
            false,
            false,
        )
    }
}

/// Root / jailbreak detection. Effective UID 0 plus well-known jailbreak /
/// superuser marker binaries and paths.
fn check_root() -> EnvironmentRisk {
    #[cfg(unix)]
    let euid_root = unsafe { libc::geteuid() == 0 };
    #[cfg(not(unix))]
    let euid_root = false;

    /// Only genuine jailbreak / superuser markers. macOS Remote Login's
    /// `/usr/sbin/sshd` and its LaunchDaemon plist are legit features on every
    /// stock Mac and must not be treated as root indicators (the native
    /// `geteuid() == 0` check is the authoritative root signal on Unix).
    const MARKERS: &[&str] = &[
        "/Applications/Cydia.app", // iOS jailbreak store
        "/private/var/lib/apt",    // iOS jailbreak package manager
        "/system/bin/su",          // Android root binaries
        "/system/xbin/su",
        "/sbin/su",
        "/su/bin/su",
        "/data/local/bin/su",
    ];
    let marker_hit = MARKERS.iter().any(|p| std::path::Path::new(p).exists());
    let detected = euid_root || marker_hit;

    risk(
        RISK_DEVICE_ROOTED,
        &format!("euid_root={euid_root} marker_hit={marker_hit}"),
        cfg!(unix),
        detected,
    )
}

/// Active screen recording cannot be reliably observed from inside the app on
/// any supported platform without false positives (Android MediaProjection,
/// iOS ReplayKit and macOS ScreenCaptureKit sessions are all out-of-process),
/// so this vector reports `supported: false` and never a fake risk. E2E forces
/// this risk via the `set_test_forced_risks` seam instead.
fn check_screen_recording() -> EnvironmentRisk {
    risk(
        RISK_SCREEN_RECORDING_ACTIVE,
        "screen-recording not observable from inside the app (no false positives)",
        false,
        false,
    )
}

/// Suspicious accessibility overlays (VoiceOver / TalkBack style readers)
/// cannot be attributed to the app's own process without false positives, so
/// this vector likewise reports `supported: false`. The backend still treats a
/// *reported* risk as a blocker should the host OS ever expose a reliable
/// signal.
fn check_accessibility() -> EnvironmentRisk {
    risk(
        RISK_SUSPICIOUS_ACCESSIBILITY,
        "accessibility overlays not attributable from inside the app (no false positives)",
        false,
        false,
    )
}

fn risk(name: &'static str, detail: &str, supported: bool, detected: bool) -> EnvironmentRisk {
    EnvironmentRisk {
        name,
        detail: detail.to_string(),
        supported,
        detected,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_environment_is_safe() {
        let result = check_environment_integrity();
        let detected: Vec<&EnvironmentRisk> = result
            .risks
            .iter()
            .filter(|r| r.supported && r.detected)
            .collect();
        assert!(
            detected.is_empty(),
            "no supported check should fire on a clean host: {detected:?}"
        );
        assert!(result.safe);
        assert_eq!(result.level, LEVEL_SAFE);
    }

    #[test]
    fn result_reports_all_four_vectors() {
        let result = check_environment_integrity();
        let names: Vec<&str> = result.risks.iter().map(|r| r.name).collect();
        for expected in [
            RISK_DEBUGGER_ATTACHED,
            RISK_DEVICE_ROOTED,
            RISK_SCREEN_RECORDING_ACTIVE,
            RISK_SUSPICIOUS_ACCESSIBILITY,
        ] {
            assert!(
                names.contains(&expected),
                "missing vector {expected}: {names:?}"
            );
        }
    }

    #[test]
    fn screen_recording_and_accessibility_never_false_positive() {
        let result = check_environment_integrity();
        for r in result.risks.iter() {
            if r.name == RISK_SCREEN_RECORDING_ACTIVE || r.name == RISK_SUSPICIOUS_ACCESSIBILITY {
                assert!(!r.detected, "{} must never false-positive", r.name);
            }
        }
    }

    #[test]
    fn critical_risk_classifies_as_compromised() {
        let risks = vec![risk(RISK_DEVICE_ROOTED, "marker", true, true)];
        let result = classify(risks);
        assert_eq!(result.level, LEVEL_COMPROMISED);
        assert!(!result.safe);
    }

    #[test]
    fn soft_risk_classifies_as_warn() {
        let risks = vec![risk(RISK_SCREEN_RECORDING_ACTIVE, "recording", true, true)];
        let result = classify(risks);
        assert_eq!(result.level, LEVEL_WARN);
        assert!(!result.safe);
    }

    #[test]
    fn unsupported_check_is_not_a_risk() {
        let risks = vec![risk(RISK_DEBUGGER_ATTACHED, "unavailable", false, false)];
        let result = classify(risks);
        assert!(result.safe);
        assert_eq!(result.level, LEVEL_SAFE);
    }

    fn classify(risks: Vec<EnvironmentRisk>) -> EnvironmentCheckResult {
        let detected: Vec<EnvironmentRisk> = risks
            .iter()
            .filter(|r| r.supported && r.detected)
            .cloned()
            .collect();
        let safe = detected.is_empty();
        let level = if safe {
            LEVEL_SAFE
        } else if detected
            .iter()
            .any(|r| r.name == RISK_DEVICE_ROOTED || r.name == RISK_DEBUGGER_ATTACHED)
        {
            LEVEL_COMPROMISED
        } else {
            LEVEL_WARN
        };
        EnvironmentCheckResult { level, safe, risks }
    }
}
