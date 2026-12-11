//! A file communicated as a thread of its own. It is refused, signed in and
//! its room opened as a Communicate is. Then the file is read, each chart
//! drawn and each picture it names read and put on the homeserver, all
//! before anything is posted, so that a refusal leaves the room as it was.
//! Then the communication is posted as the thread's root and kept, and the
//! file's parts are posted inside that thread in the order written, each
//! after the one before it. A part that fails once the root is posted is
//! reported and the rest go on; a room overheard, or not surveyed, takes
//! none of the rest.

use signal_communication_nexus::{
    EventId, FileCommunication, FilePath, MatrixThread, Refusal, ReplyTo, Text, ThreadRoom,
    ThreadRoot, Unloaded_Data,
};

use crate::carried::Carried;
use crate::carrying::{Begun, Signing as _, Uncarried};
use crate::configuring::Bounding as _;
use crate::emission::{
    Caption, Draw_Data, Drawing_Data, Extend_Data, Extending_Data, Load_Data, Loading_Data,
    OpenRoom_Data, Opening_Data, Picture, Post_Data, Posting_Data, Show_Data, Showing_Data,
    SignIn_Data, Signing_Data, Survey_Data, Surveying_Data, Upload_Data, Uploading_Data,
};
use crate::nexus::{Locking as _, Nexus};
use crate::parting::{Part, Parting as _};
use crate::surveying::Surveying as _;

/// A part of the file ready to be posted: its text, or its picture on the
/// homeserver and the caption it is shown with.
enum Prepared {
    Written(Text),
    Shown(Picture, Caption),
}

/// A file communicated, one at a time with every Communicate.
pub trait Unfolding {
    /// The root's event id: what the living answers in the thread.
    fn unfold(&self, file: &FileCommunication) -> Result<EventId, Uncarried>;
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
            Loading_Data::Loaded(text) => Ok(text),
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
            bounds: begun.ready.bounds(),
        })
        .carried(&self.translator)?
        {
            Uploading_Data::Uploaded(picture) => Ok(picture),
            Uploading_Data::Unloaded(diagnostic) => Err(Refusal::Unloaded(Unloaded_Data {
                file_path,
                diagnostic,
            })
            .into()),
            Uploading_Data::Unuploaded(failure) => {
                self.forget_refused(&begun.session, &failure);
                Err(Refusal::Undrawn(failure).into())
            }
        }
    }
}

impl<Translator> Nexus<Translator>
where
    SignIn_Data: Carried<Translator, Outcome = Signing_Data>,
    Extend_Data: Carried<Translator, Outcome = Extending_Data>,
    Show_Data: Carried<Translator, Outcome = Showing_Data>,
{
    /// One part of `file` posted inside the thread, after the one `thread`
    /// replies to: the event it was posted as. A part that is not posted is
    /// reported, and is none.
    fn extended(
        &self,
        begun: &Begun,
        part: Prepared,
        thread: &MatrixThread,
        file: &FilePath,
    ) -> Option<EventId> {
        let posted = match part {
            Prepared::Written(text) => (Extend_Data {
                session: begun.session.clone(),
                room_id: begun.room_id.clone(),
                text,
                matrix_thread: thread.clone(),
                matrix_client: begun.ready.matrix_client.clone(),
                bounds: begun.ready.bounds(),
            })
            .carried(&self.translator)
            .map(|extending| match extending {
                Extending_Data::Extended(event_id) => Ok(event_id),
                Extending_Data::Unextended(failure) => Err(failure),
            }),
            Prepared::Shown(picture, caption) => (Show_Data {
                session: begun.session.clone(),
                room_id: begun.room_id.clone(),
                picture,
                caption,
                matrix_thread_option: Some(thread.clone()),
                matrix_client: begun.ready.matrix_client.clone(),
                bounds: begun.ready.bounds(),
            })
            .carried(&self.translator)
            .map(|showing| match showing {
                Showing_Data::Shown(event_id) => Ok(event_id),
                Showing_Data::Unshown(failure) => Err(failure),
            }),
        };
        match posted {
            Ok(Ok(event_id)) => Some(event_id),
            Ok(Err(failure)) => {
                self.forget_refused(&begun.session, &failure);
                eprintln!(
                    "Communication Nexus could not post a part of {}: {failure:?}",
                    file.0
                );
                None
            }
            Err(unobserved) => {
                eprintln!(
                    "Communication Nexus could not post a part of {}: {unobserved:?}",
                    file.0
                );
                None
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
    Show_Data: Carried<Translator, Outcome = Showing_Data>,
    Load_Data: Carried<Translator, Outcome = Loading_Data>,
    Upload_Data: Carried<Translator, Outcome = Uploading_Data>,
    Extend_Data: Carried<Translator, Outcome = Extending_Data>,
{
    fn unfold(&self, file: &FileCommunication) -> Result<EventId, Uncarried> {
        let communication = &file.communication;
        let _serial = self.serial.locked();
        let begun = self.begun(&communication.faculty, None)?;
        let text = self.loaded(&file.file_path)?;
        let mut prepared = Vec::new();
        for part in text.parts(&file.file_path) {
            prepared.push(match part {
                Part::Written(text) => Prepared::Written(text),
                Part::Charted(chart) => Prepared::Shown(
                    self.drawn(&begun, chart)?,
                    Caption(communication.subject.0.clone()),
                ),
                Part::Pictured(file_path, caption) => {
                    Prepared::Shown(self.uploaded(&begun, file_path)?, caption)
                }
            });
        }
        let root = self.rooted(&begun, communication, communication.text.clone(), None)?;
        let mut thread = MatrixThread {
            thread_room: ThreadRoom(begun.room_id.0.clone()),
            thread_root: ThreadRoot(root.0.clone()),
            reply_to: ReplyTo(root.0.clone()),
        };
        for part in prepared {
            if let Err(uncarried) = self.surveyed(&begun.ready, &begun.session, &begun.room_id) {
                eprintln!(
                    "Communication Nexus posts no more of {}: {uncarried:?}",
                    file.file_path.0
                );
                break;
            }
            if let Some(event_id) = self.extended(&begun, part, &thread, &file.file_path) {
                thread.reply_to = ReplyTo(event_id.0);
            }
        }
        Ok(root)
    }
}
