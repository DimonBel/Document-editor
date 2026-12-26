//! Runs `pdflatex` and `pandoc` on untrusted source, each in a scratch directory.

use std::{path::Path, process::Stdio, time::Duration};

use ed_errors::{AppError, AppResult};
use tokio::process::Command;

pub const MAX_SOURCE_BYTES: usize = 1024 * 1024;
const MAX_OUTPUT_BYTES: u64 = 16 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(30);
const MAX_MESSAGE_CHARS: usize = 600;

/// Images are replaced by their caption and raw markup is dropped, so the
/// DOCX writer never reads a path or injects markup that came from the source.
const DOCX_FILTER: &str = "function Image(el) return el.caption end\n\
function RawInline() return {} end\n\
function RawBlock() return {} end\n";

pub async fn pdf(source: &str) -> AppResult<Vec<u8>> {
    let directory = scratch(source).await?;
    let mut command = Command::new("pdflatex");
    command
        .args([
            "-no-shell-escape",
            "-interaction=nonstopmode",
            "-halt-on-error",
            "document.tex",
        ])
        .env("openin_any", "p")
        .env("openout_any", "p");
    if !run(command, directory.path()).await? {
        let log = tokio::fs::read(directory.path().join("document.log"))
            .await
            .unwrap_or_default();
        return Err(AppError::Validation(failure_message(
            &String::from_utf8_lossy(&log),
        )));
    }
    output(&directory.path().join("document.pdf"), "PDF").await
}

pub async fn docx(source: &str) -> AppResult<Vec<u8>> {
    let directory = scratch(source).await?;
    tokio::fs::write(directory.path().join("strip.lua"), DOCX_FILTER)
        .await
        .map_err(io_error)?;
    // Parses the untrusted LaTeX inside pandoc's sandbox, so it cannot read
    // other files.
    pandoc(
        directory.path(),
        &[
            "--sandbox",
            "--from=latex",
            "--to=json",
            "--output=document.json",
            "document.tex",
        ],
    )
    .await?;
    // Writes the DOCX from the parsed tree. The sandbox is off here because the
    // writer needs pandoc's data files; the filter removes every element that
    // could make it open a file named by the source.
    pandoc(
        directory.path(),
        &[
            "--from=json",
            "--to=docx",
            "--lua-filter=strip.lua",
            "--output=document.docx",
            "document.json",
        ],
    )
    .await?;
    output(&directory.path().join("document.docx"), "DOCX").await
}

async fn scratch(source: &str) -> AppResult<tempfile::TempDir> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(AppError::Validation(format!(
            "source exceeds {MAX_SOURCE_BYTES} bytes"
        )));
    }
    let directory = tempfile::tempdir().map_err(io_error)?;
    tokio::fs::write(directory.path().join("document.tex"), source)
        .await
        .map_err(io_error)?;
    Ok(directory)
}

/// Runs `command` in `directory` and reports whether it succeeded.
async fn run(mut command: Command, directory: &Path) -> AppResult<bool> {
    command
        .current_dir(directory)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let status = tokio::time::timeout(TIMEOUT, command.status())
        .await
        .map_err(|_| {
            AppError::Validation(format!(
                "the document took longer than {} seconds to process",
                TIMEOUT.as_secs()
            ))
        })?
        .map_err(io_error)?;
    Ok(status.success())
}

async fn pandoc(directory: &Path, arguments: &[&str]) -> AppResult<()> {
    let mut command = Command::new("pandoc");
    command.args(arguments);
    if !run(command, directory).await? {
        return Err(AppError::Validation(
            "could not convert LaTeX to DOCX".into(),
        ));
    }
    Ok(())
}

async fn output(path: &Path, kind: &str) -> AppResult<Vec<u8>> {
    let size = tokio::fs::metadata(path).await.map_err(io_error)?.len();
    if size > MAX_OUTPUT_BYTES {
        return Err(AppError::Validation(format!(
            "generated {kind} exceeds 16 MiB"
        )));
    }
    tokio::fs::read(path).await.map_err(io_error)
}

fn io_error(error: std::io::Error) -> AppError {
    AppError::Internal(format!("latex: {error}"))
}

/// TeX reports an error as a line starting with `!`, followed by a few lines of
/// context that end with `l.<number>`.
fn failure_message(log: &str) -> String {
    let mut lines = log.lines().skip_while(|line| !line.starts_with('!'));
    let Some(first) = lines.next() else {
        return "pdflatex could not compile the source".into();
    };
    let mut message = first.trim_start_matches('!').trim().to_string();
    for line in lines.take(8) {
        if line.starts_with("l.") {
            message.push('\n');
            message.push_str(line.trim_end());
            break;
        }
    }
    message.chars().take(MAX_MESSAGE_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failure_message_keeps_the_error_and_its_line() {
        let log =
            "This is pdfTeX\n! Undefined control sequence.\n<recently read> \\nope\n\nl.3 \\nope\n";
        assert_eq!(
            failure_message(log),
            "Undefined control sequence.\nl.3 \\nope"
        );
    }

    #[test]
    fn failure_message_without_an_error_line_is_generic() {
        assert_eq!(
            failure_message("nothing useful"),
            "pdflatex could not compile the source"
        );
    }

    #[tokio::test]
    async fn scratch_refuses_oversized_source() {
        let source = "x".repeat(MAX_SOURCE_BYTES + 1);
        assert!(matches!(
            scratch(&source).await,
            Err(AppError::Validation(_))
        ));
    }
}
