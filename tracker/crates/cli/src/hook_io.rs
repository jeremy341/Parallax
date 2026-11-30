use std::fs;
use std::io::Read;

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

pub(crate) fn read_reply_stats(path: &str) -> Option<LastTurn> {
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
}
