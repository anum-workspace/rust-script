use crate::ast::{
    Assignment, AssignmentTarget, BinaryOperator, Block, ClassDeclaration, ClassField, Expression,
    ExpressionKind, FunctionDeclaration, IfStatement, ImportDeclaration, ImportItem, Literal,
    Mutability, ObjectField, Parameter, ParsedModule, Program, ReturnStatement, Statement,
    ThrowStatement, TryCatchStatement, TypeName, UnaryOperator, VariableDeclaration,
    WhileStatement,
};
use crate::diagnostics::{Diagnostic, SourceLocation, SourceSpan};
use crate::lexer::{Token, TokenKind};

/// Parse a complete token stream produced by the RustScript lexer.
pub fn parse(tokens: &[Token]) -> Result<Program, Vec<Diagnostic>> {
    let module = parse_module(tokens)?;
    if let Some(import) = module.imports.first() {
        return Err(vec![Diagnostic::new(
            "module imports require module-graph resolution",
            import.span,
        )]);
    }
    if let Some(exported_name) = module.exported_functions.first() {
        if let Some(function) = module
            .program
            .functions
            .iter()
            .find(|function| function.name == *exported_name)
        {
            return Err(vec![Diagnostic::new(
                "module exports require module-graph resolution",
                function.span,
            )]);
        }
    }
    Ok(module.program)
}

/// Parse a source file, including its top-level imports and exports.
pub fn parse_module(tokens: &[Token]) -> Result<ParsedModule, Vec<Diagnostic>> {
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
        .parse_module()
        .map_err(|diagnostic| vec![diagnostic])
}

struct Parser<'tokens> {
    tokens: &'tokens [Token],
    current: usize,
    type_parameters: HashSet<String>,
    class_names: HashSet<String>,
}

impl<'tokens> Parser<'tokens> {
    fn new(tokens: &'tokens [Token]) -> Self {
        let class_names = tokens
            .windows(2)
            .filter_map(|pair| {
                if matches!(pair[0].kind, TokenKind::Class) {
                    if let TokenKind::Identifier(name) = &pair[1].kind {
                        return Some(name.clone());
                    }
                }
                None
            })
            .collect();
        Self {
            tokens,
            current: 0,
            type_parameters: HashSet::new(),
            class_names,
        }
    }

    fn parse_module(&mut self) -> Result<ParsedModule, Diagnostic> {
        let mut functions = Vec::new();
        let mut classes = Vec::new();
        let mut imports = Vec::new();
        let mut exported_functions = Vec::new();
        while !self.at_end() {
            if self.matches(|kind| matches!(kind, TokenKind::Import)) {
                imports.push(self.parse_import()?);
            } else if self.matches(|kind| matches!(kind, TokenKind::Class)) {
                classes.push(self.parse_class_declaration()?);
            } else {
                let exported = self.matches(|kind| matches!(kind, TokenKind::Export));
                if exported {
                    self.advance();
                }
                let function = self.parse_function()?;
                if exported {
                    exported_functions.push(function.name.clone());
                }
                functions.push(function);
            }
        }
        Ok(ParsedModule {
            program: Program { classes, functions },
            imports,
            exported_functions,
        })
    }

    fn parse_import(&mut self) -> Result<ImportDeclaration, Diagnostic> {
        let start = self.advance().span.start;
        self.expect_kind("`{` after `import`", |kind| {
            matches!(kind, TokenKind::LeftBrace)
        })?;
        let mut items = Vec::new();
        if !self.matches(|kind| matches!(kind, TokenKind::RightBrace)) {
            loop {
                let (imported_name, name_span) = self.expect_identifier()?;
                let (local_name, end) = if self.matches(|kind| matches!(kind, TokenKind::As)) {
                    self.advance();
                    let (alias, alias_span) = self.expect_identifier()?;
                    (alias, alias_span.end)
                } else {
                    (imported_name.clone(), name_span.end)
                };
                items.push(ImportItem {
                    imported_name,
                    local_name,
                    span: SourceSpan::new(name_span.start, end),
                });
                if !self.matches(|kind| matches!(kind, TokenKind::Comma)) {
                    break;
                }
                self.advance();
            }
        }
        self.expect_kind("`}` after imported names", |kind| {
            matches!(kind, TokenKind::RightBrace)
        })?;
        self.expect_kind("`from` after imported names", |kind| {
            matches!(kind, TokenKind::From)
        })?;
        let path_token = self.advance();
        let TokenKind::String(path) = path_token.kind else {
            return Err(Diagnostic::new(
                format!(
                    "expected a string module path, found {}",
                    describe_token(&path_token.kind)
                ),
                path_token.span,
            ));
        };
        let semicolon = self.expect_kind("`;` after import", |kind| {
            matches!(kind, TokenKind::Semicolon)
        })?;
        Ok(ImportDeclaration {
            path,
            items,
            span: SourceSpan::new(start, semicolon.span.end),
        })
    }

    fn parse_function(&mut self) -> Result<FunctionDeclaration, Diagnostic> {
        let is_async = self.matches(|kind| matches!(kind, TokenKind::Async));
        if is_async {
            self.advance();
        }
        let (return_type, return_type_span) = self.parse_type(true)?;
        self.expect_kind("`function` keyword", |kind| {
            matches!(kind, TokenKind::Function)
        })?;
        let (name, _) = self.expect_identifier()?;
        let type_parameters = self.parse_type_parameters()?;
        self.type_parameters = type_parameters.iter().cloned().collect();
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
        self.type_parameters.clear();
        Ok(FunctionDeclaration {
            is_async,
            return_type,
            symbol: name.clone(),
            name,
            type_parameters,
            parameters,
            span: SourceSpan::new(return_type_span.start, body.span.end),
            body,
        })
    }

    fn parse_class_declaration(&mut self) -> Result<ClassDeclaration, Diagnostic> {
        let start = self.advance().span.start;
        let (name, _) = self.expect_identifier()?;
        self.expect_kind("`{` after class name", |kind| {
            matches!(kind, TokenKind::LeftBrace)
        })?;

        let mut fields = Vec::new();
        let mut constructor_parameters = None;
        let mut constructor_body = None;
        let mut methods = Vec::new();
        while !self.matches(|kind| matches!(kind, TokenKind::RightBrace)) && !self.at_end() {
            if self.matches(|kind| matches!(kind, TokenKind::Constructor)) {
                let constructor_token = self.advance();
                if constructor_parameters.is_some() {
                    return Err(Diagnostic::new(
                        format!("class `{name}` already declares a constructor"),
                        constructor_token.span,
                    ));
                }
                self.expect_kind("`(` after `constructor`", |kind| {
                    matches!(kind, TokenKind::LeftParen)
                })?;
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
                self.expect_kind("`)` after constructor parameters", |kind| {
                    matches!(kind, TokenKind::RightParen)
                })?;
                constructor_body = Some(self.parse_block()?);
                constructor_parameters = Some(parameters);
            } else if self.is_class_method_start() {
                let mut method = self.parse_function()?;
                method.symbol = format!("{name}::{}", method.name);
                methods.push(method);
            } else {
                let (type_name, type_span) = self.parse_type(false)?;
                let (field_name, _) = self.expect_identifier()?;
                let semicolon = self.expect_kind("`;` after class field", |kind| {
                    matches!(kind, TokenKind::Semicolon)
                })?;
                fields.push(ClassField {
                    type_name,
                    name: field_name,
                    span: SourceSpan::new(type_span.start, semicolon.span.end),
                });
            }
        }

        let close = self.expect_kind("`}` after class body", |kind| {
            matches!(kind, TokenKind::RightBrace)
        })?;
        let constructor_parameters = constructor_parameters.ok_or_else(|| {
            Diagnostic::new(
                format!("class `{name}` must declare a constructor"),
                SourceSpan::new(start, close.span.end),
            )
        })?;
        let constructor_body =
            constructor_body.expect("constructor body is set with its parameters");
        Ok(ClassDeclaration {
            name,
            fields,
            constructor_parameters,
            constructor_body,
            methods,
            span: SourceSpan::new(start, close.span.end),
        })
    }

    fn is_class_method_start(&self) -> bool {
        if self.matches(|kind| matches!(kind, TokenKind::Async)) {
            return true;
        }
        if !self.is_type(true) {
            return false;
        }
        let type_end = if self
            .tokens
            .get(self.current + 1)
            .is_some_and(|token| matches!(token.kind, TokenKind::LeftBracket))
        {
            self.current + 3
        } else {
            self.current + 1
        };
        self.tokens
            .get(type_end)
            .is_some_and(|token| matches!(token.kind, TokenKind::Function))
    }

    fn parse_type_parameters(&mut self) -> Result<Vec<String>, Diagnostic> {
        if !self.matches(|kind| matches!(kind, TokenKind::Less)) {
            return Ok(Vec::new());
        }
        self.advance();
        let mut type_parameters = Vec::new();
        let mut seen = HashSet::new();
        loop {
            let (name, span) = self.expect_identifier()?;
            if !seen.insert(name.clone()) {
                return Err(Diagnostic::new(
                    format!("type parameter `{name}` is already declared"),
                    span,
                ));
            }
            type_parameters.push(name);
            if !self.matches(|kind| matches!(kind, TokenKind::Comma)) {
                break;
            }
            self.advance();
        }
        self.expect_kind("`>` after type parameters", |kind| {
            matches!(kind, TokenKind::Greater)
        })?;
        Ok(type_parameters)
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
            TokenKind::Throw => self.parse_throw_statement(),
            TokenKind::If => self.parse_if_statement(),
            TokenKind::While => self.parse_while_statement(),
            TokenKind::Try => self.parse_try_catch_statement(),
            TokenKind::LeftBrace => self.parse_block().map(Statement::Block),
            TokenKind::IntType
            | TokenKind::FloatType
            | TokenKind::BoolType
            | TokenKind::CharType
            | TokenKind::StringType => self.parse_typed_declaration(),
            TokenKind::Identifier(name)
                if (self.type_parameters.contains(name) || self.class_names.contains(name))
                    && self.next_is_typed_declaration() =>
            {
                self.parse_typed_declaration()
            }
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
        let target = if self.matches(|kind| matches!(kind, TokenKind::LeftBracket)) {
            self.advance();
            let index = self.parse_expression(0)?;
            self.expect_kind("`]`", |kind| matches!(kind, TokenKind::RightBracket))?;
            AssignmentTarget::ArrayIndex { name, index }
        } else if self.matches(|kind| matches!(kind, TokenKind::Dot)) {
            self.advance();
            let (property, _) = self.expect_identifier()?;
            AssignmentTarget::Property {
                object: name,
                name: property,
            }
        } else {
            AssignmentTarget::Variable(name)
        };
        self.expect_kind("`=`", |kind| matches!(kind, TokenKind::Assign))?;
        let value = self.parse_expression(0)?;
        let semicolon = self.expect_kind("`;`", |kind| matches!(kind, TokenKind::Semicolon))?;
        Ok(Statement::Assignment(Assignment {
            target,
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

    fn parse_throw_statement(&mut self) -> Result<Statement, Diagnostic> {
        let start = self.advance().span.start;
        let value = self.parse_expression(0)?;
        let semicolon = self.expect_kind("`;` after thrown value", |kind| {
            matches!(kind, TokenKind::Semicolon)
        })?;
        Ok(Statement::Throw(ThrowStatement {
            value,
            span: SourceSpan::new(start, semicolon.span.end),
        }))
    }

    fn parse_try_catch_statement(&mut self) -> Result<Statement, Diagnostic> {
        let start = self.advance().span.start;
        let try_block = self.parse_block()?;
        self.expect_kind("`catch` after `try` block", |kind| {
            matches!(kind, TokenKind::Catch)
        })?;
        self.expect_kind("`(` after `catch`", |kind| {
            matches!(kind, TokenKind::LeftParen)
        })?;
        self.expect_kind("`string` catch parameter type", |kind| {
            matches!(kind, TokenKind::StringType)
        })?;
        let (error_name, _) = self.expect_identifier()?;
        self.expect_kind("`)` after catch parameter", |kind| {
            matches!(kind, TokenKind::RightParen)
        })?;
        let catch_block = self.parse_block()?;
        Ok(Statement::TryCatch(TryCatchStatement {
            span: SourceSpan::new(start, catch_block.span.end),
            try_block,
            error_name,
            catch_block,
        }))
    }

    fn parse_if_statement(&mut self) -> Result<Statement, Diagnostic> {
        let start = self.advance().span.start;
        self.expect_kind("`(` after `if`", |kind| {
            matches!(kind, TokenKind::LeftParen)
        })?;
        let condition = self.parse_expression(0)?;
        self.expect_kind("`)` after the `if` condition", |kind| {
            matches!(kind, TokenKind::RightParen)
        })?;
        let then_block = self.parse_block()?;
        let else_block = if self.matches(|kind| matches!(kind, TokenKind::Else)) {
            self.advance();
            Some(self.parse_block()?)
        } else {
            None
        };
        let end = else_block
            .as_ref()
            .map_or(then_block.span.end, |block| block.span.end);
        Ok(Statement::If(IfStatement {
            condition,
            then_block,
            else_block,
            span: SourceSpan::new(start, end),
        }))
    }

    fn parse_while_statement(&mut self) -> Result<Statement, Diagnostic> {
        let start = self.advance().span.start;
        self.expect_kind("`(` after `while`", |kind| {
            matches!(kind, TokenKind::LeftParen)
        })?;
        let condition = self.parse_expression(0)?;
        self.expect_kind("`)` after the `while` condition", |kind| {
            matches!(kind, TokenKind::RightParen)
        })?;
        let body = self.parse_block()?;
        Ok(Statement::While(WhileStatement {
            condition,
            span: SourceSpan::new(start, body.span.end),
            body,
        }))
    }

    fn parse_call_statement(&mut self) -> Result<Statement, Diagnostic> {
        let expression = self.parse_expression(0)?;
        if !matches!(
            expression.kind,
            ExpressionKind::Call { .. }
                | ExpressionKind::Await(_)
                | ExpressionKind::MethodCall { .. }
        ) {
            return Err(Diagnostic::new(
                "only function calls, method calls, and awaited calls may be used as expression statements",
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
        if self.matches(|kind| matches!(kind, TokenKind::Await)) {
            let token = self.advance();
            let operand = self.parse_expression(7)?;
            return Ok(Expression {
                span: SourceSpan::new(token.span.start, operand.span.end),
                kind: ExpressionKind::Await(Box::new(operand)),
            });
        }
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
        let mut expression = match token.kind {
            TokenKind::Identifier(name) => {
                self.advance();
                if self.matches(|kind| matches!(kind, TokenKind::LeftParen)) {
                    self.parse_call_expression(name, token.span.start)?
                } else {
                    Expression {
                        kind: ExpressionKind::Identifier(name),
                        span: token.span,
                    }
                }
            }
            TokenKind::Integer(value) => {
                self.advance();
                literal_expression(Literal::Integer(value), token.span)
            }
            TokenKind::Float(value) => {
                self.advance();
                literal_expression(Literal::Float(value), token.span)
            }
            TokenKind::String(value) => {
                self.advance();
                literal_expression(Literal::String(value), token.span)
            }
            TokenKind::Character(value) => {
                self.advance();
                literal_expression(Literal::Character(value), token.span)
            }
            TokenKind::True => {
                self.advance();
                literal_expression(Literal::Boolean(true), token.span)
            }
            TokenKind::False => {
                self.advance();
                literal_expression(Literal::Boolean(false), token.span)
            }
            TokenKind::New => self.parse_new_expression()?,
            TokenKind::LeftParen => {
                if self.is_lambda_start() {
                    self.parse_lambda_expression()?
                } else {
                    self.advance();
                    let mut expression = self.parse_expression(0)?;
                    let close =
                        self.expect_kind("`)`", |kind| matches!(kind, TokenKind::RightParen))?;
                    expression.span = SourceSpan::new(token.span.start, close.span.end);
                    expression
                }
            }
            TokenKind::LeftBracket => self.parse_array_literal()?,
            TokenKind::LeftBrace => self.parse_record_literal()?,
            _ => return Err(self.unexpected("an expression")),
        };

        loop {
            if self.matches(|kind| matches!(kind, TokenKind::LeftBracket)) {
                self.advance();
                let index = self.parse_expression(0)?;
                let close =
                    self.expect_kind("`]`", |kind| matches!(kind, TokenKind::RightBracket))?;
                let start = expression.span.start;
                expression = Expression {
                    kind: ExpressionKind::Index {
                        array: Box::new(expression),
                        index: Box::new(index),
                    },
                    span: SourceSpan::new(start, close.span.end),
                };
            } else if self.matches(|kind| matches!(kind, TokenKind::Dot)) {
                self.advance();
                let (name, name_span) = self.expect_identifier()?;
                let start = expression.span.start;
                if self.matches(|kind| matches!(kind, TokenKind::LeftParen)) {
                    let arguments = self.parse_call_arguments()?;
                    let end = self.tokens[self.current - 1].span.end;
                    expression = Expression {
                        kind: ExpressionKind::MethodCall {
                            receiver: Box::new(expression),
                            method_name: name,
                            arguments,
                        },
                        span: SourceSpan::new(start, end),
                    };
                } else {
                    expression = Expression {
                        kind: ExpressionKind::Property {
                            object: Box::new(expression),
                            name,
                        },
                        span: SourceSpan::new(start, name_span.end),
                    };
                }
            } else {
                break;
            }
        }
        Ok(expression)
    }

    fn parse_array_literal(&mut self) -> Result<Expression, Diagnostic> {
        let open = self.expect_kind("`[`", |kind| matches!(kind, TokenKind::LeftBracket))?;
        let mut elements = Vec::new();
        if !self.matches(|kind| matches!(kind, TokenKind::RightBracket)) {
            loop {
                elements.push(self.parse_expression(0)?);
                if !self.matches(|kind| matches!(kind, TokenKind::Comma)) {
                    break;
                }
                self.advance();
                if self.matches(|kind| matches!(kind, TokenKind::RightBracket)) {
                    break;
                }
            }
        }
        let close = self.expect_kind("`]`", |kind| matches!(kind, TokenKind::RightBracket))?;
        Ok(Expression {
            kind: ExpressionKind::Array(elements),
            span: SourceSpan::new(open.span.start, close.span.end),
        })
    }

    fn parse_record_literal(&mut self) -> Result<Expression, Diagnostic> {
        let open = self.expect_kind("`{`", |kind| matches!(kind, TokenKind::LeftBrace))?;
        let mut fields = Vec::new();
        if !self.matches(|kind| matches!(kind, TokenKind::RightBrace)) {
            loop {
                let (name, name_span) = self.expect_identifier()?;
                self.expect_kind("`:` after record field name", |kind| {
                    matches!(kind, TokenKind::Colon)
                })?;
                let value = self.parse_expression(0)?;
                fields.push(ObjectField {
                    name,
                    span: SourceSpan::new(name_span.start, value.span.end),
                    value,
                });
                if !self.matches(|kind| matches!(kind, TokenKind::Comma)) {
                    break;
                }
                self.advance();
                if self.matches(|kind| matches!(kind, TokenKind::RightBrace)) {
                    break;
                }
            }
        }
        let close = self.expect_kind("`}`", |kind| matches!(kind, TokenKind::RightBrace))?;
        Ok(Expression {
            kind: ExpressionKind::RecordLiteral(fields),
            span: SourceSpan::new(open.span.start, close.span.end),
        })
    }

    fn parse_call_expression(
        &mut self,
        function: String,
        start: SourceLocation,
    ) -> Result<Expression, Diagnostic> {
        let arguments = self.parse_call_arguments()?;
        let close = self.tokens[self.current - 1].span;
        Ok(Expression {
            kind: ExpressionKind::Call {
                display_name: function.clone(),
                function,
                arguments,
            },
            span: SourceSpan::new(start, close.end),
        })
    }

    fn parse_new_expression(&mut self) -> Result<Expression, Diagnostic> {
        let start = self.advance().span.start;
        let (class_name, _) = self.expect_identifier()?;
        let arguments = self.parse_call_arguments()?;
        let end = self.tokens[self.current - 1].span.end;
        Ok(Expression {
            kind: ExpressionKind::New {
                class_name,
                arguments,
            },
            span: SourceSpan::new(start, end),
        })
    }

    fn parse_call_arguments(&mut self) -> Result<Vec<Expression>, Diagnostic> {
        self.expect_kind("`(`", |kind| matches!(kind, TokenKind::LeftParen))?;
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

        self.expect_kind("`)`", |kind| matches!(kind, TokenKind::RightParen))?;
        Ok(arguments)
    }

    fn parse_lambda_expression(&mut self) -> Result<Expression, Diagnostic> {
        let open = self.expect_kind("`(`", |kind| matches!(kind, TokenKind::LeftParen))?;
        let mut parameters = Vec::new();
        if !self.matches(|kind| matches!(kind, TokenKind::RightParen)) {
            loop {
                let (type_name, type_span) = self.parse_type(false)?;
                let (name, name_span) = self.expect_identifier()?;
                parameters.push(Parameter {
                    type_name,
                    name,
                    span: SourceSpan::new(type_span.start, name_span.end),
                });
                if !self.matches(|kind| matches!(kind, TokenKind::Comma)) {
                    break;
                }
                self.advance();
            }
        }
        self.expect_kind("`)`", |kind| matches!(kind, TokenKind::RightParen))?;
        self.expect_kind("`=>`", |kind| matches!(kind, TokenKind::FatArrow))?;
        let body = self.parse_expression(0)?;
        let end = body.span.end;
        Ok(Expression {
            kind: ExpressionKind::Lambda {
                parameters,
                body: Box::new(body),
            },
            span: SourceSpan::new(open.span.start, end),
        })
    }

    fn parse_type(&mut self, allow_void: bool) -> Result<(TypeName, SourceSpan), Diagnostic> {
        let token = self.current_token().clone();
        let mut type_name = match token.kind {
            TokenKind::IntType => TypeName::Int,
            TokenKind::FloatType => TypeName::Float,
            TokenKind::BoolType => TypeName::Bool,
            TokenKind::CharType => TypeName::Char,
            TokenKind::StringType => TypeName::String,
            TokenKind::VoidType if allow_void => TypeName::Void,
            TokenKind::Identifier(name) if self.type_parameters.contains(&name) => {
                TypeName::TypeParameter(name)
            }
            TokenKind::Identifier(name) if self.class_names.contains(&name) => {
                TypeName::Class(name)
            }
            TokenKind::Identifier(name) => TypeName::TypeParameter(name),
            _ => return Err(self.unexpected("a type")),
        };
        self.advance();
        let mut end = token.span.end;
        if self.matches(|kind| matches!(kind, TokenKind::LeftBracket)) {
            self.advance();
            let close = self.expect_kind("`]` in array type", |kind| {
                matches!(kind, TokenKind::RightBracket)
            })?;
            let Some(array_type) = TypeName::array_of(&type_name) else {
                return Err(Diagnostic::new(
                    "array element type must be a non-void primitive type",
                    SourceSpan::new(token.span.start, close.span.end),
                ));
            };
            type_name = array_type;
            end = close.span.end;
        }
        Ok((type_name, SourceSpan::new(token.span.start, end)))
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
            || matches!(
                &self.current_token().kind,
                TokenKind::Identifier(name)
                    if self.type_parameters.contains(name) || self.class_names.contains(name)
            )
    }

    fn next_is_typed_declaration(&self) -> bool {
        self.tokens
            .get(self.current + 1)
            .is_some_and(|token| matches!(token.kind, TokenKind::Identifier(_)))
    }

    fn is_lambda_start(&self) -> bool {
        if !self
            .tokens
            .get(self.current + 1)
            .is_some_and(|token| matches!(token.kind, TokenKind::RightParen))
        {
            return self.tokens.get(self.current + 1).is_some_and(|token| {
                matches!(
                    token.kind,
                    TokenKind::IntType
                        | TokenKind::FloatType
                        | TokenKind::BoolType
                        | TokenKind::CharType
                        | TokenKind::StringType
                ) || matches!(
                    &token.kind,
                    TokenKind::Identifier(name)
                        if self.type_parameters.contains(name) || self.class_names.contains(name)
                )
            });
        }
        self.tokens
            .get(self.current + 2)
            .is_some_and(|token| matches!(token.kind, TokenKind::FatArrow))
    }

    fn next_is_assignment(&self) -> bool {
        if self
            .tokens
            .get(self.current + 1)
            .is_some_and(|token| matches!(token.kind, TokenKind::Assign))
        {
            return true;
        }
        if self
            .tokens
            .get(self.current + 1)
            .is_some_and(|token| matches!(token.kind, TokenKind::Dot))
        {
            return self
                .tokens
                .get(self.current + 2)
                .is_some_and(|token| matches!(token.kind, TokenKind::Identifier(_)))
                && self
                    .tokens
                    .get(self.current + 3)
                    .is_some_and(|token| matches!(token.kind, TokenKind::Assign));
        }
        if !self
            .tokens
            .get(self.current + 1)
            .is_some_and(|token| matches!(token.kind, TokenKind::LeftBracket))
        {
            return false;
        }

        let mut depth = 0usize;
        for (index, token) in self.tokens.iter().enumerate().skip(self.current + 1) {
            match token.kind {
                TokenKind::LeftBracket => depth += 1,
                TokenKind::RightBracket => {
                    depth -= 1;
                    if depth == 0 {
                        return self
                            .tokens
                            .get(index + 1)
                            .is_some_and(|next| matches!(next.kind, TokenKind::Assign));
                    }
                }
                _ => {}
            }
        }
        false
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
        TokenKind::Class => "`class`".to_owned(),
        TokenKind::Constructor => "`constructor`".to_owned(),
        TokenKind::New => "`new`".to_owned(),
        TokenKind::Async => "`async`".to_owned(),
        TokenKind::Await => "`await`".to_owned(),
        TokenKind::Import => "`import`".to_owned(),
        TokenKind::Export => "`export`".to_owned(),
        TokenKind::As => "`as`".to_owned(),
        TokenKind::From => "`from`".to_owned(),
        TokenKind::Let => "`let`".to_owned(),
        TokenKind::Const => "`const`".to_owned(),
        TokenKind::Return => "`return`".to_owned(),
        TokenKind::Throw => "`throw`".to_owned(),
        TokenKind::If => "`if`".to_owned(),
        TokenKind::Else => "`else`".to_owned(),
        TokenKind::While => "`while`".to_owned(),
        TokenKind::Try => "`try`".to_owned(),
        TokenKind::Catch => "`catch`".to_owned(),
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
        TokenKind::LeftBracket => "`[`".to_owned(),
        TokenKind::RightBracket => "`]`".to_owned(),
        TokenKind::Colon => "`:`".to_owned(),
        TokenKind::Dot => "`.`".to_owned(),
        TokenKind::Comma => "`,`".to_owned(),
        TokenKind::Semicolon => "`;`".to_owned(),
        TokenKind::Assign => "`=`".to_owned(),
        TokenKind::FatArrow => "`=>`".to_owned(),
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
use std::collections::HashSet;
