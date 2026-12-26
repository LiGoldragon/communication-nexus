//! Who can read what the room is sent, read once for each thing
//! communicated, before its first message goes up: the machine posts to the
//! living alone. A room whose members, joined or invited, hold anyone besides
//! the machine and the living, or which lets anyone join it or read its
//! history, is overheard, and nothing is sent into it; nor into one that he
//! is not in. What is read is the room as it was a moment before the post;
//! Matrix offers no send that holds only while the room is unchanged.

use signal_communication_nexus::{Overhearer, Refusal, UserId};

use meta_signal_communication_nexus::Living;

use crate::carried::Carried;
use crate::carrying::{Begun, Signing as _, Uncarried};
use crate::configuring::Timing as _;
use crate::emission::{Access, Audience, SignIn_Data, Signing_Data, Survey_Data, Surveying_Data};
use crate::nexus::Nexus;

/// Who besides the machine and the living could read what a room is sent.
pub trait Overhearing {
    fn overhearers(&self, machine: &UserId, living: &Living) -> Vec<Overhearer>;
}

impl Overhearing for Audience {
    fn overhearers(&self, machine: &UserId, living: &Living) -> Vec<Overhearer> {
        let accounts = self
            .user_id_vector
            .iter()
            .filter(|user_id| *user_id != machine && user_id.0 != living.0)
            .cloned()
            .map(Overhearer::UserId);
        match self.access {
            Access::Closed => accounts.collect(),
            Access::Open => accounts.chain([Overhearer::Anyone]).collect(),
        }
    }
}

/// The room's audience read and judged before a post.
pub trait Surveying {
    /// Nothing when the room is the machine's and the living's alone; the
    /// refusal when anyone else could read it, when he is not in it, or when
    /// who is in it cannot be read; or that the survey went unobserved.
    fn surveyed(&self, begun: &Begun) -> Result<(), Uncarried>;
}

impl<Translator> Surveying for Nexus<Translator>
where
    SignIn_Data: Carried<Translator, Outcome = Signing_Data>,
    Survey_Data: Carried<Translator, Outcome = Surveying_Data>,
{
    fn surveyed(&self, begun: &Begun) -> Result<(), Uncarried> {
        let living = &begun.ready.living;
        match (Survey_Data {
            session: begun.session.clone(),
            room_id: begun.room_id.clone(),
            matrix_client: begun.ready.matrix_client.clone(),
            timeout: begun.ready.timeout(),
        })
        .carried(&self.translator)?
        {
            Surveying_Data::Audience(audience) => {
                let overhearers = audience.overhearers(&begun.session.user_id, living);
                if !overhearers.is_empty() {
                    return Err(Refusal::Overheard(overhearers).into());
                }
                if !audience
                    .user_id_vector
                    .iter()
                    .any(|user_id| user_id.0 == living.0)
                {
                    return Err(Refusal::LivingAbsent.into());
                }
                Ok(())
            }
            Surveying_Data::Failure(failure) => {
                self.forget_refused(&begun.session, &failure);
                Err(Refusal::Unsurveyed(failure).into())
            }
        }
    }
}
