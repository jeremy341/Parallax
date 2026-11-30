use std::fs;
use std::io::Read;

const MAX_TRANSCRIPT: usize = 16 * 1024 * 1024;

fn read_bounded(mut reader: impl Read, limit: usize) -> Option<String> {
    let mut bytes = Vec::new();
    reader.take(limit as u64 + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() <= limit).then(|| String::from_utf8_lossy(&bytes).into_owned())
}

pub(crate) fn read_transcript(path: &str) -> Option<String> {
    read_bounded(fs::File::open(path).ok()?, MAX_TRANSCRIPT)
}

#[cfg(test)]
mod tests {
    use super::read_bounded;
    use std::io::Cursor;

    #[test]
    fn transcript_reader_stops_after_the_configured_limit() {
        assert_eq!(read_bounded(Cursor::new(b"1234"), 4).as_deref(), Some("1234"));
        assert_eq!(read_bounded(Cursor::new(b"12345"), 4), None);
    }
}
