//! Intake tuning is read at each call. The default is data packaged with the
//! emission; a place can supply a replacement without restarting either end.

use std::io::ErrorKind;

use signal_communication_nexus::{Diagnostic, MatrixFailure};
use translator::Worded as _;

use crate::EmptyCheckpoint;
use crate::generated::programs::IntakeSettings;

impl IntakeSettings {
    // Leave headroom for the capture and the serialized typed answer.
    const WIRE_BYTES: usize = signal::MAXIMUM_SIGNAL_BYTES / 2;

    pub(crate) fn held() -> Result<Self, MatrixFailure> {
        let unreadable = |words: String| {
            MatrixFailure::Unintelligible(Diagnostic(format!("intake settings: {words}")))
        };
        let text = match std::fs::read_to_string("intake.datom") {
            Ok(text) => text.into(),
            Err(error) if error.kind() == ErrorKind::NotFound => {
                std::borrow::Cow::Borrowed(include_str!("../intake.datom"))
            }
            Err(error) => return Err(unreadable(error.to_string())),
        };
        let held = Self::read(text.trim()).map_err(|error| unreadable(error.word()))?;
        if held.sync_limit.0 <= 0
            || !usize::try_from(held.part_bytes.0)
                .is_ok_and(|bytes| (1..=Self::WIRE_BYTES).contains(&bytes))
            || held.empty_syncs.0 <= 0
        {
            return Err(unreadable(
                "expected positive events, bounded bytes, and positive empty-sync count".into(),
            ));
        }
        Ok(held)
    }

    pub(crate) fn limit(&self, request: &mut serde_json::Value) {
        request["sync_limit"] = self.sync_limit.0.into();
        request["part_bytes"] = self.part_bytes.0.into();
        request["wire_bytes"] = Self::WIRE_BYTES.into();
    }

    pub(crate) fn checkpoint(&self) -> EmptyCheckpoint {
        EmptyCheckpoint(self.empty_syncs.0)
    }
}
