use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use parallax_core::{last_turn, LastTurn};

const MAX_TRANSCRIPT: usize = 16 * 1024 * 1024;

fn read_bounded(reader: impl Read, limit: usize) -> Option<String> {
    let mut bytes = Vec::new();
    reader.take(limit as u64 + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() <= limit).then(|| String::from_utf8_lossy(&bytes).into_owned())
}

fn reply_stats_from(reader: impl Read, limit: usize) -> Option<LastTurn> {
    let content = read_bounded(reader, limit);
    Some(content.as_deref().map(last_turn).unwrap_or_default())
}

fn allowed_transcript_roots() -> Vec<PathBuf> {
    let Some(home) = dirs::home_dir() else { return Vec::new() };
    [".claude", ".claude-work"]
        .into_iter()
        .filter_map(|d| fs::canonicalize(home.join(d)).ok())
        .collect()
}

fn safe_transcript_path(path: &str) -> Option<PathBuf> {
    let p = Path::new(path);
    if !p.is_absolute() {
        return None;
    }
    let canon = fs::canonicalize(p).ok()?;
    if !canon.is_file() {
        return None;
    }
    let roots = allowed_transcript_roots();
    roots.into_iter().find(|root| canon.starts_with(root)).map(|_| canon)
}

pub(crate) fn read_reply_stats(path: &str) -> Option<LastTurn> {
    let path = safe_transcript_path(path)?;
    reply_stats_from(fs::File::open(path).ok()?, MAX_TRANSCRIPT)
}

#[cfg(test)]
mod tests {
    use super::{read_bounded, reply_stats_from};
    use parallax_core::LastTurn;
    use std::io::Cursor;

    #[test]
    fn transcript_reader_stops_after_the_configured_limit() {
        assert_eq!(read_bounded(Cursor::new(b"1234"), 4).as_deref(), Some("1234"));
        assert_eq!(read_bounded(Cursor::new(b"12345"), 4), None);
        assert_eq!(reply_stats_from(Cursor::new(b"12345"), 4), Some(LastTurn::default()));
    }

    #[test]
    fn transcript_path_must_be_under_claude_transcripts_dir() {
        use super::{read_reply_stats, safe_transcript_path};
        use std::fs;

        assert_eq!(safe_transcript_path("relative.jsonl"), None);
        let dir = std::env::temp_dir().join(format!("parallax-hookio-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let outside = dir.join("transcript.jsonl");
        fs::write(&outside, "{}\n").unwrap();
        assert_eq!(safe_transcript_path(outside.to_str().unwrap()), None);
        assert_eq!(read_reply_stats(outside.to_str().unwrap()), None);
        let _ = fs::remove_dir_all(&dir);
    }
}
