//! The Nexus's end of an emission: the value sent to its translator, and
//! the outcome it is answered with, or that the emission went unobserved.
//!
//! Hand-written: the generated `Emittable` is the world's end, the
//! translator's; the Nexus's end sends it there.

use nexus::Unobserved;
use translator_contract::{CLASSIC_STOCK_LIMITS, Dialing as _, Socket};

use crate::emission::{
    Deliver_Data, Draw_Data, Emission, Emitted, FetchPicture_Data, Listen_Data, Load_Data,
    OpenRoom_Data, Outcome, Post_Data, ReadGap_Data, ReadPost_Data, SignIn_Data, Survey_Data,
    Upload_Data,
};

/// An emission carried to a translator. An emission that was not observed
/// answered nothing, and is the `Unobserved` it went unobserved as.
pub trait Carried<Translator>: Emitted {
    /// Sends this emission to `translator` and reads the outcome it is
    /// answered with.
    fn carried(&self, translator: &Translator) -> Result<Self::Outcome, Unobserved>;
}

/// Each emission said on the translator's socket. The outcome of another
/// emission is no answer to it.
macro_rules! carried {
    ($($emission:ident $request:ident $outcome:ident,)*) => {$(
        impl Carried<Socket> for $request {
            fn carried(&self, translator: &Socket) -> Result<Self::Outcome, Unobserved> {
                let emission = Emission::$emission(self.clone());
                match translator
                    .with_limits(CLASSIC_STOCK_LIMITS)
                    .ask::<Result<Outcome, Unobserved>>(&emission)
                    .flatten()?
                {
                    Outcome::$outcome(outcome) => Ok(outcome),
                    _ => Err(Unobserved::Unanswered),
                }
            }
        }
    )*};
}

carried! {
    SignIn SignIn_Data Signing,
    OpenRoom OpenRoom_Data Opening,
    Survey Survey_Data Surveying,
    Draw Draw_Data Drawing,
    Post Post_Data Posting,
    Listen Listen_Data Hearing,
    ReadGap ReadGap_Data GapReading,
    Deliver Deliver_Data Delivering,
    Load Load_Data Loading,
    Upload Upload_Data Uploading,
    ReadPost ReadPost_Data PostReading,
    FetchPicture FetchPicture_Data PictureFetching,
}
