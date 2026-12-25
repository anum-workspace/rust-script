use crate::ast::{
    Assignment, BinaryOperator, Block, Expression, ExpressionKind, FunctionDeclaration, Literal,
    Mutability, Parameter, Program, ReturnStatement, Statement, TypeName, UnaryOperator,
    VariableDeclaration,
};
use crate::diagnostics::{Diagnostic, SourceLocation, SourceSpan};
use crate::lexer::{Token, TokenKind};

/// Parse a complete token stream produced by the RustScript lexer.
pub fn parse(tokens: &[Token]) -> Result<Program, Vec<Diagnostic>> {
    let Some(last_token) = tokens.last() else {
        let location = SourceLocation::new(0, 1, 1);
        return Err(vec![Diagnostic::new(
            "expected a token stream ending with end of file",
            SourceSpan::empty(location),
        )]);
    };

    if !matches!(last_token.kind, TokenKind::EndOfFile) {
        return Err(vec![Diagnostic::new(
            "expected end-of-file token",
            SourceSpan::empty(last_token.span.end),
        )]);
    }

    Parser::new(tokens)
        .parse_program()
        .map_err(|diagnostic| vec![diagnostic])
}

struct Parser<'tokens> {
    tokens: &'tokens [Token],
    current: usize,
}

impl<'tokens> Parser<'tokens> {
    fn new(tokens: &'tokens [Token]) -> Self {
        Self { tokens, current: 0 }
    }

    fn parse_program(&mut self) -> Result<Program, Diagnostic> {
        let mut functions = Vec::new();
        while !self.at_end() {
            functions.push(self.parse_function()?);
        }
        Ok(Program { functions })
    }

    fn parse_function(&mut self) -> Result<FunctionDeclaration, Diagnostic> {
        let (return_type, return_type_span) = self.parse_type(true)?;
        self.expect_kind("`function` keyword", |kind| {
            matches!(kind, TokenKind::Function)
        })?;
        let (name, _) = self.expect_identifier()?;
        self.expect_kind("`(`", |kind| matches!(kind, TokenKind::LeftParen))?;

        let mut parameters = Vec::new();
        if !self.matches(|kind| matches!(kind, TokenKind::RightParen)) {
            loop {
                let (type_name, type_span) = self.parse_type(false)?;
                let (parameter_name, name_span) = self.expect_identifier()?;
                parameters.push(Parameter {
                    type_name,
                    name: parameter_name,
                    span: SourceSpan::new(type_span.start, name_span.end),
                });

                if !self.matches(|kind| matches!(kind, TokenKind::Comma)) {
                    break;
                }
                self.advance();
            }
        }

        self.expect_kind("`)`", |kind| matches!(kind, TokenKind::RightParen))?;
        let body = self.parse_block()?;
        Ok(FunctionDeclaration {
            return_type,
            name,
            parameters,
            span: SourceSpan::new(return_type_span.start, body.span.end),
            body,
        })
    }

    fn parse_block(&mut self) -> Result<Block, Diagnostic> {
        let open_brace = self.expect_kind("`{`", |kind| matches!(kind, TokenKind::LeftBrace))?;
        let mut statements = Vec::new();

        while !self.matches(|kind| matches!(kind, TokenKind::RightBrace)) && !self.at_end() {
            statements.push(self.parse_statement()?);
        }

        let close_brace = self.expect_kind("`}`", |kind| matches!(kind, TokenKind::RightBrace))?;
        Ok(Block {
            statements,
            span: SourceSpan::new(open_brace.span.start, close_brace.span.end),
        })
    }

    fn parse_statement(&mut self) -> Result<Statement, Diagnostic> {
        match &self.current_token().kind {
            TokenKind::Let => self.parse_let_declaration(),
            TokenKind::Const => self.parse_const_declaration(),
            TokenKind::Return => self.parse_return_statement(),
            TokenKind::LeftBrace => self.parse_block().map(Statement::Block),
            TokenKind::IntType
            | TokenKind::FloatType
            | TokenKind::BoolType
            | TokenKind::CharType
            | TokenKind::StringType => self.parse_typed_declaration(),
            TokenKind::Identifier(_) if self.next_is_assignment() => {
                self.parse_assignment_statement()
            }
            TokenKind::EndOfFile | TokenKind::RightBrace => Err(self.unexpected("a statement")),
            _ => self.parse_call_statement(),
        }
    }

    fn parse_let_declaration(&mut self) -> Result<Statement, Diagnostic> {
        let start = self.advance().span.start;
        let (name, _) = self.expect_identifier()?;
        self.finish_variable_declaration(start, Mutability::Mutable, None, name)
    }

    fn parse_const_declaration(&mut self) -> Result<Statement, Diagnostic> {
        let start = self.advance().span.start;
        let type_annotation = if self.is_type(false) {
            Some(self.parse_type(false)?.0)
        } else {
            None
        };
        let (name, _) = self.expect_identifier()?;
        self.finish_variable_declaration(start, Mutability::Immutable, type_annotation, name)
    }

    fn parse_typed_declaration(&mut self) -> Result<Statement, Diagnostic> {
        let (type_name, type_span) = self.parse_type(false)?;
        let (name, _) = self.expect_identifier()?;
        self.finish_variable_declaration(
            type_span.start,
            Mutability::Mutable,
            Some(type_name),
            name,
        )
    }

    fn finish_variable_declaration(
        &mut self,
        start: SourceLocation,
        mutability: Mutability,
        type_annotation: Option<TypeName>,
        name: String,
    ) -> Result<Statement, Diagnostic> {
        self.expect_kind("`=`", |kind| matches!(kind, TokenKind::Assign))?;
        let initializer = self.parse_expression(0)?;
        let semicolon = self.expect_kind("`;`", |kind| matches!(kind, TokenKind::Semicolon))?;
        Ok(Statement::VariableDeclaration(VariableDeclaration {
            mutability,
            type_annotation,
            name,
            initializer,
            span: SourceSpan::new(start, semicolon.span.end),
        }))
    }

    fn parse_assignment_statement(&mut self) -> Result<Statement, Diagnostic> {
        let (name, name_span) = self.expect_identifier()?;
        self.expect_kind("`=`", |kind| matches!(kind, TokenKind::Assign))?;
        let value = self.parse_expression(0)?;
        let semicolon = self.expect_kind("`;`", |kind| matches!(kind, TokenKind::Semicolon))?;
        Ok(Statement::Assignment(Assignment {
            name,
            value,
            span: SourceSpan::new(name_span.start, semicolon.span.end),
        }))
    }

    fn parse_return_statement(&mut self) -> Result<Statement, Diagnostic> {
        let start = self.advance().span.start;
        let value = if self.matches(|kind| matches!(kind, TokenKind::Semicolon)) {
            None
        } else {
            Some(self.parse_expression(0)?)
        };
        let semicolon = self.expect_kind("`;`", |kind| matches!(kind, TokenKind::Semicolon))?;
        Ok(Statement::Return(ReturnStatement {
            value,
            span: SourceSpan::new(start, semicolon.span.end),
        }))
    }

    fn parse_call_statement(&mut self) -> Result<Statement, Diagnostic> {
        let expression = self.parse_expression(0)?;
        if !matches!(expression.kind, ExpressionKind::Call { .. }) {
            return Err(Diagnostic::new(
                "only function calls may be used as expression statements",
                expression.span,
            ));
        }
        self.expect_kind("`;`", |kind| matches!(kind, TokenKind::Semicolon))?;
        Ok(Statement::Expression(expression))
    }

    fn parse_expression(&mut self, minimum_precedence: u8) -> Result<Expression, Diagnostic> {
        let mut left = self.parse_unary()?;

        while let Some((operator, precedence)) = binary_operator(&self.current_token().kind) {
            if precedence < minimum_precedence {
                break;
            }

            self.advance();
            let right = self.parse_expression(precedence + 1)?;
            left = Expression {
                span: SourceSpan::new(left.span.start, right.span.end),
                kind: ExpressionKind::Binary {
                    left: Box::new(left),
                    operator,
                    right: Box::new(right),
                },
            };
        }

        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expression, Diagnostic> {
        let operator = match self.current_token().kind {
            TokenKind::Minus => Some(UnaryOperator::Negate),
            TokenKind::Bang => Some(UnaryOperator::Not),
            _ => None,
        };
        let Some(operator) = operator else {
            return self.parse_primary();
        };

        let token = self.advance();
        let operand = self.parse_expression(7)?;
        Ok(Expression {
            span: SourceSpan::new(token.span.start, operand.span.end),
            kind: ExpressionKind::Unary {
                operator,
                operand: Box::new(operand),
            },
        })
    }

    fn parse_primary(&mut self) -> Result<Expression, Diagnostic> {
        let token = self.current_token().clone();
        match token.kind {
            TokenKind::Identifier(name) => {
                self.advance();
                if self.matches(|kind| matches!(kind, TokenKind::LeftParen)) {
                    self.parse_call_expression(name, token.span.start)
                } else {
                    Ok(Expression {
                        kind: ExpressionKind::Identifier(name),
                        span: token.span,
                    })
                }
            }
            TokenKind::Integer(value) => {
                self.advance();
                Ok(literal_expression(Literal::Integer(value), token.span))
            }
            TokenKind::Float(value) => {
                self.advance();
                Ok(literal_expression(Literal::Float(value), token.span))
            }
            TokenKind::String(value) => {
                self.advance();
                Ok(literal_expression(Literal::String(value), token.span))
            }
            TokenKind::Character(value) => {
                self.advance();
                Ok(literal_expression(Literal::Character(value), token.span))
            }
            TokenKind::True => {
                self.advance();
                Ok(literal_expression(Literal::Boolean(true), token.span))
            }
            TokenKind::False => {
                self.advance();
                Ok(literal_expression(Literal::Boolean(false), token.span))
            }
            TokenKind::LeftParen => {
                self.advance();
                let mut expression = self.parse_expression(0)?;
                let close =
                    self.expect_kind("`)`", |kind| matches!(kind, TokenKind::RightParen))?;
                expression.span = SourceSpan::new(token.span.start, close.span.end);
                Ok(expression)
            }
            _ => Err(self.unexpected("an expression")),
        }
    }

    fn parse_call_expression(
        &mut self,
        function: String,
        start: SourceLocation,
    ) -> Result<Expression, Diagnostic> {
        self.advance();
        let mut arguments = Vec::new();
        if !self.matches(|kind| matches!(kind, TokenKind::RightParen)) {
            loop {
                arguments.push(self.parse_expression(0)?);
                if !self.matches(|kind| matches!(kind, TokenKind::Comma)) {
                    break;
                }
                self.advance();
            }
        }

        let close = self.expect_kind("`)`", |kind| matches!(kind, TokenKind::RightParen))?;
        Ok(Expression {
            kind: ExpressionKind::Call {
                function,
                arguments,
            },
            span: SourceSpan::new(start, close.span.end),
        })
    }

    fn parse_type(&mut self, allow_void: bool) -> Result<(TypeName, SourceSpan), Diagnostic> {
        let token = self.current_token().clone();
        let type_name = match token.kind {
            TokenKind::IntType => TypeName::Int,
            TokenKind::FloatType => TypeName::Float,
            TokenKind::BoolType => TypeName::Bool,
            TokenKind::CharType => TypeName::Char,
            TokenKind::StringType => TypeName::String,
            TokenKind::VoidType if allow_void => TypeName::Void,
            _ => return Err(self.unexpected("a type")),
        };
        self.advance();
        Ok((type_name, token.span))
    }

    fn expect_identifier(&mut self) -> Result<(String, SourceSpan), Diagnostic> {
        let token = self.current_token().clone();
        if let TokenKind::Identifier(name) = token.kind {
            self.advance();
            Ok((name, token.span))
        } else {
            Err(self.unexpected("an identifier"))
        }
    }

    fn expect_kind(
        &mut self,
        expected: &str,
        predicate: impl FnOnce(&TokenKind) -> bool,
    ) -> Result<Token, Diagnostic> {
        if predicate(&self.current_token().kind) {
            Ok(self.advance())
        } else {
            Err(self.unexpected(expected))
        }
    }

    fn is_type(&self, allow_void: bool) -> bool {
        matches!(
            self.current_token().kind,
            TokenKind::IntType
                | TokenKind::FloatType
                | TokenKind::BoolType
                | TokenKind::CharType
                | TokenKind::StringType
        ) || (allow_void && matches!(self.current_token().kind, TokenKind::VoidType))
    }

    fn next_is_assignment(&self) -> bool {
        self.tokens
            .get(self.current + 1)
            .is_some_and(|token| matches!(token.kind, TokenKind::Assign))
    }

    fn matches(&self, predicate: impl FnOnce(&TokenKind) -> bool) -> bool {
        predicate(&self.current_token().kind)
    }

    fn at_end(&self) -> bool {
        matches!(self.current_token().kind, TokenKind::EndOfFile)
    }

    fn advance(&mut self) -> Token {
        let token = self.current_token().clone();
        if !matches!(token.kind, TokenKind::EndOfFile) {
            self.current += 1;
        }
        token
    }

    fn current_token(&self) -> &Token {
        &self.tokens[self.current]
    }

    fn unexpected(&self, expected: &str) -> Diagnostic {
        let token = self.current_token();
        Diagnostic::new(
            format!("expected {expected}, found {}", describe_token(&token.kind)),
            token.span,
        )
    }
}

fn literal_expression(literal: Literal, span: SourceSpan) -> Expression {
    Expression {
        kind: ExpressionKind::Literal(literal),
        span,
    }
}

fn binary_operator(kind: &TokenKind) -> Option<(BinaryOperator, u8)> {
    match kind {
        TokenKind::OrOr => Some((BinaryOperator::Or, 1)),
        TokenKind::AndAnd => Some((BinaryOperator::And, 2)),
        TokenKind::Equal => Some((BinaryOperator::Equal, 3)),
        TokenKind::NotEqual => Some((BinaryOperator::NotEqual, 3)),
        TokenKind::Less => Some((BinaryOperator::Less, 4)),
        TokenKind::LessEqual => Some((BinaryOperator::LessEqual, 4)),
        TokenKind::Greater => Some((BinaryOperator::Greater, 4)),
        TokenKind::GreaterEqual => Some((BinaryOperator::GreaterEqual, 4)),
        TokenKind::Plus => Some((BinaryOperator::Add, 5)),
        TokenKind::Minus => Some((BinaryOperator::Subtract, 5)),
        TokenKind::Star => Some((BinaryOperator::Multiply, 6)),
        TokenKind::Slash => Some((BinaryOperator::Divide, 6)),
        TokenKind::Percent => Some((BinaryOperator::Remainder, 6)),
        _ => None,
    }
}

fn describe_token(kind: &TokenKind) -> String {
    match kind {
        TokenKind::Identifier(_) => "identifier".to_owned(),
        TokenKind::Integer(_) => "integer literal".to_owned(),
        TokenKind::Float(_) => "floating-point literal".to_owned(),
        TokenKind::String(_) => "string literal".to_owned(),
        TokenKind::Character(_) => "character literal".to_owned(),
        TokenKind::Function => "`function`".to_owned(),
        TokenKind::Let => "`let`".to_owned(),
        TokenKind::Const => "`const`".to_owned(),
        TokenKind::Return => "`return`".to_owned(),
        TokenKind::True => "`true`".to_owned(),
        TokenKind::False => "`false`".to_owned(),
        TokenKind::IntType => "`int`".to_owned(),
        TokenKind::FloatType => "`float`".to_owned(),
        TokenKind::BoolType => "`bool`".to_owned(),
        TokenKind::CharType => "`char`".to_owned(),
        TokenKind::StringType => "`string`".to_owned(),
        TokenKind::VoidType => "`void`".to_owned(),
        TokenKind::LeftParen => "`(`".to_owned(),
        TokenKind::RightParen => "`)`".to_owned(),
        TokenKind::LeftBrace => "`{`".to_owned(),
        TokenKind::RightBrace => "`}`".to_owned(),
        TokenKind::Comma => "`,`".to_owned(),
        TokenKind::Semicolon => "`;`".to_owned(),
        TokenKind::Assign => "`=`".to_owned(),
        TokenKind::Equal => "`==`".to_owned(),
        TokenKind::NotEqual => "`!=`".to_owned(),
        TokenKind::Less => "`<`".to_owned(),
        TokenKind::LessEqual => "`<=`".to_owned(),
        TokenKind::Greater => "`>`".to_owned(),
        TokenKind::GreaterEqual => "`>=`".to_owned(),
        TokenKind::Plus => "`+`".to_owned(),
        TokenKind::Minus => "`-`".to_owned(),
        TokenKind::Star => "`*`".to_owned(),
        TokenKind::Slash => "`/`".to_owned(),
        TokenKind::Percent => "`%`".to_owned(),
        TokenKind::Bang => "`!`".to_owned(),
        TokenKind::AndAnd => "`&&`".to_owned(),
        TokenKind::OrOr => "`||`".to_owned(),
        TokenKind::EndOfFile => "end of file".to_owned(),
    }
}
