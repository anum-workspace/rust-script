use std::future::Future;
use std::io::{self, BufReader, Cursor, Read, Write};
use std::pin::Pin;
use std::task::{Context, Poll};

use rustscript_runtime::collections::{array_includes, array_length, array_push};
use rustscript_runtime::executor::block_on;
use rustscript_runtime::io::{read_line_from, write_line_to};

#[test]
fn executor_polls_supported_futures_to_completion() {
    let result = block_on(async {
        async fn value() -> i32 {
            42
        }
        value().await
    });
    assert_eq!(result, 42);

    struct TwoPolls(bool);

    impl Future for TwoPolls {
        type Output = i32;

        fn poll(mut self: Pin<&mut Self>, _context: &mut Context<'_>) -> Poll<Self::Output> {
            if self.0 {
                Poll::Ready(42)
            } else {
                self.0 = true;
                Poll::Pending
            }
        }
    }

    assert_eq!(block_on(TwoPolls(false)), 42);
}

#[test]
fn array_helpers_cover_length_push_and_primitive_equality() {
    let mut values = vec![String::from("first")];
    assert_eq!(array_length(&values), 1);
    assert!(array_includes(&values, &String::from("first")));
    assert!(!array_includes(&values, &String::from("missing")));
    assert_eq!(array_push(&mut values, String::from("second")), 2);
    assert_eq!(array_length(&values), 2);
    assert!(array_includes(&values, &String::from("second")));
}

#[test]
fn reads_empty_crlf_and_unterminated_lines_then_reports_eof() {
    let mut input = Cursor::new(&b"\r\nRustScript\r\nlast line"[..]);
    assert_eq!(read_line_from(&mut input), Ok(String::new()));
    assert_eq!(read_line_from(&mut input), Ok(String::from("RustScript")));
    assert_eq!(read_line_from(&mut input), Ok(String::from("last line")));
    assert_eq!(
        read_line_from(&mut input),
        Err(String::from("end of input"))
    );
}

#[test]
fn writes_utf8_lines_and_surfaces_writer_errors() {
    let mut output = Vec::new();
    write_line_to(&mut output, "RustScript").expect("write should succeed");
    assert_eq!(output, b"RustScript\n");

    struct FailingWriter;

    impl Write for FailingWriter {
        fn write(&mut self, _buffer: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("output failed"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let error =
        write_line_to(&mut FailingWriter, "text").expect_err("writer failure should be returned");
    assert!(error.starts_with("standard output error:"));
}

#[test]
fn reports_reader_errors_as_standard_input_errors() {
    struct FailingReader;

    impl Read for FailingReader {
        fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("input failed"))
        }
    }

    let mut input = BufReader::new(FailingReader);
    let error = read_line_from(&mut input).expect_err("reader failure should be returned");
    assert!(error.starts_with("standard input error:"));
}
