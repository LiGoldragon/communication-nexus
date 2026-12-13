//! The Thinking Machine names Matrix messages by issued references, not by
//! guessing how much of an event ID to copy.

use signal_communication_nexus::{EventId, MatrixThread, ReplyTo, ThreadRoom, ThreadRoot};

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

/// Canonical spellings, in increasing width, then byte order within each
/// width. A full width carries into a new width of all zeroes. The store
/// compares complete spellings: `0` and `00` name separate targets.
pub(crate) fn reference_spellings() -> impl Iterator<Item = String> {
    const DIGITS: &[u8] = b"0123456789abcdef";
    std::iter::successors(Some(vec![0; 1]), |previous| {
        let mut next = previous.clone();
        for digit in next.iter_mut().rev() {
            *digit += 1;
            if *digit < DIGITS.len() {
                return Some(next);
            }
            *digit = 0;
        }
        next.push(0);
        Some(next)
    })
    .map(|digits| {
        digits
            .into_iter()
            .map(|digit| char::from(DIGITS[digit]))
            .collect()
    })
}
