//! `say <socket> <datom>`: writes one datom to a socket, and prints the answer.

use std::io;
use translator_contract::{Connection, FirstAnswer};

fn main() -> io::Result<()> {
    let [_, socket, datom] = std::env::args()
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| io::Error::other("say <socket> <datom>"))?;
    let stream = Connection::connect(socket, FirstAnswer::Configured)?;
    stream.submit_text(&datom)?;
    println!("{}", stream.read_text()?);
    Ok(())
}
