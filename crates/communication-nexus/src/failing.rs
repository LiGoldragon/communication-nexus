//! A failed emission lane, told apart from every answer the translator
//! gives: each emission's outcome, and the outcome the lane carries, has
//! one variant of its own for it.
//!
//! Hand-written: Ethos names the trait, and an association's body is not
//! something it can generate.

use nexus_exchange::{LaneFailing, LaneFailure};

use crate::emission::{
    Delivering_Data, Drawing_Data, Hearing_Data, Opening_Data, Outcome, Posting_Data, Showing_Data,
    Signing_Data, Surveying_Data,
};

impl LaneFailing for Outcome {
    fn lane_failed(lane_failure: LaneFailure) -> Self {
        Self::LaneFailed(lane_failure)
    }
}

impl LaneFailing for Signing_Data {
    fn lane_failed(lane_failure: LaneFailure) -> Self {
        Self::LaneFailed(lane_failure)
    }
}

impl LaneFailing for Opening_Data {
    fn lane_failed(lane_failure: LaneFailure) -> Self {
        Self::LaneFailed(lane_failure)
    }
}

impl LaneFailing for Surveying_Data {
    fn lane_failed(lane_failure: LaneFailure) -> Self {
        Self::LaneFailed(lane_failure)
    }
}

impl LaneFailing for Drawing_Data {
    fn lane_failed(lane_failure: LaneFailure) -> Self {
        Self::LaneFailed(lane_failure)
    }
}

impl LaneFailing for Showing_Data {
    fn lane_failed(lane_failure: LaneFailure) -> Self {
        Self::LaneFailed(lane_failure)
    }
}

impl LaneFailing for Posting_Data {
    fn lane_failed(lane_failure: LaneFailure) -> Self {
        Self::LaneFailed(lane_failure)
    }
}

impl LaneFailing for Hearing_Data {
    fn lane_failed(lane_failure: LaneFailure) -> Self {
        Self::LaneFailed(lane_failure)
    }
}

impl LaneFailing for Delivering_Data {
    fn lane_failed(lane_failure: LaneFailure) -> Self {
        Self::LaneFailed(lane_failure)
    }
}
