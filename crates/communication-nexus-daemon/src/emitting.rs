//! The Nexus's side of its emissions: each one a typed value, sent to its
//! paired translator process on the emission lane, and its outcome read
//! back. What the translator does with it is the translator's; the Nexus
//! knows only the value it sent and the value it was answered with, or that
//! the lane failed. An emission carrying a session is never written into a
//! failure: it is named by its kind alone.

use communication_nexus::emission::{
    Deliver_Data, Delivering_Data, Draw_Data, Drawing_Data, Emission, Emittable, Hearing_Data,
    Listen_Data, OpenRoom_Data, Opening_Data, Outcome, Post_Data, Posting_Data, Show_Data,
    Showing_Data, SignIn_Data, Signing_Data, Survey_Data, Surveying_Data,
};
use nexus_exchange::ValidAdmission;
use nexus_serving::{EmissionLane, Emitting as _, LaneFailing, LaneFailure, LaneFault};

/// The translator process the Nexus is paired with, as the Nexus reaches
/// it: the emission lane to its public socket, and the admission every
/// emission frame is written and read within.
pub struct PairedTranslator {
    pub lane: EmissionLane,
    pub admission: ValidAdmission,
}

/// The outcome one emission is answered with, taken from the outcome the
/// translator sent, a failed lane among them; any other outcome is handed
/// back.
pub trait Answered: LaneFailing + Sized {
    fn answered(outcome: Outcome) -> Result<Self, Outcome>;
}

impl Answered for Signing_Data {
    fn answered(outcome: Outcome) -> Result<Self, Outcome> {
        match outcome {
            Outcome::Signing(signing) => Ok(signing),
            Outcome::LaneFailed(lane_failure) => Ok(Self::lane_failed(lane_failure)),
            other => Err(other),
        }
    }
}

impl Answered for Opening_Data {
    fn answered(outcome: Outcome) -> Result<Self, Outcome> {
        match outcome {
            Outcome::Opening(opening) => Ok(opening),
            Outcome::LaneFailed(lane_failure) => Ok(Self::lane_failed(lane_failure)),
            other => Err(other),
        }
    }
}

impl Answered for Surveying_Data {
    fn answered(outcome: Outcome) -> Result<Self, Outcome> {
        match outcome {
            Outcome::Surveying(surveying) => Ok(surveying),
            Outcome::LaneFailed(lane_failure) => Ok(Self::lane_failed(lane_failure)),
            other => Err(other),
        }
    }
}

impl Answered for Drawing_Data {
    fn answered(outcome: Outcome) -> Result<Self, Outcome> {
        match outcome {
            Outcome::Drawing(drawing) => Ok(drawing),
            Outcome::LaneFailed(lane_failure) => Ok(Self::lane_failed(lane_failure)),
            other => Err(other),
        }
    }
}

impl Answered for Showing_Data {
    fn answered(outcome: Outcome) -> Result<Self, Outcome> {
        match outcome {
            Outcome::Showing(showing) => Ok(showing),
            Outcome::LaneFailed(lane_failure) => Ok(Self::lane_failed(lane_failure)),
            other => Err(other),
        }
    }
}

impl Answered for Posting_Data {
    fn answered(outcome: Outcome) -> Result<Self, Outcome> {
        match outcome {
            Outcome::Posting(posting) => Ok(posting),
            Outcome::LaneFailed(lane_failure) => Ok(Self::lane_failed(lane_failure)),
            other => Err(other),
        }
    }
}

impl Answered for Hearing_Data {
    fn answered(outcome: Outcome) -> Result<Self, Outcome> {
        match outcome {
            Outcome::Hearing(hearing) => Ok(hearing),
            Outcome::LaneFailed(lane_failure) => Ok(Self::lane_failed(lane_failure)),
            other => Err(other),
        }
    }
}

impl Answered for Delivering_Data {
    fn answered(outcome: Outcome) -> Result<Self, Outcome> {
        match outcome {
            Outcome::Delivering(delivering) => Ok(delivering),
            Outcome::LaneFailed(lane_failure) => Ok(Self::lane_failed(lane_failure)),
            other => Err(other),
        }
    }
}

/// The name of an emission's or an outcome's kind, which carries none of
/// its values: a session's token never reaches a failure's text.
pub trait Naming {
    fn kind(&self) -> &'static str;
}

impl Naming for Emission {
    fn kind(&self) -> &'static str {
        match self {
            Emission::SignIn(_) => "SignIn",
            Emission::OpenRoom(_) => "OpenRoom",
            Emission::Survey(_) => "Survey",
            Emission::Draw(_) => "Draw",
            Emission::Post(_) => "Post",
            Emission::Show(_) => "Show",
            Emission::Listen(_) => "Listen",
            Emission::Deliver(_) => "Deliver",
        }
    }
}

impl Naming for Outcome {
    fn kind(&self) -> &'static str {
        match self {
            Outcome::Signing(_) => "Signing",
            Outcome::Opening(_) => "Opening",
            Outcome::Surveying(_) => "Surveying",
            Outcome::Drawing(_) => "Drawing",
            Outcome::Posting(_) => "Posting",
            Outcome::Showing(_) => "Showing",
            Outcome::Hearing(_) => "Hearing",
            Outcome::Delivering(_) => "Delivering",
            Outcome::LaneFailed(_) => "LaneFailed",
        }
    }
}

pub trait Carrying {
    /// Sends one emission and reads back the outcome it is answered with. A
    /// lane that fails is the answer's own variant; an outcome of another
    /// emission is one the emission's answer was never read from, so the
    /// lane went unanswered.
    fn carry<Answer: Answered>(&self, emission: Emission) -> Answer;
}

impl Carrying for PairedTranslator {
    fn carry<Answer: Answered>(&self, emission: Emission) -> Answer {
        let ValidAdmission {
            deadline,
            frame_capacity,
            ..
        } = self.admission;
        let outcome: Outcome = self.lane.emit(&emission, deadline, frame_capacity);
        Answer::answered(outcome).unwrap_or_else(|other| {
            Answer::lane_failed(LaneFailure::Unanswered(LaneFault(format!(
                "{} answered with {}",
                emission.kind(),
                other.kind()
            ))))
        })
    }
}

/// Each emission's outcome is the translator's answer as it came, or the
/// lane's failure, which the Nexus tells apart from every answer.
impl Emittable<PairedTranslator> for SignIn_Data {
    fn emit(&self, translator: &PairedTranslator) -> Signing_Data {
        translator.carry(Emission::SignIn(self.clone()))
    }
}

impl Emittable<PairedTranslator> for OpenRoom_Data {
    fn emit(&self, translator: &PairedTranslator) -> Opening_Data {
        translator.carry(Emission::OpenRoom(self.clone()))
    }
}

impl Emittable<PairedTranslator> for Survey_Data {
    fn emit(&self, translator: &PairedTranslator) -> Surveying_Data {
        translator.carry(Emission::Survey(self.clone()))
    }
}

impl Emittable<PairedTranslator> for Draw_Data {
    fn emit(&self, translator: &PairedTranslator) -> Drawing_Data {
        translator.carry(Emission::Draw(self.clone()))
    }
}

impl Emittable<PairedTranslator> for Show_Data {
    fn emit(&self, translator: &PairedTranslator) -> Showing_Data {
        translator.carry(Emission::Show(self.clone()))
    }
}

impl Emittable<PairedTranslator> for Post_Data {
    fn emit(&self, translator: &PairedTranslator) -> Posting_Data {
        translator.carry(Emission::Post(self.clone()))
    }
}

impl Emittable<PairedTranslator> for Listen_Data {
    fn emit(&self, translator: &PairedTranslator) -> Hearing_Data {
        translator.carry(Emission::Listen(self.clone()))
    }
}

impl Emittable<PairedTranslator> for Deliver_Data {
    fn emit(&self, translator: &PairedTranslator) -> Delivering_Data {
        translator.carry(Emission::Deliver(self.clone()))
    }
}
