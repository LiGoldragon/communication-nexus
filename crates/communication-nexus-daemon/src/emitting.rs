//! The Nexus's side of its emissions: each one a typed value, sent to its
//! paired translator process on the emission lane, and its outcome read
//! back. What the translator does with it is the translator's; the Nexus
//! knows only the value it sent and the value it was answered with, or that
//! the emission went unobserved.

use communication_nexus::Carried;
use communication_nexus::emission::{
    Deliver_Data, Delivering_Data, Draw_Data, Drawing_Data, Emission, Extend_Data, Extending_Data,
    FetchPicture_Data, Hearing_Data, Listen_Data, Load_Data, Loading_Data, OpenRoom_Data,
    Opening_Data, Outcome, PictureFetching_Data, Post_Data, PostReading_Data, Posting_Data,
    ReadPost_Data, Show_Data, Showing_Data, SignIn_Data, Signing_Data, Survey_Data, Surveying_Data,
    Upload_Data, Uploading_Data,
};
use nexus_exchange::ValidAdmission;
use nexus_serving::{EmissionLane, Emitting as _, Unobserved};

/// The translator process the Nexus is paired with, as the Nexus reaches
/// it: the emission lane to its public socket, and the admission every
/// emission frame is written and read within.
pub struct PairedTranslator {
    pub lane: EmissionLane,
    pub admission: ValidAdmission,
}

/// The outcome one emission is answered with, taken from the outcome the
/// translator sent; the outcome of another emission is no answer to it.
pub trait Answered: Sized {
    fn answered(outcome: Outcome) -> Option<Self>;
}

impl Answered for Signing_Data {
    fn answered(outcome: Outcome) -> Option<Self> {
        match outcome {
            Outcome::Signing(signing) => Some(signing),
            _ => None,
        }
    }
}

impl Answered for Opening_Data {
    fn answered(outcome: Outcome) -> Option<Self> {
        match outcome {
            Outcome::Opening(opening) => Some(opening),
            _ => None,
        }
    }
}

impl Answered for Surveying_Data {
    fn answered(outcome: Outcome) -> Option<Self> {
        match outcome {
            Outcome::Surveying(surveying) => Some(surveying),
            _ => None,
        }
    }
}

impl Answered for Drawing_Data {
    fn answered(outcome: Outcome) -> Option<Self> {
        match outcome {
            Outcome::Drawing(drawing) => Some(drawing),
            _ => None,
        }
    }
}

impl Answered for Showing_Data {
    fn answered(outcome: Outcome) -> Option<Self> {
        match outcome {
            Outcome::Showing(showing) => Some(showing),
            _ => None,
        }
    }
}

impl Answered for Posting_Data {
    fn answered(outcome: Outcome) -> Option<Self> {
        match outcome {
            Outcome::Posting(posting) => Some(posting),
            _ => None,
        }
    }
}

impl Answered for Hearing_Data {
    fn answered(outcome: Outcome) -> Option<Self> {
        match outcome {
            Outcome::Hearing(hearing) => Some(hearing),
            _ => None,
        }
    }
}

impl Answered for Delivering_Data {
    fn answered(outcome: Outcome) -> Option<Self> {
        match outcome {
            Outcome::Delivering(delivering) => Some(delivering),
            _ => None,
        }
    }
}

impl Answered for Loading_Data {
    fn answered(outcome: Outcome) -> Option<Self> {
        match outcome {
            Outcome::Loading(loading) => Some(loading),
            _ => None,
        }
    }
}

impl Answered for Uploading_Data {
    fn answered(outcome: Outcome) -> Option<Self> {
        match outcome {
            Outcome::Uploading(uploading) => Some(uploading),
            _ => None,
        }
    }
}

impl Answered for Extending_Data {
    fn answered(outcome: Outcome) -> Option<Self> {
        match outcome {
            Outcome::Extending(extending) => Some(extending),
            _ => None,
        }
    }
}

pub trait Carrying {
    /// Sends one emission and reads back the outcome it is answered with. A
    /// lane that fails is the `Unobserved` it failed as; an outcome of
    /// another emission is one the emission's answer was never read from, so
    /// the lane went unanswered.
    fn carry<Answer: Answered>(&self, emission: Emission) -> Result<Answer, Unobserved>;
}

impl Carrying for PairedTranslator {
    fn carry<Answer: Answered>(&self, emission: Emission) -> Result<Answer, Unobserved> {
        let ValidAdmission {
            deadline,
            frame_capacity,
            ..
        } = self.admission;
        let outcome: Outcome = self
            .lane
            .emit::<_, Outcome>(&emission, deadline, frame_capacity)?;
        Answer::answered(outcome).ok_or(Unobserved::Unanswered)
    }
}

/// Each emission's outcome is the translator's answer as it came, or the
/// `Unobserved` the emission went unobserved as.
impl Carried<PairedTranslator> for SignIn_Data {
    fn carried(&self, translator: &PairedTranslator) -> Result<Signing_Data, Unobserved> {
        translator.carry(Emission::SignIn(self.clone()))
    }
}

impl Carried<PairedTranslator> for OpenRoom_Data {
    fn carried(&self, translator: &PairedTranslator) -> Result<Opening_Data, Unobserved> {
        translator.carry(Emission::OpenRoom(self.clone()))
    }
}

impl Carried<PairedTranslator> for Survey_Data {
    fn carried(&self, translator: &PairedTranslator) -> Result<Surveying_Data, Unobserved> {
        translator.carry(Emission::Survey(self.clone()))
    }
}

impl Carried<PairedTranslator> for Draw_Data {
    fn carried(&self, translator: &PairedTranslator) -> Result<Drawing_Data, Unobserved> {
        translator.carry(Emission::Draw(self.clone()))
    }
}

impl Carried<PairedTranslator> for Show_Data {
    fn carried(&self, translator: &PairedTranslator) -> Result<Showing_Data, Unobserved> {
        translator.carry(Emission::Show(self.clone()))
    }
}

impl Carried<PairedTranslator> for Post_Data {
    fn carried(&self, translator: &PairedTranslator) -> Result<Posting_Data, Unobserved> {
        translator.carry(Emission::Post(self.clone()))
    }
}

impl Carried<PairedTranslator> for Listen_Data {
    fn carried(&self, translator: &PairedTranslator) -> Result<Hearing_Data, Unobserved> {
        translator.carry(Emission::Listen(self.clone()))
    }
}

impl Carried<PairedTranslator> for Deliver_Data {
    fn carried(&self, translator: &PairedTranslator) -> Result<Delivering_Data, Unobserved> {
        translator.carry(Emission::Deliver(self.clone()))
    }
}

impl Carried<PairedTranslator> for Load_Data {
    fn carried(&self, translator: &PairedTranslator) -> Result<Loading_Data, Unobserved> {
        translator.carry(Emission::Load(self.clone()))
    }
}

impl Carried<PairedTranslator> for Upload_Data {
    fn carried(&self, translator: &PairedTranslator) -> Result<Uploading_Data, Unobserved> {
        translator.carry(Emission::Upload(self.clone()))
    }
}

impl Carried<PairedTranslator> for Extend_Data {
    fn carried(&self, translator: &PairedTranslator) -> Result<Extending_Data, Unobserved> {
        translator.carry(Emission::Extend(self.clone()))
    }
}

impl Answered for PostReading_Data {
    fn answered(outcome: Outcome) -> Option<Self> {
        match outcome {
            Outcome::PostReading(reading) => Some(reading),
            _ => None,
        }
    }
}

impl Carried<PairedTranslator> for ReadPost_Data {
    fn carried(&self, translator: &PairedTranslator) -> Result<PostReading_Data, Unobserved> {
        translator.carry(Emission::ReadPost(self.clone()))
    }
}

impl Answered for PictureFetching_Data {
    fn answered(outcome: Outcome) -> Option<Self> {
        match outcome {
            Outcome::PictureFetching(fetching) => Some(fetching),
            _ => None,
        }
    }
}

impl Carried<PairedTranslator> for FetchPicture_Data {
    fn carried(&self, translator: &PairedTranslator) -> Result<PictureFetching_Data, Unobserved> {
        translator.carry(Emission::FetchPicture(self.clone()))
    }
}
