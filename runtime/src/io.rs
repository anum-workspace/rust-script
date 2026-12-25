use std::io::{BufRead, Write};

/// Read one UTF-8 line, removing LF and an optional preceding CR.
///
/// EOF before any bytes are read returns the catchable RustScript error
/// `"end of input"`. Other reader errors include the underlying error text.
pub fn read_line_from<R: BufRead>(reader: &mut R) -> Result<String, String> {
    let mut line = String::new();
    let bytes_read = reader
        .read_line(&mut line)
        .map_err(|error| format!("standard input error: {error}"))?;
    if bytes_read == 0 {
        return Err(String::from("end of input"));
    }
    if line.ends_with('\n') {
        line.pop();
        if line.ends_with('\r') {
            line.pop();
        }
    }
    Ok(line)
}

/// Write a UTF-8 string and a trailing newline.
pub fn write_line_to<W: Write>(writer: &mut W, value: &str) -> Result<(), String> {
    writer
        .write_all(value.as_bytes())
        .and_then(|()| writer.write_all(b"\n"))
        .map_err(|error| format!("standard output error: {error}"))
}
