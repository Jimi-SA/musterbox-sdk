use serde::{Deserialize, Serialize};

/// A set of capabilities supported by an SDK instance.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CapabilitySet {
    /// Protocol versions supported by this SDK.
    pub protocol_versions: Vec<String>,

    /// Message categories supported.
    pub categories: Vec<String>,

    /// Features supported (e.g., "streaming", "batching", "compression").
    pub features: Vec<String>,

    /// Extensions supported.
    pub extensions: Vec<String>,
}

impl CapabilitySet {
    /// Creates an empty capability set.
    pub fn empty() -> Self {
        Self {
            protocol_versions: Vec::new(),
            categories: Vec::new(),
            features: Vec::new(),
            extensions: Vec::new(),
        }
    }

    /// Creates a capability set with the given protocol version.
    pub fn with_protocol_version(version: impl Into<String>) -> Self {
        Self {
            protocol_versions: vec![version.into()],
            categories: Vec::new(),
            features: Vec::new(),
            extensions: Vec::new(),
        }
    }

    /// Checks if this capability set is compatible with another.
    pub fn is_compatible_with(&self, other: &CapabilitySet) -> bool {
        // Check if we share at least one protocol version
        let has_common_version = self
            .protocol_versions
            .iter()
            .any(|v| other.protocol_versions.contains(v));

        // Check if all categories in other are supported by us
        let has_required_categories = other
            .categories
            .iter()
            .all(|c| self.categories.contains(c));

        has_common_version && has_required_categories
    }
}

/// An offer to establish compatibility between two SDK instances.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompatibilityOffer {
    /// Protocol version offered.
    pub protocol_version: String,

    /// Capabilities offered by the sender.
    pub capabilities: CapabilitySet,

    /// Optional constraints on the offer.
    pub constraints: Vec<String>,
}

impl CompatibilityOffer {
    /// Creates a new compatibility offer.
    pub fn new(protocol_version: impl Into<String>, capabilities: CapabilitySet) -> Self {
        Self {
            protocol_version: protocol_version.into(),
            capabilities,
            constraints: Vec::new(),
        }
    }
}

/// The outcome of a compatibility negotiation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CompatibilityDecision {
    /// Full compatibility established.
    Compatible {
        /// The negotiated protocol version.
        negotiated_version: String,
        /// Shared capabilities.
        shared_capabilities: CapabilitySet,
    },
    /// Partial compatibility with fallback.
    PartiallyCompatible {
        /// The fallback protocol version.
        fallback_version: String,
        /// Capabilities that are compatible.
        compatible_capabilities: CapabilitySet,
        /// Capabilities that are not compatible.
        incompatible_capabilities: Vec<String>,
    },
    /// No compatibility.
    Incompatible {
        /// Reason for incompatibility.
        reason: String,
        /// Supported versions from the remote.
        supported_versions: Vec<String>,
    },
}

impl CompatibilityDecision {
    /// Returns true if this decision represents full compatibility.
    pub fn is_compatible(&self) -> bool {
        matches!(self, CompatibilityDecision::Compatible { .. })
    }

    /// Returns true if this decision represents any level of compatibility.
    pub fn is_partially_compatible(&self) -> bool {
        matches!(
            self,
            CompatibilityDecision::Compatible { .. }
                | CompatibilityDecision::PartiallyCompatible { .. }
        )
    }
}

/// Maximum number of protocol versions that can be offered in a negotiation.
pub const MAX_OFFERED_VERSIONS: usize = 16;

/// Maximum number of constraints that can be included in an offer.
pub const MAX_CONSTRAINTS: usize = 32;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_capability_set_empty() {
        let cap = CapabilitySet::empty();
        assert!(cap.protocol_versions.is_empty());
        assert!(cap.categories.is_empty());
    }

    #[test]
    fn test_capability_set_with_version() {
        let cap = CapabilitySet::with_protocol_version("1.0");
        assert_eq!(cap.protocol_versions.len(), 1);
        assert_eq!(cap.protocol_versions[0], "1.0");
    }

    #[test]
    fn test_compatibility_check() {
        let mut a = CapabilitySet::empty();
        a.protocol_versions.push("1.0".to_string());
        a.categories.push("command".to_string());

        let mut b = CapabilitySet::empty();
        b.protocol_versions.push("1.0".to_string());
        b.categories.push("command".to_string());

        assert!(a.is_compatible_with(&b));
    }

    #[test]
    fn test_incompatible_versions() {
        let mut a = CapabilitySet::empty();
        a.protocol_versions.push("1.0".to_string());

        let mut b = CapabilitySet::empty();
        b.protocol_versions.push("2.0".to_string());

        assert!(!a.is_compatible_with(&b));
    }

    #[test]
    fn test_incompatible_categories() {
        let mut a = CapabilitySet::empty();
        a.protocol_versions.push("1.0".to_string());
        a.categories.push("command".to_string());

        let mut b = CapabilitySet::empty();
        b.protocol_versions.push("1.0".to_string());
        b.categories.push("event".to_string());

        assert!(!a.is_compatible_with(&b));
    }

    #[test]
    fn test_compatibility_decision_compatible() {
        let decision = CompatibilityDecision::Compatible {
            negotiated_version: "1.0".to_string(),
            shared_capabilities: CapabilitySet::empty(),
        };
        assert!(decision.is_compatible());
        assert!(decision.is_partially_compatible());
    }

    #[test]
    fn test_compatibility_decision_partially_compatible() {
        let decision = CompatibilityDecision::PartiallyCompatible {
            fallback_version: "1.0".to_string(),
            compatible_capabilities: CapabilitySet::empty(),
            incompatible_capabilities: vec!["batching".to_string()],
        };
        assert!(!decision.is_compatible());
        assert!(decision.is_partially_compatible());
    }

    #[test]
    fn test_compatibility_decision_incompatible() {
        let decision = CompatibilityDecision::Incompatible {
            reason: "No common versions".to_string(),
            supported_versions: vec!["2.0".to_string()],
        };
        assert!(!decision.is_compatible());
        assert!(!decision.is_partially_compatible());
    }

    #[test]
    fn test_compatibility_offer() {
        let offer =
            CompatibilityOffer::new("1.0", CapabilitySet::with_protocol_version("1.0"));
        assert_eq!(offer.protocol_version, "1.0");
        assert!(offer.constraints.is_empty());
    }

    #[test]
    fn test_max_constants() {
        assert_eq!(MAX_OFFERED_VERSIONS, 16);
        assert_eq!(MAX_CONSTRAINTS, 32);
    }
}