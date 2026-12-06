//! Private stdio broker with Core linked into this process, not a CLI child.
use nulang_desktop_embedding::EmbeddedSession;
use std::io;

fn run() -> Result<(), String> {
    let mut args = std::env::args();
    let _ = args.next();
    let document_id = args
        .next()
        .ok_or("usage: nulang-desktop-embedding document-id")?;
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }
    EmbeddedSession::new(&document_id, true)?.serve(io::stdin().lock(), io::stdout().lock())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("embedded desktop rejected request: {error}");
        std::process::exit(1);
    }
}
