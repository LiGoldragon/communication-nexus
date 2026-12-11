//! Who can read what the room is sent, read before every post, its text
//! and each picture alike: the machine posts to the living alone. A room
//! whose members, joined or invited, hold anyone besides the machine and the
//! living, or which lets anyone join it or read its history, is overheard,
//! and nothing is sent into it. What is read is the room as it was a moment
//! before the send; Matrix offers no send that holds only while the room is
//! unchanged.

use signal_communication_nexus::{Overhearer, Refusal, UserId};

use meta_signal_communication_nexus::Living;

use crate::carried::Carried;
use crate::carrying::{Signing as _, Uncarried};
use crate::configuring::Bounding as _;
use crate::emission::{
    Access, Audience, RoomId, Session, SignIn_Data, Signing_Data, Survey_Data, Surveying_Data,
};
use crate::generated::library::ReadyConfiguration;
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
            .map(Overhearer::Account);
        match self.access {
            Access::Closed => accounts.collect(),
            Access::Open => accounts.chain([Overhearer::Anyone]).collect(),
        }
    }
}

/// The room's audience read and judged before a send.
pub trait Surveying {
    /// Nothing when the room is the machine's and the living's alone; the
    /// refusal when anyone else could read it, or when who is in it cannot
    /// be read; or that the survey went unobserved.
    fn surveyed(
        &self,
        ready: &ReadyConfiguration,
        session: &Session,
        room_id: &RoomId,
    ) -> Result<(), Uncarried>;
}

impl<Translator> Surveying for Nexus<Translator>
where
    SignIn_Data: Carried<Translator, Outcome = Signing_Data>,
    Survey_Data: Carried<Translator, Outcome = Surveying_Data>,
{
    fn surveyed(
        &self,
        ready: &ReadyConfiguration,
        session: &Session,
        room_id: &RoomId,
    ) -> Result<(), Uncarried> {
        match (Survey_Data {
            session: session.clone(),
            room_id: room_id.clone(),
            matrix_client: ready.matrix_client.clone(),
            bounds: ready.bounds(),
        })
        .carried(&self.translator)?
        {
            Surveying_Data::Surveyed(audience) => {
                let overhearers = audience.overhearers(&session.user_id, &ready.living);
                if overhearers.is_empty() {
                    Ok(())
                } else {
                    eprintln!(
                        "Communication Nexus sends nothing into {}: it could be read by {overhearers:?} besides the machine and the living",
                        room_id.0
                    );
                    Err(Refusal::Overheard(overhearers).into())
                }
            }
            Surveying_Data::Unsurveyed(failure) => {
                self.forget_refused(session, &failure);
                Err(Refusal::Unsurveyed(failure).into())
            }
        }
    }
}
