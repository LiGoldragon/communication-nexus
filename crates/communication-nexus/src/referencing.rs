//! The Thinking Machine names Matrix messages by their issued event-ID prefixes.

use signal_communication_nexus::{
    Diagnostic, EventId, MatrixThread, MessageReference, ReplyTo, ThreadRoom, ThreadRoot,
};

use crate::emission::RoomId;

/// The exact room, thread root, and event to answer. A new root is its own
/// reply target.
pub(crate) fn message_at(
    room: &RoomId,
    root: Option<&ThreadRoot>,
    event: &EventId,
) -> MatrixThread {
    MatrixThread {
        thread_room: ThreadRoom(room.0.clone()),
        thread_root: root.cloned().unwrap_or_else(|| ThreadRoot(event.0.clone())),
        reply_to: ReplyTo(event.0.clone()),
    }
}

/// Matrix event hashes are ASCII base64url. A collision lengthens the new
/// spelling, never a spelling already issued for a different post.
pub(crate) fn shortest_reference(
    event: &ReplyTo,
    mut held: impl FnMut(&str) -> bool,
) -> Result<MessageReference, Diagnostic> {
    const MINIMUM_PREFIX: usize = 4;
    let hash = event
        .0
        .strip_prefix('$')
        .filter(|hash| {
            hash.len() >= MINIMUM_PREFIX
                && hash
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        })
        .ok_or_else(|| Diagnostic("the Matrix event has no short hash reference".into()))?;
    (MINIMUM_PREFIX..=hash.len())
        .map(|width| &hash[..width])
        .find(|prefix| !held(prefix))
        .map(|prefix| MessageReference(prefix.to_owned()))
        .ok_or_else(|| Diagnostic("every prefix of the Matrix event is held".into()))
}
