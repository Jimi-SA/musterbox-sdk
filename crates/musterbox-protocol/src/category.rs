//! Message categories — top-level envelope family classification.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Top-level message categories.
///
/// Each protocol message belongs to exactly one category.
/// The category identifies the envelope family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MessageCategory {
    /// A command is a request for the platform to perform something.
    Command,
    /// An event is a notification that something happened.
    Event,
    /// A response is the outcome of processing a command.
    Response,
    /// An acknowledgement confirms message receipt or processing status.
    Acknowledgement,
    /// An error describes a failure.
    Error,
    /// A control message manages protocol state.
    Control,
}

impl fmt::Display for MessageCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Command => write!(f, "command"),
            Self::Event => write!(f, "event"),
            Self::Response => write!(f, "response"),
            Self::Acknowledgement => write!(f, "acknowledgement"),
            Self::Error => write!(f, "error"),
            Self::Control => write!(f, "control"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_categories_serialize() {
        let cats = [
            MessageCategory::Command,
            MessageCategory::Event,
            MessageCategory::Response,
            MessageCategory::Acknowledgement,
            MessageCategory::Error,
            MessageCategory::Control,
        ];
        for cat in &cats {
            let json = serde_json::to_string(cat).unwrap();
            let parsed: MessageCategory = serde_json::from_str(&json).unwrap();
            assert_eq!(*cat, parsed);
        }
    }

    #[test]
    fn display_format() {
        assert_eq!(format!("{}", MessageCategory::Command), "command");
        assert_eq!(format!("{}", MessageCategory::Event), "event");
    }
}
