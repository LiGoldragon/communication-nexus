//! Keep the answer on the translator side before it can be lost on its
//! return to the Nexus. One slot suffices: the Nexus keeps each terminal
//! event in Matrix before it requests the next. The place lock also covers
//! a retry from a Nexus restarted while its old emission is still running.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;

use nexus::{Rejection, Unobserved};
use signal::{ByteViewable as _, Restorable as _, Signal, Signalizable as _};
use translator_contract::ProcessCallable as _;

use crate::generated::programs::{FlowCall, Request};
use crate::texting::FlowRequest as _;
use crate::{Deliver_Data, Delivering_Data, DeliveryReceipt, ReceiptDisposition};

const RECEIPT: &str = "communication-delivery.signal";

impl Deliver_Data {
    pub(crate) fn delivered(&self) -> Result<Delivering_Data, Unobserved> {
        let _locked = self.locked_receipt().map_err(|error| {
            eprintln!("Communication delivery receipt unreadable: {error}");
            Unobserved::Rejection(Rejection::Unadmitted)
        })?;
        let kept = read_receipt().map_err(|error| {
            eprintln!("Communication delivery receipt unreadable: {error}");
            Unobserved::Rejection(Rejection::Unadmitted)
        })?;
        if let Some(kept) = kept
            && kept.event_id == self.event_id
        {
            return Ok(kept.receipt_disposition.into());
        }
        let called = FlowCall {
            request: Request(self.flow_request()),
            timeout: self.timeout,
        }
        .run();
        let disposition = match called {
            Ok(()) => ReceiptDisposition::Given,
            Err(untaken) => ReceiptDisposition::Untold(untaken),
        };
        let record = DeliveryReceipt {
            event_id: self.event_id.clone(),
            receipt_disposition: disposition.clone(),
        };
        keep_receipt(&record).map_err(|error| {
            eprintln!("Communication delivery receipt unwritten: {error}");
            Unobserved::Unanswered
        })?;
        Ok(disposition.into())
    }

    fn locked_receipt(&self) -> io::Result<File> {
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .mode(0o600)
            .open("communication-delivery.lock")?;
        lock.lock()?;
        Ok(lock)
    }
}

impl From<ReceiptDisposition> for Delivering_Data {
    fn from(from: ReceiptDisposition) -> Self {
        match from {
            ReceiptDisposition::Given => Self::Delivered,
            ReceiptDisposition::Untold(untaken) => Self::Undelivered(untaken),
        }
    }
}

fn read_receipt() -> io::Result<Option<DeliveryReceipt>> {
    let bytes = match std::fs::read(RECEIPT) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    Signal::from(bytes)
        .restore()
        .map(Some)
        .map_err(io::Error::other)
}

fn keep_receipt(record: &DeliveryReceipt) -> io::Result<()> {
    let archived = record.signalize().map_err(io::Error::other)?;
    let mut staged = tempfile::NamedTempFile::new_in(".")?;
    staged.write_all(archived.bytes())?;
    staged.as_file().sync_all()?;
    staged.persist(RECEIPT)?;
    File::open(".")?.sync_all()
}
