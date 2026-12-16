//! Offline only. Read an existing sealed image; reconcile into a new image.
use std::fs::{self, File};
use std::path::{Path, PathBuf};

use communication_nexus::{
    Opening as _, ReconcilingCopy as _, RecoveryInput, RecoveryOutput, RecoveryRefusal, SealDigest,
    SealedMatrixBatch, Store,
};
use datom_codec::{Actualizing as _, Budget, Datomizable as _, Potential};
use protos::{Compactable as _, Protosizable as _};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let request = arguments
        .next()
        .ok_or("one RecoveryInput datom is required")?;
    if arguments.next().is_some() {
        return Err("one RecoveryInput datom is required".into());
    }
    let bytes = signal::MAXIMUM_SIGNAL_BYTES;
    let mut budget = Budget {
        remaining: i64::try_from(bytes)?,
        reader: protos::ReaderBudget::try_from(bytes)?,
        depth: 0,
        maximum_depth: i64::try_from(signal::MAXIMUM_SIGNAL_DEPTH)?,
    };
    let request = Potential::<RecoveryInput>::from(request.as_str())
        .actualize(&mut budget)
        .map_err(|_| "invalid RecoveryInput")?;
    let answer = request
        .execute()
        .unwrap_or_else(RecoveryOutput::RecoveryRefused);
    println!("{}", answer.datomize(Vec::new()).protosize().compact());
    Ok(())
}

trait RecoveringCopy {
    fn execute(self) -> Result<RecoveryOutput, RecoveryRefusal>;
}

impl RecoveringCopy for RecoveryInput {
    fn execute(self) -> Result<RecoveryOutput, RecoveryRefusal> {
        match self {
            Self::Inspect(input) => {
                let image = WorkCopy::from_source(
                    Path::new(&input.source_copy_path.0),
                    &std::env::temp_dir(),
                )?;
                let seal_digest = SealDigest(digest(&image.path)?);
                let held_matrix_batch = image.open()?.inspect_batch(&input.intake_call_id)?;
                Ok(RecoveryOutput::Inspected(SealedMatrixBatch {
                    seal_digest,
                    held_matrix_batch,
                }))
            }
            Self::Reconcile(input) => {
                let reviewed = input.retained_checkpoint;
                let witness = digest(Path::new(&input.witness_path.0))?;
                if witness != reviewed.witness_digest.0 {
                    return Err(RecoveryRefusal::WitnessChanged);
                }
                let destination = Path::new(&input.reconciled_copy_path.0);
                if !destination.is_absolute() {
                    return Err(RecoveryRefusal::CannotWrite);
                }
                let directory = destination.parent().ok_or(RecoveryRefusal::CannotWrite)?;
                let image = WorkCopy::from_source(Path::new(&input.source_copy_path.0), directory)?;
                let copied = SealDigest(digest(&image.path)?);
                let store = image.open()?;
                let outcome = store.reconcile_batch(reviewed, &copied);
                drop(store);
                if matches!(outcome, RecoveryOutput::Reconciled(_)) {
                    image.publish(destination)?;
                }
                Ok(outcome)
            }
        }
    }
}

fn read_image(path: &Path) -> Result<File, RecoveryRefusal> {
    if !path.is_absolute() {
        return Err(RecoveryRefusal::CannotRead);
    }
    let file = File::open(path).map_err(|_| RecoveryRefusal::CannotRead)?;
    if !file
        .metadata()
        .map_err(|_| RecoveryRefusal::CannotRead)?
        .is_file()
    {
        return Err(RecoveryRefusal::CannotRead);
    }
    Ok(file)
}

fn digest(path: &Path) -> Result<String, RecoveryRefusal> {
    let mut reader = read_image(path)?;
    let mut hash = blake3::Hasher::new();
    hash.update_reader(&mut reader)
        .map_err(|_| RecoveryRefusal::CannotRead)?;
    Ok(hash.finalize().to_hex().to_string())
}

struct WorkCopy {
    path: PathBuf,
}

impl WorkCopy {
    fn from_source(source: &Path, directory: &Path) -> Result<Self, RecoveryRefusal> {
        let mut source = read_image(source)?;
        let (file, path) = nix::unistd::mkstemp(&directory.join("communication-image.XXXXXX"))
            .map_err(|_| RecoveryRefusal::CannotWrite)?;
        let working = Self { path };
        let mut destination = File::from(file);
        std::io::copy(&mut source, &mut destination).map_err(|_| RecoveryRefusal::CannotRead)?;
        destination
            .sync_all()
            .map_err(|_| RecoveryRefusal::CannotWrite)?;
        Ok(working)
    }

    fn open(&self) -> Result<Store, RecoveryRefusal> {
        Store::open(&self.path).map_err(|_| RecoveryRefusal::CannotRead)
    }

    fn publish(&self, destination: &Path) -> Result<(), RecoveryRefusal> {
        File::open(&self.path)
            .and_then(|file| file.sync_all())
            .and_then(|()| fs::hard_link(&self.path, destination))
            .map_err(|_| RecoveryRefusal::CannotWrite)?;
        // Without a successful result, a named target after a filesystem
        // error is not an authorized recovery image.
        File::open(destination.parent().ok_or(RecoveryRefusal::CannotWrite)?)
            .and_then(|directory| directory.sync_all())
            .map_err(|_| RecoveryRefusal::CannotWrite)
    }
}

impl Drop for WorkCopy {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}
