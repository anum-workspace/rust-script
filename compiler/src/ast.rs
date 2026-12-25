use crate::diagnostics::SourceSpan;

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub classes: Vec<ClassDeclaration>,
    pub functions: Vec<FunctionDeclaration>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClassDeclaration {
    pub name: String,
    pub fields: Vec<ClassField>,
    pub constructor_parameters: Vec<Parameter>,
    pub constructor_body: Block,
    pub methods: Vec<FunctionDeclaration>,
    pub span: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClassField {
    pub type_name: TypeName,
    pub name: String,
    pub span: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FunctionDeclaration {
    pub is_async: bool,
    pub return_type: TypeName,
    pub name: String,
    pub symbol: String,
    pub type_parameters: Vec<String>,
    pub parameters: Vec<Parameter>,
    pub body: Block,
    pub span: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParsedModule {
    pub program: Program,
    pub imports: Vec<ImportDeclaration>,
    pub exported_functions: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportDeclaration {
    pub path: String,
    pub items: Vec<ImportItem>,
    pub span: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportItem {
    pub imported_name: String,
    pub local_name: String,
    pub span: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Parameter {
    pub type_name: TypeName,
    pub name: String,
    pub span: SourceSpan,
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum TypeName {
    Int,
    Float,
    Bool,
    Char,
    String,
    Void,
    Class(String),
    IntArray,
    FloatArray,
    BoolArray,
    CharArray,
    StringArray,
    TypeParameter(String),
    Record(Vec<RecordFieldType>),
    Function {
        parameter_types: Vec<TypeName>,
        return_type: Box<TypeName>,
    },
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct RecordFieldType {
    pub name: String,
    pub type_name: TypeName,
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
    Throw(ThrowStatement),
    Block(Block),
    If(IfStatement),
    While(WhileStatement),
    TryCatch(TryCatchStatement),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThrowStatement {
    pub value: Expression,
    pub span: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TryCatchStatement {
    pub try_block: Block,
    pub error_name: String,
    pub catch_block: Block,
    pub span: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IfStatement {
    pub condition: Expression,
    pub then_block: Block,
    pub else_block: Option<Block>,
    pub span: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WhileStatement {
    pub condition: Expression,
    pub body: Block,
    pub span: SourceSpan,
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
    pub target: AssignmentTarget,
    pub value: Expression,
    pub span: SourceSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AssignmentTarget {
    Variable(String),
    ArrayIndex { name: String, index: Expression },
    Property { object: String, name: String },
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
    Array(Vec<Expression>),
    Index {
        array: Box<Expression>,
        index: Box<Expression>,
    },
    RecordLiteral(Vec<ObjectField>),
    Lambda {
        parameters: Vec<Parameter>,
        body: Box<Expression>,
    },
    Await(Box<Expression>),
    Property {
        object: Box<Expression>,
        name: String,
    },
    Call {
        function: String,
        display_name: String,
        arguments: Vec<Expression>,
    },
    New {
        class_name: String,
        arguments: Vec<Expression>,
    },
    MethodCall {
        receiver: Box<Expression>,
        method_name: String,
        arguments: Vec<Expression>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObjectField {
    pub name: String,
    pub value: Expression,
    pub span: SourceSpan,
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
