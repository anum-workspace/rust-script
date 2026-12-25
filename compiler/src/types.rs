use std::collections::HashMap;
use std::fmt;

use crate::ast::{RecordFieldType, TypeName};

impl TypeName {
    pub fn is_numeric(&self) -> bool {
        matches!(self, Self::Int | Self::Float)
    }

    pub fn is_value_type(&self) -> bool {
        matches!(
            self,
            Self::Int | Self::Float | Self::Bool | Self::Char | Self::String
        )
    }

    pub fn array_element(&self) -> Option<Self> {
        match self {
            Self::IntArray => Some(Self::Int),
            Self::FloatArray => Some(Self::Float),
            Self::BoolArray => Some(Self::Bool),
            Self::CharArray => Some(Self::Char),
            Self::StringArray => Some(Self::String),
            _ => None,
        }
    }

    pub fn array_of(element: &Self) -> Option<Self> {
        match element {
            Self::Int => Some(Self::IntArray),
            Self::Float => Some(Self::FloatArray),
            Self::Bool => Some(Self::BoolArray),
            Self::Char => Some(Self::CharArray),
            Self::String => Some(Self::StringArray),
            _ => None,
        }
    }

    pub fn substitute_type_parameters(&self, substitutions: &HashMap<String, Self>) -> Self {
        match self {
            Self::TypeParameter(name) => substitutions
                .get(name)
                .cloned()
                .unwrap_or_else(|| self.clone()),
            Self::Record(fields) => Self::Record(
                fields
                    .iter()
                    .map(|field| RecordFieldType {
                        name: field.name.clone(),
                        type_name: field.type_name.substitute_type_parameters(substitutions),
                    })
                    .collect(),
            ),
            Self::Function {
                parameter_types,
                return_type,
            } => Self::Function {
                parameter_types: parameter_types
                    .iter()
                    .map(|type_name| type_name.substitute_type_parameters(substitutions))
                    .collect(),
                return_type: Box::new(return_type.substitute_type_parameters(substitutions)),
            },
            _ => self.clone(),
        }
    }
}

impl fmt::Display for TypeName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Int => "int",
            Self::Float => "float",
            Self::Bool => "bool",
            Self::Char => "char",
            Self::String => "string",
            Self::Void => "void",
            Self::Class(name) => return formatter.write_str(name),
            Self::IntArray => "int[]",
            Self::FloatArray => "float[]",
            Self::BoolArray => "bool[]",
            Self::CharArray => "char[]",
            Self::StringArray => "string[]",
            Self::TypeParameter(name) => return formatter.write_str(name),
            Self::Record(fields) => {
                write!(formatter, "{{")?;
                for (index, field) in fields.iter().enumerate() {
                    if index > 0 {
                        write!(formatter, ", ")?;
                    }
                    write!(formatter, "{}: {}", field.name, field.type_name)?;
                }
                return write!(formatter, "}}");
            }
            Self::Function {
                parameter_types,
                return_type,
            } => {
                write!(formatter, "(")?;
                for (index, parameter_type) in parameter_types.iter().enumerate() {
                    if index > 0 {
                        write!(formatter, ", ")?;
                    }
                    write!(formatter, "{parameter_type}")?;
                }
                return write!(formatter, ") -> {return_type}");
            }
        };
        formatter.write_str(name)
    }
}
