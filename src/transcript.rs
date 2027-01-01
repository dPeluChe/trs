//! Reading a Claude Code transcript: JSON lines, sometimes hundreds of MB, of
//! which trs needs a few.

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};

use regex::bytes::Regex;

/// Calls `each` with every line that matches, in order.
pub(crate) fn matching_lines(source: impl Read, wanted: &Regex, mut each: impl FnMut(&[u8])) {
    let mut reader = BufReader::with_capacity(1 << 20, source);
    let mut line = Vec::new();
    while matches!(reader.read_until(b'\n', &mut line), Ok(n) if n > 0) {
        if wanted.is_match(&line) {
            each(&line);
        }
        line.clear();
    }
}

/// Offset of the last `needle`, looked for from the end, `chunk` bytes at a time.
pub(crate) fn rfind(file: &mut File, needle: &[u8], chunk: u64) -> Option<u64> {
    let mut end = file.metadata().ok()?.len();
    let mut block = Vec::new();
    while end > 0 {
        let start = end.saturating_sub(chunk);
        // A little of the next block too: the needle can lie across the two.
        let size = end - start + needle.len() as u64 - 1;
        file.seek(SeekFrom::Start(start)).ok()?;
        block.clear();
        Read::by_ref(file).take(size).read_to_end(&mut block).ok()?;
        if let Some(at) = block.windows(needle.len()).rposition(|w| w == needle) {
            return Some(start + at as u64);
        }
        end = start;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_match_is_found_whatever_the_block_size() {
        let mut file = tempfile::tempfile().unwrap();
        let text = b"ab needle cd needle ef";
        std::io::Write::write_all(&mut file, text).unwrap();
        for chunk in 1..30 {
            assert_eq!(rfind(&mut file, b"needle", chunk), Some(13), "{chunk}");
            assert_eq!(rfind(&mut file, b"needles", chunk), None, "{chunk}");
        }
    }
}
