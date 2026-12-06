//! Private stdio host. The executable path and document ID are trusted launcher inputs.
use nulang_desktop_proof::{Session, MAX_REQUEST};
use nulang_ui_protocol::encode_runtime_message;
use std::io::{self, BufRead, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

fn compute(runtime: &Path) -> Result<i64, String> {
    // No request data, shell, filesystem/network grants or inherited environment.
    let output = Command::new(runtime)
        .args(["--eval", "40 + 2"])
        .env_clear()
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() || output.stdout.len() > 64 {
        return Err("runtime failed".into());
    }
    std::str::from_utf8(&output.stdout)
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
    let mut session = Session::new(document_id, true)?;
    let mut stdout = io::stdout().lock();
    writeln!(
        stdout,
        "{}",
        encode_runtime_message(&session.snapshot()).map_err(|e| e.to_string())?
    )
    .and_then(|_| stdout.flush())
    .map_err(|e| e.to_string())?;
    let mut line = Vec::new();
    io::stdin()
        .lock()
        .take((MAX_REQUEST + 2) as u64)
        .read_until(b'\n', &mut line)
        .map_err(|e| e.to_string())?;
    if line.pop() != Some(b'\n') || line.len() > MAX_REQUEST {
        return Err("invalid action framing".into());
    }
    let input = std::str::from_utf8(&line).map_err(|e| e.to_string())?;
    let patch = session.dispatch(input, || compute(runtime))?;
    writeln!(
        stdout,
        "{}",
        encode_runtime_message(&patch).map_err(|e| e.to_string())?
    )
    .and_then(|_| stdout.flush())
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("desktop proof rejected request: {error}");
        std::process::exit(1);
    }
}
