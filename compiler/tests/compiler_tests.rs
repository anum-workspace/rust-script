use rustscript_compiler::diagnostics::Diagnostic;
use rustscript_compiler::lexer::{lex, TokenKind};

fn token_kinds(source: &str) -> Vec<TokenKind> {
    lex(source)
        .expect("source should lex")
        .into_iter()
        .map(|token| token.kind)
        .collect()
}

#[test]
fn lexes_typed_function_declarations() {
    assert_eq!(
        token_kinds("int function add(int a, int b) { return a + b; }"),
        vec![
            TokenKind::IntType,
            TokenKind::Function,
            TokenKind::Identifier("add".to_owned()),
            TokenKind::LeftParen,
            TokenKind::IntType,
            TokenKind::Identifier("a".to_owned()),
            TokenKind::Comma,
            TokenKind::IntType,
            TokenKind::Identifier("b".to_owned()),
            TokenKind::RightParen,
            TokenKind::LeftBrace,
            TokenKind::Return,
            TokenKind::Identifier("a".to_owned()),
            TokenKind::Plus,
            TokenKind::Identifier("b".to_owned()),
            TokenKind::Semicolon,
            TokenKind::RightBrace,
            TokenKind::EndOfFile,
        ]
    );
}

#[test]
fn lexes_literals_comments_and_operators() {
    let tokens = lex(r#"// comment
const text = "line\n🙂"; /* block */ char mark = 'é'; 1.25 1e3 == != <= >= && ||"#)
    .expect("valid literals and comments should lex");
    let kinds: Vec<_> = tokens.into_iter().map(|token| token.kind).collect();

    assert_eq!(
        kinds,
        vec![
            TokenKind::Const,
            TokenKind::Identifier("text".to_owned()),
            TokenKind::Assign,
            TokenKind::String("line\n🙂".to_owned()),
            TokenKind::Semicolon,
            TokenKind::CharType,
            TokenKind::Identifier("mark".to_owned()),
            TokenKind::Assign,
            TokenKind::Character('é'),
            TokenKind::Semicolon,
            TokenKind::Float(1.25),
            TokenKind::Float(1000.0),
            TokenKind::Equal,
            TokenKind::NotEqual,
            TokenKind::LessEqual,
            TokenKind::GreaterEqual,
            TokenKind::AndAnd,
            TokenKind::OrOr,
            TokenKind::EndOfFile,
        ]
    );
}

#[test]
fn records_utf8_offsets_and_one_based_locations() {
    let tokens = lex("// 🙂\r\n  int value = 2;").expect("valid source should lex");
    let int_token = &tokens[0];

    assert_eq!(int_token.kind, TokenKind::IntType);
    assert_eq!(int_token.span.start.offset, 11);
    assert_eq!(int_token.span.start.line, 2);
    assert_eq!(int_token.span.start.column, 3);
    assert_eq!(int_token.span.end.offset, 14);
    assert_eq!(int_token.span.end.column, 6);
}

#[test]
fn reports_lexical_errors_with_source_locations() {
    let diagnostics = lex("\n  @").expect_err("unknown characters should produce a diagnostic");

    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].message, "unexpected character `@`");
    assert_eq!(diagnostics[0].span.start.offset, 3);
    assert_eq!(diagnostics[0].span.start.line, 2);
    assert_eq!(diagnostics[0].span.start.column, 3);
    assert_eq!(
        diagnostics[0].to_string(),
        "2:3: error: unexpected character `@`"
    );
}

#[test]
fn reports_malformed_literals_and_comments() {
    let cases = [
        ("''", "exactly one Unicode scalar value"),
        ("'ab'", "exactly one Unicode scalar value"),
        ("'a", "unterminated character literal"),
        (r#""bad\q""#, "invalid escape sequence"),
        ("\"unterminated", "unterminated string literal"),
        ("/* unterminated", "unterminated block comment"),
        ("9223372036854775808", "integer literal is out of range"),
        ("1e+", "malformed floating-point exponent"),
        ("1e9999", "floating-point literal is out of range"),
    ];

    for (source, expected_message) in cases {
        let diagnostics = lex(source).expect_err("malformed input should fail");
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic: &Diagnostic| diagnostic.message.contains(expected_message)),
            "expected `{expected_message}` for {source:?}, got {diagnostics:?}"
        );
    }
}
