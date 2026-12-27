//! Frames over the stdin and stdout of the editor's backend, shared with `video-editing/apps/desktop/tensile/pipe.cjs`:
//! u32 length of the rest, u32 length of the JSON head, the head, then raw bytes. Both numbers are big-endian.
use serde_json::Value;
use std::io::{self, Read, Write};

const MAX: usize = 64 * 1024 * 1024;

pub fn write(to: &mut impl Write, head: &Value, body: &[u8]) -> io::Result<()> {
    let json = serde_json::to_vec(head)?;
    let rest = 4 + json.len() + body.len();
    if rest > MAX { return Err(io::Error::new(io::ErrorKind::InvalidInput, "frame too large")); }
    to.write_all(&(rest as u32).to_be_bytes())?;
    to.write_all(&(json.len() as u32).to_be_bytes())?;
    to.write_all(&json)?;
    to.write_all(body)?;
    to.flush()
}

/// The next frame; None at the end of the stream.
pub fn read(from: &mut impl Read) -> io::Result<Option<(Value, Vec<u8>)>> {
    let bad = || io::Error::new(io::ErrorKind::InvalidData, "invalid frame");
    let mut n = [0u8; 4];
    match from.read_exact(&mut n) { Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None), r => r? }
    let rest = u32::from_be_bytes(n) as usize;
    if !(4..=MAX).contains(&rest) { return Err(bad()); }
    from.read_exact(&mut n)?;
    let json = u32::from_be_bytes(n) as usize;
    if json > rest - 4 { return Err(bad()); }
    let mut head = vec![0; json];
    from.read_exact(&mut head)?;
    let mut body = vec![0; rest - 4 - json];
    from.read_exact(&mut body)?;
    Ok(Some((serde_json::from_slice(&head)?, body)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn frames_come_back_as_they_went_and_bad_ones_are_refused() {
        let mut wire = vec![];
        write(&mut wire, &json!({"t": "data", "n": 7, "name": "é"}), &[0, 255, 10]).unwrap();
        write(&mut wire, &json!({"t": "end"}), &[]).unwrap();
        let mut r = &wire[..];
        assert_eq!(read(&mut r).unwrap().unwrap(), (json!({"t": "data", "n": 7, "name": "é"}), vec![0, 255, 10]));
        assert_eq!(read(&mut r).unwrap().unwrap(), (json!({"t": "end"}), vec![]));
        assert!(read(&mut r).unwrap().is_none());
        assert!(read(&mut &wire[..12]).is_err(), "cut short");
        assert!(read(&mut &[0xFF; 12][..]).is_err(), "longer than allowed");
        assert!(read(&mut &[0, 0, 0, 5, 0, 0, 0, 9, b'{'][..]).is_err(), "head longer than the frame");
    }
}
