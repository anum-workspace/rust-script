use crate::diagnostics::{Diagnostic, SourceLocation, SourceSpan};

/// A lexical token and the source range that produced it.
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: SourceSpan,
}

impl Token {
    fn new(kind: TokenKind, span: SourceSpan) -> Self {
        Self { kind, span }
    }
}

/// Token kinds recognized by the initial RustScript language subset.
#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    Identifier(String),
    Integer(i64),
    Float(f64),
    String(String),
    Character(char),
    Function,
    Async,
    Await,
    Class,
    Constructor,
    New,
    Import,
    Export,
    As,
    From,
    Let,
    Const,
    Return,
    Throw,
    If,
    Else,
    While,
    Try,
    Catch,
    True,
    False,
    IntType,
    FloatType,
    BoolType,
    CharType,
    StringType,
    VoidType,
    LeftParen,
    RightParen,
    LeftBrace,
    RightBrace,
    LeftBracket,
    RightBracket,
    Colon,
    Dot,
    Comma,
    Semicolon,
    Assign,
    FatArrow,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Bang,
    AndAnd,
    OrOr,
    EndOfFile,
}

/// Tokenize a RustScript source file.
///
/// On lexical errors, returns all diagnostics found and no partial token stream.
pub fn lex(source: &str) -> Result<Vec<Token>, Vec<Diagnostic>> {
    Scanner::new(source).scan()
}

struct Scanner<'source> {
    source: &'source str,
    offset: usize,
    line: usize,
    column: usize,
    previous_was_carriage_return: bool,
    tokens: Vec<Token>,
    diagnostics: Vec<Diagnostic>,
}

impl<'source> Scanner<'source> {
    fn new(source: &'source str) -> Self {
        Self {
            source,
            offset: 0,
            line: 1,
            column: 1,
            previous_was_carriage_return: false,
            tokens: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    fn scan(mut self) -> Result<Vec<Token>, Vec<Diagnostic>> {
        while let Some(current) = self.peek() {
            if current.is_whitespace() {
                self.advance();
                continue;
            }

            let start = self.location();
            match current {
                '/' if self.peek_next() == Some('/') => self.skip_line_comment(),
                '/' if self.peek_next() == Some('*') => self.skip_block_comment(start),
                '"' => self.scan_quoted(start, '"'),
                '\'' => self.scan_quoted(start, '\''),
                '0'..='9' => self.scan_number(start),
                '_' | '$' | 'a'..='z' | 'A'..='Z' => self.scan_identifier(start),
                _ => self.scan_punctuation_or_operator(start, current),
            }
        }

        if self.diagnostics.is_empty() {
            let location = self.location();
            self.tokens.push(Token::new(
                TokenKind::EndOfFile,
                SourceSpan::empty(location),
            ));
            Ok(self.tokens)
        } else {
            Err(self.diagnostics)
        }
    }

    fn scan_identifier(&mut self, start: SourceLocation) {
        while matches!(self.peek(), Some(ch) if is_identifier_continue(ch)) {
            self.advance();
        }

        let text = self.source[start.offset..self.offset].to_owned();
        let kind = match text.as_str() {
            "function" => TokenKind::Function,
            "async" => TokenKind::Async,
            "await" => TokenKind::Await,
            "class" => TokenKind::Class,
            "constructor" => TokenKind::Constructor,
            "new" => TokenKind::New,
            "import" => TokenKind::Import,
            "export" => TokenKind::Export,
            "as" => TokenKind::As,
            "from" => TokenKind::From,
            "let" => TokenKind::Let,
            "const" => TokenKind::Const,
            "return" => TokenKind::Return,
            "throw" => TokenKind::Throw,
            "if" => TokenKind::If,
            "else" => TokenKind::Else,
            "while" => TokenKind::While,
            "try" => TokenKind::Try,
            "catch" => TokenKind::Catch,
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            "int" => TokenKind::IntType,
            "float" => TokenKind::FloatType,
            "bool" => TokenKind::BoolType,
            "char" => TokenKind::CharType,
            "string" => TokenKind::StringType,
            "void" => TokenKind::VoidType,
            _ => TokenKind::Identifier(text),
        };
        self.push_token(kind, start);
    }

    fn scan_number(&mut self, start: SourceLocation) {
        while matches!(self.peek(), Some(ch) if ch.is_ascii_digit()) {
            self.advance();
        }

        let mut is_float = false;
        if self.peek() == Some('.') {
            self.advance();
            if !matches!(self.peek(), Some(ch) if ch.is_ascii_digit()) {
                self.push_error(
                    "floating-point literal requires digits after the decimal point",
                    start,
                );
                return;
            }
            is_float = true;
            while matches!(self.peek(), Some(ch) if ch.is_ascii_digit()) {
                self.advance();
            }
        }

        if matches!(self.peek(), Some('e' | 'E')) {
            is_float = true;
            self.advance();
            if matches!(self.peek(), Some('+' | '-')) {
                self.advance();
            }
            if !matches!(self.peek(), Some(ch) if ch.is_ascii_digit()) {
                self.push_error("malformed floating-point exponent", start);
                return;
            }
            while matches!(self.peek(), Some(ch) if ch.is_ascii_digit()) {
                self.advance();
            }
        }

        let literal = &self.source[start.offset..self.offset];
        if is_float {
            match literal.parse::<f64>() {
                Ok(value) if value.is_finite() => {
                    self.push_token(TokenKind::Float(value), start);
                }
                Ok(_) => self.push_error("floating-point literal is out of range", start),
                Err(_) => self.push_error("malformed floating-point literal", start),
            }
        } else {
            match literal.parse::<i64>() {
                Ok(value) => self.push_token(TokenKind::Integer(value), start),
                Err(_) => self.push_error("integer literal is out of range", start),
            }
        }
    }

    fn scan_quoted(&mut self, start: SourceLocation, quote: char) {
        self.advance();
        let mut value = String::new();
        let mut terminated = false;
        let mut error = None;

        while let Some(current) = self.peek() {
            if current == quote {
                self.advance();
                terminated = true;
                break;
            }

            if matches!(current, '\n' | '\r') {
                break;
            }

            if current == '\\' {
                let escape_start = self.location();
                self.advance();
                match self.advance() {
                    Some('n') => value.push('\n'),
                    Some('r') => value.push('\r'),
                    Some('t') => value.push('\t'),
                    Some('\\') => value.push('\\'),
                    Some('\'') => value.push('\''),
                    Some('"') => value.push('"'),
                    Some(other) => {
                        if error.is_none() {
                            error = Some(Diagnostic::new(
                                format!("invalid escape sequence `\\{other}`"),
                                SourceSpan::new(escape_start, self.location()),
                            ));
                        }
                    }
                    None => {
                        if error.is_none() {
                            error = Some(Diagnostic::new(
                                "incomplete escape sequence",
                                SourceSpan::new(escape_start, self.location()),
                            ));
                        }
                        break;
                    }
                }
            } else {
                self.advance();
                value.push(current);
            }
        }

        if !terminated && error.is_none() {
            let literal_kind = if quote == '"' { "string" } else { "character" };
            error = Some(Diagnostic::new(
                format!("unterminated {literal_kind} literal"),
                SourceSpan::new(start, self.location()),
            ));
        }

        if terminated && quote == '\'' && error.is_none() {
            let mut characters = value.chars();
            if characters.next().is_none() || characters.next().is_some() {
                error = Some(Diagnostic::new(
                    "character literal must contain exactly one Unicode scalar value",
                    SourceSpan::new(start, self.location()),
                ));
            }
        }

        if let Some(diagnostic) = error {
            self.diagnostics.push(diagnostic);
            return;
        }

        let kind = if quote == '"' {
            TokenKind::String(value)
        } else if let Some(character) = value.chars().next() {
            TokenKind::Character(character)
        } else {
            self.push_error(
                "character literal must contain exactly one Unicode scalar value",
                start,
            );
            return;
        };
        self.push_token(kind, start);
    }

    fn skip_line_comment(&mut self) {
        self.advance();
        self.advance();
        while !matches!(self.peek(), None | Some('\n' | '\r')) {
            self.advance();
        }
    }

    fn skip_block_comment(&mut self, start: SourceLocation) {
        self.advance();
        self.advance();
        while let Some(current) = self.peek() {
            if current == '*' && self.peek_next() == Some('/') {
                self.advance();
                self.advance();
                return;
            }
            self.advance();
        }
        self.push_error("unterminated block comment", start);
    }

    fn scan_punctuation_or_operator(&mut self, start: SourceLocation, current: char) {
        self.advance();
        let kind = match current {
            '(' => Some(TokenKind::LeftParen),
            ')' => Some(TokenKind::RightParen),
            '{' => Some(TokenKind::LeftBrace),
            '}' => Some(TokenKind::RightBrace),
            '[' => Some(TokenKind::LeftBracket),
            ']' => Some(TokenKind::RightBracket),
            ':' => Some(TokenKind::Colon),
            '.' => Some(TokenKind::Dot),
            ',' => Some(TokenKind::Comma),
            ';' => Some(TokenKind::Semicolon),
            '+' => Some(TokenKind::Plus),
            '-' => Some(TokenKind::Minus),
            '*' => Some(TokenKind::Star),
            '%' => Some(TokenKind::Percent),
            '=' if self.take_if('>') => Some(TokenKind::FatArrow),
            '=' if self.take_if('=') => Some(TokenKind::Equal),
            '=' => Some(TokenKind::Assign),
            '!' if self.take_if('=') => Some(TokenKind::NotEqual),
            '!' => Some(TokenKind::Bang),
            '<' if self.take_if('=') => Some(TokenKind::LessEqual),
            '<' => Some(TokenKind::Less),
            '>' if self.take_if('=') => Some(TokenKind::GreaterEqual),
            '>' => Some(TokenKind::Greater),
            '&' if self.take_if('&') => Some(TokenKind::AndAnd),
            '|' if self.take_if('|') => Some(TokenKind::OrOr),
            '/' => Some(TokenKind::Slash),
            _ => None,
        };

        match kind {
            Some(kind) => self.push_token(kind, start),
            None => self.push_error(format!("unexpected character `{current}`"), start),
        }
    }

    fn push_token(&mut self, kind: TokenKind, start: SourceLocation) {
        self.tokens
            .push(Token::new(kind, SourceSpan::new(start, self.location())));
    }

    fn push_error(&mut self, message: impl Into<String>, start: SourceLocation) {
        self.diagnostics.push(Diagnostic::new(
            message,
            SourceSpan::new(start, self.location()),
        ));
    }

    fn take_if(&mut self, expected: char) -> bool {
        if self.peek() == Some(expected) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn location(&self) -> SourceLocation {
        SourceLocation::new(self.offset, self.line, self.column)
    }

    fn peek(&self) -> Option<char> {
        self.source[self.offset..].chars().next()
    }

    fn peek_next(&self) -> Option<char> {
        self.source[self.offset..].chars().nth(1)
    }

    fn advance(&mut self) -> Option<char> {
        let current = self.peek()?;
        self.offset += current.len_utf8();

        match current {
            '\r' => {
                self.line += 1;
                self.column = 1;
                self.previous_was_carriage_return = true;
            }
            '\n' => {
                if !self.previous_was_carriage_return {
                    self.line += 1;
                }
                self.column = 1;
                self.previous_was_carriage_return = false;
            }
            _ => {
                self.column += 1;
                self.previous_was_carriage_return = false;
            }
        }

        Some(current)
    }
}

fn is_identifier_continue(ch: char) -> bool {
    ch == '_' || ch == '$' || ch.is_ascii_alphanumeric()
}
