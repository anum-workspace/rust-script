use crate::ast::{BinaryOperator, Literal, TypeName, UnaryOperator};

pub(crate) fn infer_literal_type(literal: &Literal) -> TypeName {
    match literal {
        Literal::Integer(_) => TypeName::Int,
        Literal::Float(_) => TypeName::Float,
        Literal::Boolean(_) => TypeName::Bool,
        Literal::Character(_) => TypeName::Char,
        Literal::String(_) => TypeName::String,
    }
}

pub(crate) fn infer_unary_type(operator: UnaryOperator, operand: TypeName) -> Option<TypeName> {
    match (operator, operand) {
        (UnaryOperator::Negate, TypeName::Int) => Some(TypeName::Int),
        (UnaryOperator::Negate, TypeName::Float) => Some(TypeName::Float),
        (UnaryOperator::Not, TypeName::Bool) => Some(TypeName::Bool),
        _ => None,
    }
}

pub(crate) fn infer_binary_type(
    operator: BinaryOperator,
    left: TypeName,
    right: TypeName,
) -> Option<TypeName> {
    use BinaryOperator::{
        Add, And, Divide, Equal, Greater, GreaterEqual, Less, LessEqual, Multiply, NotEqual, Or,
        Remainder, Subtract,
    };

    match operator {
        Add if left == TypeName::String && right == TypeName::String => Some(TypeName::String),
        Add | Subtract | Multiply | Divide if left == right && left.is_numeric() => Some(left),
        Remainder if left == TypeName::Int && right == TypeName::Int => Some(TypeName::Int),
        Less | LessEqual | Greater | GreaterEqual if left == right && left.is_numeric() => {
            Some(TypeName::Bool)
        }
        Equal | NotEqual if left == right && left.is_value_type() => Some(TypeName::Bool),
        And | Or if left == TypeName::Bool && right == TypeName::Bool => Some(TypeName::Bool),
        _ => None,
    }
}
