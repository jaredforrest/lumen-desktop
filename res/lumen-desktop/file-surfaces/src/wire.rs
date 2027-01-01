//! Bounded JSON-line transport for Files, Search and the preview subprocess.
use std::io::{self, BufRead};

/// The byte limit includes the newline. An oversized request returns Some(None)
/// after draining that line, so its tail cannot become a second request.
pub fn next_line(input: &mut impl BufRead, limit: usize) -> io::Result<Option<Option<Vec<u8>>>> {
    let mut bytes = Vec::new();
    let mut oversized = false;
    loop {
        let available = input.fill_buf()?;
        if available.is_empty() {
            return if bytes.is_empty() && !oversized {
                Ok(None)
            } else {
                Ok(Some((!oversized).then_some(bytes)))
            };
        }
        let count = available
            .iter()
            .position(|byte| *byte == b'\n')
            .map_or(available.len(), |position| position + 1);
        let ended = available[count - 1] == b'\n';
        if bytes.len() + count > limit {
            oversized = true;
        }
        if !oversized {
            bytes.extend_from_slice(&available[..count]);
        }
        input.consume(count);
        if ended {
            return Ok(Some((!oversized).then_some(bytes)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::next_line;
    use std::io::BufReader;

    #[test]
    fn fragmented_oversize_line_is_drained_without_consuming_next_line() -> std::io::Result<()> {
        let mut reader = BufReader::with_capacity(2, &b"abc\n1234\nx\ny"[..]);
        assert_eq!(next_line(&mut reader, 4)?, Some(Some(b"abc\n".to_vec())));
        assert_eq!(next_line(&mut reader, 4)?, Some(None));
        assert_eq!(next_line(&mut reader, 4)?, Some(Some(b"x\n".to_vec())));
        assert_eq!(next_line(&mut reader, 4)?, Some(Some(b"y".to_vec())));
        assert_eq!(next_line(&mut reader, 4)?, None);
        Ok(())
    }
}
