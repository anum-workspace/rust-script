use crate::diagnostics::SourceSpan;

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub functions: Vec<FunctionDeclaration>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FunctionDeclaration {
    pub return_type: TypeName,
    pub name: String,
    pub parameters: Vec<Parameter>,
    pub body: Block,
    pub span: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Parameter {
    pub type_name: TypeName,
    pub name: String,
    pub span: SourceSpan,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TypeName {
    Int,
    Float,
    Bool,
    Char,
    String,
    Void,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub statements: Vec<Statement>,
    pub span: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Statement {
    VariableDeclaration(VariableDeclaration),
    Assignment(Assignment),
    Expression(Expression),
    Return(ReturnStatement),
    Block(Block),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mutability {
    Mutable,
    Immutable,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VariableDeclaration {
    pub mutability: Mutability,
    pub type_annotation: Option<TypeName>,
    pub name: String,
    pub initializer: Expression,
    pub span: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Assignment {
    pub name: String,
    pub value: Expression,
    pub span: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReturnStatement {
    pub value: Option<Expression>,
    pub span: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Expression {
    pub kind: ExpressionKind,
    pub span: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExpressionKind {
    Identifier(String),
    Literal(Literal),
    Unary {
        operator: UnaryOperator,
        operand: Box<Expression>,
    },
    Binary {
        left: Box<Expression>,
        operator: BinaryOperator,
        right: Box<Expression>,
    },
    Call {
        function: String,
        arguments: Vec<Expression>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Literal {
    Integer(i64),
    Float(f64),
    Boolean(bool),
    Character(char),
    String(String),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnaryOperator {
    Negate,
    Not,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BinaryOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Equal,
    NotEqual,
    And,
    Or,
}
