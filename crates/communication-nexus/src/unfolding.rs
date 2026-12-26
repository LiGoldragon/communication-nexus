//! A file communicated as a thread of its own. It is refused, signed in and
//! its room opened as a Communicate is. Then the file is read, each chart
//! drawn and each picture it names read and put on the homeserver, all
//! before anything is posted, so that a refusal leaves the room as it was.
//! Then the communication is posted as the thread's root, and the file's
//! parts inside that thread in the order written, each after the one before
//! it. The first that does not go up ends it.

use signal_communication_nexus::{
    Communication, FileCommunication, FilePath, MessageReference, Refusal, Text, Unloaded_Data,
};

use crate::carried::Carried;
use crate::carrying::{Begun, Destination, Heading as _, Signing as _, Thing, Uncarried};
use crate::configuring::Timing as _;
use crate::emission::{
    Caption, Content, Draw_Data, Drawing_Data, Load_Data, Loading_Data, OpenRoom_Data,
    Opening_Data, Picture, Post_Data, Posting_Data, Shown_Data, SignIn_Data, Signing_Data,
    Survey_Data, Surveying_Data, Upload_Data, Uploading_Data,
};
use crate::nexus::Nexus;
use crate::parting::{Part, Parting as _};

/// A file communicated under the caller's serial lock.
pub(crate) trait Unfolding {
    /// The reference of the thread's root, not of its last part.
    fn unfold(&self, file: &FileCommunication) -> Result<MessageReference, Uncarried>;
}

impl<Translator> Nexus<Translator>
where
    SignIn_Data: Carried<Translator, Outcome = Signing_Data>,
    Load_Data: Carried<Translator, Outcome = Loading_Data>,
    Upload_Data: Carried<Translator, Outcome = Uploading_Data>,
{
    /// The file's text. A file that cannot be read refuses the whole,
    /// before anything is posted.
    fn loaded(&self, file_path: &FilePath) -> Result<Text, Uncarried> {
        match (Load_Data {
            file_path: file_path.clone(),
        })
        .carried(&self.translator)?
        {
            Loading_Data::Text(text) => Ok(text),
            Loading_Data::Unloaded(diagnostic) => Err(Refusal::Unloaded(Unloaded_Data {
                file_path: file_path.clone(),
                diagnostic,
            })
            .into()),
        }
    }

    /// A picture the file names, read and put on the homeserver. A picture
    /// that cannot be read refuses the whole as unloaded, and one the
    /// homeserver does not take as undrawn, before anything is posted.
    fn uploaded(&self, begun: &Begun, file_path: FilePath) -> Result<Picture, Uncarried> {
        match (Upload_Data {
            session: begun.session.clone(),
            file_path: file_path.clone(),
            matrix_client: begun.ready.matrix_client.clone(),
            timeout: begun.ready.timeout(),
        })
        .carried(&self.translator)?
        {
            Uploading_Data::Picture(picture) => Ok(picture),
            Uploading_Data::Unloaded(diagnostic) => Err(Refusal::Unloaded(Unloaded_Data {
                file_path,
                diagnostic,
            })
            .into()),
            Uploading_Data::Failure(failure) => {
                self.forget_refused(&begun.session, &failure);
                Err(Refusal::Undrawn(failure).into())
            }
        }
    }
}

impl<Translator> Unfolding for Nexus<Translator>
where
    SignIn_Data: Carried<Translator, Outcome = Signing_Data>,
    OpenRoom_Data: Carried<Translator, Outcome = Opening_Data>,
    Survey_Data: Carried<Translator, Outcome = Surveying_Data>,
    Draw_Data: Carried<Translator, Outcome = Drawing_Data>,
    Post_Data: Carried<Translator, Outcome = Posting_Data>,
    Load_Data: Carried<Translator, Outcome = Loading_Data>,
    Upload_Data: Carried<Translator, Outcome = Uploading_Data>,
{
    fn unfold(&self, file: &FileCommunication) -> Result<MessageReference, Uncarried> {
        let Communication {
            faculty,
            subject,
            text,
        } = &file.communication;
        let begun = self.begun(faculty, None)?;
        let parts = self.loaded(&file.file_path)?.parts(&file.file_path);
        let mut contents = Vec::from_iter(text.clone().headed(Some(subject)));
        for part in parts {
            contents.extend(match part {
                Part::Written(text) => text.headed(None),
                Part::Charted(chart) => Some(Content::Shown(Shown_Data {
                    picture: self.drawn(&begun, chart)?,
                    caption: Caption(subject.0.clone()),
                })),
                Part::Pictured(file_path, caption) => Some(Content::Shown(Shown_Data {
                    picture: self.uploaded(&begun, file_path)?,
                    caption,
                })),
            });
        }
        let called = Some(begun.ready.living.clone());
        self.post(
            &begun,
            Thing {
                faculty,
                subject,
                contents,
                destination: Destination::NewThread,
                called,
                answered: None,
            },
        )
    }
}
