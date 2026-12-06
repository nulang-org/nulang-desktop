//! Private stdio host. The executable path and document ID are trusted launcher inputs.
use nulang_desktop_proof::{serve, Session};
use std::io::{self, Read};
use std::path::Path;
use std::process::{Command, Stdio};

fn compute(runtime: &Path) -> Result<i64, String> {
    // No request data, shell, filesystem/network grants or inherited environment.
    let mut child = Command::new(runtime)
        .args(["--eval", "40 + 2"])
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut output = Vec::with_capacity(65);
    let read_result = child
        .stdout
        .take()
        .ok_or("missing runtime stdout")?
        .take(65)
        .read_to_end(&mut output);
    if read_result.is_err() || output.len() > 64 {
        let _ = child.kill();
        child.wait().map_err(|e| e.to_string())?;
        return Err("oversized or unreadable runtime stdout".into());
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("runtime failed".into());
    }
    std::str::from_utf8(&output)
        .map_err(|e| e.to_string())?
        .trim()
        .parse::<i64>()
        .map_err(|_| "unexpected runtime result".into())
}

fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().collect();
    if args.len() != 3 || !Path::new(&args[1]).is_absolute() {
        return Err("usage: nulang-desktop-proof /absolute/nulang document-id".into());
    }
    let runtime = Path::new(&args[1]);
    let document_id = args[2].to_str().ok_or("invalid document ID")?;
    let session = Session::new(document_id, true)?;
    serve(session, io::stdin().lock(), io::stdout().lock(), |_| {
        compute(runtime)
    })
}

fn main() {
    if let Err(error) = run() {
        eprintln!("desktop proof rejected request: {error}");
        std::process::exit(1);
    }
}
