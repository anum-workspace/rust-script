use std::collections::{BTreeSet, HashMap, HashSet};
use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

use crate::ast::{
    BinaryOperator, Block, Expression, ExpressionKind, FunctionDeclaration, Literal, Mutability,
    Program, RecordFieldType, Statement, TryCatchStatement, TypeName, UnaryOperator,
    VariableDeclaration,
};
use crate::diagnostics::{Diagnostic, SourceLocation, SourceSpan};
use crate::semantic;
use crate::type_inference::{infer_binary_type, infer_literal_type, infer_unary_type};

#[derive(Debug)]
pub enum CodegenError {
    Diagnostics(Vec<Diagnostic>),
    Io {
        action: &'static str,
        path: PathBuf,
        source: io::Error,
    },
    RustCompilerFailed {
        status: ExitStatus,
        stdout: String,
        stderr: String,
    },
}

impl fmt::Display for CodegenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Diagnostics(diagnostics) => {
                for (index, diagnostic) in diagnostics.iter().enumerate() {
                    if index > 0 {
                        writeln!(formatter)?;
                    }
                    write!(formatter, "{diagnostic}")?;
                }
                Ok(())
            }
            Self::Io {
                action,
                path,
                source,
            } => write!(
                formatter,
                "failed to {action} `{}`: {source}",
                path.display()
            ),
            Self::RustCompilerFailed {
                status,
                stdout,
                stderr,
            } => write!(formatter, "rustc failed with {status}\n{stdout}{stderr}"),
        }
    }
}

impl Error for CodegenError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Diagnostics(_) | Self::RustCompilerFailed { .. } => None,
        }
    }
}

/// Generate Rust source for a semantically valid, executable RustScript program.
pub fn generate(program: &Program) -> Result<String, Vec<Diagnostic>> {
    semantic::analyze(program)?;
    validate_entry_point(program)?;
    Generator::new(program).generate(program)
}

/// Generate Rust source and invoke `rustc` to create a native executable.
///
/// The caller chooses both output paths. Their parent directories must already exist.
pub fn compile_to_executable(
    program: &Program,
    generated_rust_path: &Path,
    executable_path: &Path,
) -> Result<(), CodegenError> {
    let rust_source = generate(program).map_err(CodegenError::Diagnostics)?;
    fs::write(generated_rust_path, rust_source).map_err(|source| CodegenError::Io {
        action: "write generated Rust source",
        path: generated_rust_path.to_path_buf(),
        source,
    })?;

    let output = Command::new("rustc")
        .arg("--edition=2021")
        .arg("--crate-name")
        .arg("rustscript_program")
        .arg(generated_rust_path)
        .arg("-o")
        .arg(executable_path)
        .output()
        .map_err(|source| CodegenError::Io {
            action: "run rustc",
            path: generated_rust_path.to_path_buf(),
            source,
        })?;

    if output.status.success() {
        Ok(())
    } else {
        Err(CodegenError::RustCompilerFailed {
            status: output.status,
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }
}

fn validate_entry_point(program: &Program) -> Result<(), Vec<Diagnostic>> {
    let Some(main) = program
        .functions
        .iter()
        .find(|function| function.symbol == "main")
    else {
        let location = program
            .functions
            .first()
            .map_or(SourceLocation::new(0, 1, 1), |function| function.span.start);
        return Err(vec![Diagnostic::new(
            "an executable requires `int function main()`",
            SourceSpan::empty(location),
        )]);
    };

    if main.return_type != TypeName::Int
        || !main.parameters.is_empty()
        || !main.type_parameters.is_empty()
    {
        return Err(vec![Diagnostic::new(
            "entry point must have signature `int function main()`",
            main.span,
        )]);
    }
    Ok(())
}

struct Generator {
    functions: HashMap<String, FunctionCodegenSignature>,
    classes: HashMap<String, crate::ast::ClassDeclaration>,
    scopes: Vec<HashMap<String, TypeName>>,
    record_types: Vec<(TypeName, String)>,
    uses_runtime: bool,
    uses_closure_cells: bool,
    has_closures: bool,
    try_targets: Vec<String>,
    next_try_id: usize,
    output: String,
}

#[derive(Clone)]
struct FunctionCodegenSignature {
    is_async: bool,
    return_type: TypeName,
    parameter_types: Vec<TypeName>,
    type_parameters: Vec<String>,
}

impl Generator {
    fn new(program: &Program) -> Self {
        let functions = program
            .functions
            .iter()
            .map(|function| {
                (
                    function.symbol.clone(),
                    FunctionCodegenSignature {
                        is_async: function.is_async,
                        parameter_types: function
                            .parameters
                            .iter()
                            .map(|parameter| parameter.type_name.clone())
                            .collect(),
                        type_parameters: function.type_parameters.clone(),
                        return_type: function.return_type.clone(),
                    },
                )
            })
            .collect();
        let classes = program
            .classes
            .iter()
            .map(|class| (class.name.clone(), class.clone()))
            .collect();
        Self {
            functions,
            classes,
            scopes: Vec::new(),
            record_types: Vec::new(),
            uses_runtime: false,
            uses_closure_cells: false,
            has_closures: false,
            try_targets: Vec::new(),
            next_try_id: 0,
            output: String::new(),
        }
    }

    fn generate(mut self, program: &Program) -> Result<String, Vec<Diagnostic>> {
        self.output.push_str("#![forbid(unsafe_code)]\n\n");
        for function in &program.functions {
            self.write_function(function, None)?;
            self.output.push('\n');
        }
        for class in &program.classes {
            for method in &class.methods {
                self.write_function(method, Some(&class.name))?;
                self.output.push('\n');
            }
        }
        let main_is_async = program
            .functions
            .iter()
            .find(|function| function.symbol == "main")
            .is_some_and(|function| function.is_async);
        self.uses_runtime |= main_is_async;
        if self.uses_runtime {
            self.output
                .push_str("#[allow(dead_code)]\nmod __rs_runtime {\n");
            self.output
                .push_str(rustscript_runtime::GENERATED_RUNTIME_SOURCE);
            self.output.push_str("\n}\n\n");
        }
        if !self.record_types.is_empty() || self.has_closures || !program.classes.is_empty() {
            self.output
                .push_str("use std::cell::RefCell;\nuse std::rc::Rc;\n\n");
        }
        for (record_type, name) in self.record_types.clone() {
            let TypeName::Record(fields) = record_type else {
                continue;
            };
            self.output.push_str(&format!("struct {name} {{\n"));
            for field in fields {
                let field_type = self.rust_type(&field.type_name);
                self.output.push_str(&format!(
                    "    {}: {},\n",
                    rust_field_name(&field.name),
                    field_type
                ));
            }
            self.output.push_str("}\n\n");
        }
        for class in &program.classes {
            self.output
                .push_str(&format!("struct {} {{\n", rust_class_name(&class.name)));
            for field in &class.fields {
                let field_type = self.rust_type(&field.type_name);
                self.output.push_str(&format!(
                    "    {}: {},\n",
                    rust_field_name(&field.name),
                    field_type
                ));
            }
            self.output.push_str("}\n\n");
        }
        let main_invocation = if main_is_async {
            "__rs_runtime::block_on(__rs_fn_6d61696e())"
        } else {
            "__rs_fn_6d61696e()"
        };
        self.output.push_str(&format!(
            "fn main() {{\n\
                 \x20   let __rs_exit_code = match {main_invocation} {{\n\
                 \x20       Ok(value) => value,\n\
                 \x20       Err(message) => {{\n\
                 \x20           eprintln!(\"RustScript uncaught error: {{message}}\");\n\
                 \x20           std::process::exit(1);\n\
                 \x20       }}\n\
                 \x20   }};\n\
                 \x20   let __rs_exit_code = i32::try_from(__rs_exit_code)\n\
                 \x20       .expect(\"RustScript main exit code is outside the platform range\");\n\
                 \x20   std::process::exit(__rs_exit_code);\n\
                 }}\n"
        ));
        Ok(self.output)
    }

    fn write_function(
        &mut self,
        function: &FunctionDeclaration,
        receiver_class: Option<&str>,
    ) -> Result<(), Vec<Diagnostic>> {
        self.uses_closure_cells = function_contains_lambda(function);
        self.scopes.push(HashMap::new());
        let mut parameters = Vec::new();
        if let Some(class_name) = receiver_class {
            self.scopes
                .last_mut()
                .expect("function scope exists")
                .insert("this".to_owned(), TypeName::Class(class_name.to_owned()));
            parameters.push(format!(
                "{}: {}",
                rust_binding_name("this"),
                self.rust_type(&TypeName::Class(class_name.to_owned()))
            ));
        }
        for parameter in &function.parameters {
            self.scopes
                .last_mut()
                .expect("function scope exists")
                .insert(parameter.name.clone(), parameter.type_name.clone());
            parameters.push(format!(
                "{}: {}",
                rust_binding_name(&parameter.name),
                self.rust_type(&parameter.type_name)
            ));
        }
        let parameters = parameters.join(", ");
        let return_type = self.rust_type(&function.return_type);
        let type_parameters = function
            .type_parameters
            .iter()
            .map(|name| format!("{}: Clone + 'static", rust_type_parameter_name(name)))
            .collect::<Vec<_>>()
            .join(", ");
        let generic_parameters = if type_parameters.is_empty() {
            String::new()
        } else {
            format!("<{type_parameters}>")
        };

        let async_prefix = if function.is_async { "async " } else { "" };
        self.output.push_str(&format!(
            "{async_prefix}fn {}{generic_parameters}({parameters}) -> Result<{}, String> {{\n",
            rust_function_name(&function.symbol),
            return_type
        ));
        if self.uses_closure_cells {
            if receiver_class.is_some() {
                self.output.push_str(&format!(
                    "    let {} = Rc::new(RefCell::new({}));\n",
                    rust_binding_name("this"),
                    rust_binding_name("this")
                ));
            }
            for parameter in &function.parameters {
                self.output.push_str(&format!(
                    "    let {} = Rc::new(RefCell::new({}));\n",
                    rust_binding_name(&parameter.name),
                    rust_binding_name(&parameter.name)
                ));
            }
        }
        self.write_block_contents(&function.body, 1)?;
        if function.return_type == TypeName::Void && !block_always_returns(&function.body) {
            self.output.push_str("    Ok(())\n");
        }
        self.output.push_str("}\n");
        self.scopes.pop();
        Ok(())
    }

    fn write_block_contents(
        &mut self,
        block: &Block,
        indentation: usize,
    ) -> Result<(), Vec<Diagnostic>> {
        for statement in &block.statements {
            self.write_statement(statement, indentation)?;
        }
        Ok(())
    }

    fn write_statement(
        &mut self,
        statement: &Statement,
        indentation: usize,
    ) -> Result<(), Vec<Diagnostic>> {
        let pad = "    ".repeat(indentation);
        match statement {
            Statement::VariableDeclaration(declaration) => {
                self.write_variable_declaration(declaration, indentation)?;
            }
            Statement::Assignment(assignment) => match &assignment.target {
                crate::ast::AssignmentTarget::Variable(name) => {
                    let value = self.write_expression(&assignment.value)?;
                    if self.uses_closure_cells {
                        self.output.push_str(&format!(
                            "{pad}{{ let __rs_value = {value}; *{}.borrow_mut() = __rs_value; }}\n",
                            rust_binding_name(name)
                        ));
                    } else {
                        self.output
                            .push_str(&format!("{pad}{} = {value};\n", rust_binding_name(name)));
                    }
                }
                crate::ast::AssignmentTarget::ArrayIndex { name, index } => {
                    let index = self.write_expression(index)?;
                    let value = self.write_expression(&assignment.value)?;
                    let array_access = if self.uses_closure_cells {
                        format!("{}.borrow_mut()", rust_binding_name(name))
                    } else {
                        rust_binding_name(name)
                    };
                    self.output.push_str(&format!(
                            "{pad}{{\n\
                             {pad}    let __rs_index = {index};\n\
                             {pad}    let __rs_value = {value};\n\
                             {pad}    let __rs_index = usize::try_from(__rs_index).expect(\"RustScript array index must be non-negative\");\n\
                             {pad}    *{array_access}.get_mut(__rs_index).expect(\"RustScript array index out of bounds\") = __rs_value;\n\
                             {pad}}}\n",
                        ));
                }
                crate::ast::AssignmentTarget::Property { object, name } => {
                    let value = self.write_expression(&assignment.value)?;
                    let object_handle = if self.uses_closure_cells {
                        format!("(*{}.borrow()).clone()", rust_binding_name(object))
                    } else {
                        rust_binding_name(object)
                    };
                    self.output.push_str(&format!(
                        "{pad}{{\n\
                         {pad}    let __rs_value = {value};\n\
                         {pad}    {object_handle}.borrow_mut().{} = __rs_value;\n\
                         {pad}}}\n",
                        rust_field_name(name)
                    ));
                }
            },
            Statement::Expression(expression) => {
                let value = self.write_expression(expression)?;
                self.output.push_str(&format!("{pad}{value};\n"));
            }
            Statement::Return(return_statement) => {
                if let Some(value) = &return_statement.value {
                    let value = self.write_expression(value)?;
                    self.output.push_str(&format!("{pad}return Ok({value});\n"));
                } else {
                    self.output.push_str(&format!("{pad}return Ok(());\n"));
                }
            }
            Statement::Throw(throw_statement) => {
                let value = self.write_expression(&throw_statement.value)?;
                if let Some(label) = self.try_targets.last() {
                    self.output
                        .push_str(&format!("{pad}break '{label} Err({value});\n"));
                } else {
                    self.output
                        .push_str(&format!("{pad}return Err({value});\n"));
                }
            }
            Statement::Block(block) => {
                self.output.push_str(&pad);
                self.write_braced_block(block, indentation)?;
            }
            Statement::If(statement) => {
                let condition = self.write_expression(&statement.condition)?;
                self.output.push_str(&format!("{pad}if {condition} "));
                self.write_braced_block(&statement.then_block, indentation)?;
                if let Some(else_block) = &statement.else_block {
                    self.output.push_str(&format!("{pad}else "));
                    self.write_braced_block(else_block, indentation)?;
                }
            }
            Statement::While(statement) => {
                let condition = self.write_expression(&statement.condition)?;
                self.output.push_str(&format!("{pad}while {condition} "));
                self.write_braced_block(&statement.body, indentation)?;
            }
            Statement::TryCatch(statement) => {
                self.write_try_catch(statement, indentation)?;
            }
        }
        Ok(())
    }

    fn write_try_catch(
        &mut self,
        statement: &TryCatchStatement,
        indentation: usize,
    ) -> Result<(), Vec<Diagnostic>> {
        let pad = "    ".repeat(indentation);
        let try_id = self.next_try_id;
        self.next_try_id += 1;
        let result_name = format!("__rs_try_result_{try_id}");
        let label = format!("__rs_try_{try_id}");
        let caught_name = format!("__rs_caught_{try_id}");

        self.output
            .push_str(&format!("{pad}let {result_name} = '{label}: {{\n"));
        self.scopes.push(HashMap::new());
        self.try_targets.push(label);
        self.write_block_contents(&statement.try_block, indentation + 1)?;
        self.try_targets.pop();
        self.scopes.pop();
        if !block_always_returns(&statement.try_block) {
            self.output.push_str(&format!("{pad}    Ok(())\n"));
        }
        self.output.push_str(&format!("{pad}}};\n"));

        let successful_try_arm = if block_always_returns(&statement.try_block) {
            "unreachable!(\"try block cannot complete normally\")"
        } else {
            "{}"
        };
        self.output.push_str(&format!(
            "{pad}match {result_name} {{\n\
             {pad}    Ok(()) => {successful_try_arm},\n\
             {pad}    Err({caught_name}) => {{\n"
        ));
        let name = rust_binding_name(&statement.error_name);
        let binding = if self.uses_closure_cells {
            format!("Rc::new(RefCell::new({caught_name}))")
        } else {
            caught_name.clone()
        };
        self.output.push_str(&format!(
            "{}let {name} = {binding};\n",
            "    ".repeat(indentation + 2)
        ));
        self.scopes.push(HashMap::from([(
            statement.error_name.clone(),
            TypeName::String,
        )]));
        self.write_block_contents(&statement.catch_block, indentation + 2)?;
        self.scopes.pop();
        self.output.push_str(&format!("{pad}    }}\n{pad}}};\n"));
        Ok(())
    }

    fn write_braced_block(
        &mut self,
        block: &Block,
        indentation: usize,
    ) -> Result<(), Vec<Diagnostic>> {
        let pad = "    ".repeat(indentation);
        self.output.push_str("{\n");
        self.scopes.push(HashMap::new());
        self.write_block_contents(block, indentation + 1)?;
        self.scopes.pop();
        self.output.push_str(&format!("{pad}}}\n"));
        Ok(())
    }

    fn write_variable_declaration(
        &mut self,
        declaration: &VariableDeclaration,
        indentation: usize,
    ) -> Result<(), Vec<Diagnostic>> {
        let type_name = match &declaration.type_annotation {
            Some(type_name) => type_name.clone(),
            None => self.expression_type(&declaration.initializer)?,
        };
        let initializer = self.write_expression(&declaration.initializer)?;
        let rust_type = self.rust_type(&type_name);
        let initializer = if self.uses_closure_cells {
            format!("Rc::new(RefCell::new({initializer}))")
        } else {
            initializer
        };
        let storage_type = if self.uses_closure_cells {
            format!("Rc<RefCell<{rust_type}>>")
        } else {
            rust_type
        };
        let mutable = if declaration.mutability == Mutability::Mutable && !self.uses_closure_cells {
            "mut "
        } else {
            ""
        };
        let pad = "    ".repeat(indentation);
        self.output.push_str(&format!(
            "{pad}let {mutable}{}: {} = {initializer};\n",
            rust_binding_name(&declaration.name),
            storage_type
        ));
        self.scopes
            .last_mut()
            .expect("function scope exists")
            .insert(declaration.name.clone(), type_name);
        Ok(())
    }

    fn write_expression(&mut self, expression: &Expression) -> Result<String, Vec<Diagnostic>> {
        match &expression.kind {
            ExpressionKind::Identifier(name) => {
                if self.lookup_binding(name).is_none() {
                    return Err(vec![Diagnostic::new(
                        format!("cannot generate unresolved variable `{name}`"),
                        expression.span,
                    )]);
                }
                if self.uses_closure_cells {
                    Ok(format!("(*{}.borrow()).clone()", rust_binding_name(name)))
                } else {
                    Ok(format!("{}.clone()", rust_binding_name(name)))
                }
            }
            ExpressionKind::Literal(literal) => Ok(match literal {
                Literal::Integer(value) => format!("{value}_i64"),
                Literal::Float(value) => format!("{value:?}_f64"),
                Literal::Boolean(value) => value.to_string(),
                Literal::Character(value) => format!("{value:?}"),
                Literal::String(value) => format!("String::from({value:?})"),
            }),
            ExpressionKind::Array(elements) => {
                let elements = elements
                    .iter()
                    .map(|element| self.write_expression(element))
                    .collect::<Result<Vec<_>, _>>()?
                    .join(", ");
                Ok(format!("vec![{elements}]"))
            }
            ExpressionKind::RecordLiteral(fields) => {
                let record_type = self.expression_type(expression)?;
                let record_name = self.register_record_type(record_type);
                let mut generated_fields = Vec::with_capacity(fields.len());
                for field in fields {
                    generated_fields.push(format!(
                        "{}: {}",
                        rust_field_name(&field.name),
                        self.write_expression(&field.value)?
                    ));
                }
                Ok(format!(
                    "Rc::new(RefCell::new({record_name} {{ {} }}))",
                    generated_fields.join(", ")
                ))
            }
            ExpressionKind::New {
                class_name,
                arguments,
            } => self.write_new_expression(class_name, arguments, expression),
            ExpressionKind::Lambda { parameters, body } => {
                self.write_lambda_expression(parameters, body, expression)
            }
            ExpressionKind::Await(operand) => {
                if let ExpressionKind::Call {
                    function,
                    display_name,
                    arguments,
                } = &operand.kind
                {
                    self.write_call_expression(function, display_name, arguments, expression, true)
                } else {
                    Err(vec![Diagnostic::new(
                        "`await` requires a direct call to an async function",
                        expression.span,
                    )])
                }
            }
            ExpressionKind::Index { array, index } => {
                let array_code = self.write_expression(array)?;
                let index_code = self.write_expression(index)?;
                Ok(format!(
                    "({array_code}).get(usize::try_from({index_code}).expect(\"RustScript array index must be non-negative\")).expect(\"RustScript array index out of bounds\").clone()"
                ))
            }
            ExpressionKind::Property { object, name } => {
                let object_type = self.expression_type(object)?;
                let object_code = self.write_expression(object)?;
                if object_type.array_element().is_some() && name == "length" {
                    self.uses_runtime = true;
                    Ok(format!("__rs_runtime::array_length(&({object_code}))"))
                } else {
                    Ok(format!(
                        "({object_code}).borrow().{}.clone()",
                        rust_field_name(name)
                    ))
                }
            }
            ExpressionKind::MethodCall {
                receiver,
                method_name,
                arguments,
            } => self.write_method_call_expression(receiver, method_name, arguments, expression),
            ExpressionKind::Unary { operator, operand } => {
                let operand_type = self.expression_type(operand)?;
                let operand_code = self.write_expression(operand)?;
                match (operator, operand_type) {
                    (UnaryOperator::Negate, TypeName::Int) => Ok(format!(
                        "{{ let __rs_value = {operand_code}; __rs_value.checked_neg().expect(\"RustScript integer overflow\") }}"
                    )),
                    (UnaryOperator::Negate, TypeName::Float) => {
                        Ok(format!("(-{operand_code})"))
                    }
                    (UnaryOperator::Not, TypeName::Bool) => {
                        Ok(format!("(!{operand_code})"))
                    }
                    _ => Err(vec![Diagnostic::new(
                        "cannot generate unary expression with invalid operand type",
                        expression.span,
                    )]),
                }
            }
            ExpressionKind::Binary {
                left,
                operator,
                right,
            } => {
                let left_type = self.expression_type(left)?;
                let right_type = self.expression_type(right)?;
                let result_type =
                    infer_binary_type(*operator, left_type.clone(), right_type.clone())
                        .ok_or_else(|| {
                            vec![Diagnostic::new(
                                "cannot generate binary expression with invalid operand types",
                                expression.span,
                            )]
                        })?;
                let left_code = self.write_expression(left)?;
                let right_code = self.write_expression(right)?;

                if *operator == BinaryOperator::Add && result_type == TypeName::String {
                    return Ok(format!("format!(\"{{}}{{}}\", {left_code}, {right_code})"));
                }
                if left_type == TypeName::Int && is_checked_integer_operator(*operator) {
                    let method = checked_integer_method(*operator);
                    let message =
                        if matches!(operator, BinaryOperator::Divide | BinaryOperator::Remainder) {
                            "RustScript integer overflow or division by zero"
                        } else {
                            "RustScript integer overflow"
                        };
                    return Ok(format!(
                        "{{ let __rs_left = {left_code}; let __rs_right = {right_code}; __rs_left.{method}(__rs_right).expect(\"{message}\") }}"
                    ));
                }

                Ok(format!(
                    "({left_code} {} {right_code})",
                    rust_binary_operator(*operator)
                ))
            }
            ExpressionKind::Call {
                function,
                display_name,
                arguments,
            } => self.write_call_expression(function, display_name, arguments, expression, false),
        }
    }

    fn write_new_expression(
        &mut self,
        class_name: &str,
        arguments: &[Expression],
        expression: &Expression,
    ) -> Result<String, Vec<Diagnostic>> {
        let Some(class) = self.classes.get(class_name).cloned() else {
            return Err(vec![Diagnostic::new(
                format!("cannot generate unresolved class `{class_name}`"),
                expression.span,
            )]);
        };
        let argument_values = arguments
            .iter()
            .enumerate()
            .map(|(index, argument)| self.write_expression(argument).map(|value| (index, value)))
            .collect::<Result<Vec<_>, _>>()?;
        let mut code = String::from("{ ");
        for (index, value) in argument_values {
            code.push_str(&format!("let __rs_new_arg_{index} = {value}; "));
        }
        let mut fields = Vec::with_capacity(class.fields.len());
        for field in &class.fields {
            let parameter_index = class
                .constructor_body
                .statements
                .iter()
                .find_map(|statement| match statement {
                    Statement::Assignment(assignment) => {
                        match (&assignment.target, &assignment.value.kind) {
                            (
                                crate::ast::AssignmentTarget::Property { object, name },
                                ExpressionKind::Identifier(parameter_name),
                            ) if object == "this" && name == &field.name => class
                                .constructor_parameters
                                .iter()
                                .position(|parameter| parameter.name == *parameter_name),
                            _ => None,
                        }
                    }
                    _ => None,
                })
                .ok_or_else(|| {
                    vec![Diagnostic::new(
                        format!(
                            "cannot determine constructor initializer for `{class_name}.{}`",
                            field.name
                        ),
                        expression.span,
                    )]
                })?;
            fields.push(format!(
                "{}: __rs_new_arg_{parameter_index}",
                rust_field_name(&field.name)
            ));
        }
        code.push_str(&format!(
            "Rc::new(RefCell::new({} {{ {} }})) }}",
            rust_class_name(class_name),
            fields.join(", ")
        ));
        Ok(code)
    }

    fn write_method_call_expression(
        &mut self,
        receiver: &Expression,
        method_name: &str,
        arguments: &[Expression],
        expression: &Expression,
    ) -> Result<String, Vec<Diagnostic>> {
        let receiver_type = self.expression_type(receiver)?;
        if receiver_type.array_element().is_some() {
            if method_name == "includes" {
                if arguments.len() != 1 {
                    return Err(vec![Diagnostic::new(
                        "array `includes` requires exactly one element",
                        expression.span,
                    )]);
                }
                let receiver = self.write_expression(receiver)?;
                let argument = self.write_expression(&arguments[0])?;
                self.uses_runtime = true;
                return Ok(format!(
                    "__rs_runtime::array_includes(&({receiver}), &({argument}))"
                ));
            }
            if method_name != "push" {
                return Err(vec![Diagnostic::new(
                    format!("cannot generate array method `{method_name}`"),
                    expression.span,
                )]);
            }
            let ExpressionKind::Identifier(name) = &receiver.kind else {
                return Err(vec![Diagnostic::new(
                    "array `push` requires a mutable local array binding",
                    receiver.span,
                )]);
            };
            if arguments.len() != 1 {
                return Err(vec![Diagnostic::new(
                    "array `push` requires exactly one element",
                    expression.span,
                )]);
            }
            let value = self.write_expression(&arguments[0])?;
            let values = if self.uses_closure_cells {
                format!("&mut *{}.borrow_mut()", rust_binding_name(name))
            } else {
                format!("&mut {}", rust_binding_name(name))
            };
            self.uses_runtime = true;
            return Ok(format!(
                "{{ let __rs_push_value = {value}; __rs_runtime::array_push({values}, __rs_push_value) }}"
            ));
        }
        let TypeName::Class(class_name) = receiver_type else {
            return Err(vec![Diagnostic::new(
                format!("cannot generate method `{method_name}` on a non-class value"),
                expression.span,
            )]);
        };
        let Some(method_symbol) = self
            .classes
            .get(&class_name)
            .and_then(|class| {
                class
                    .methods
                    .iter()
                    .find(|method| method.name == method_name)
            })
            .map(|method| method.symbol.clone())
        else {
            return Err(vec![Diagnostic::new(
                format!("cannot generate unresolved method `{method_name}`"),
                expression.span,
            )]);
        };
        let receiver = self.write_expression(receiver)?;
        let mut generated_arguments = vec![receiver];
        generated_arguments.extend(
            arguments
                .iter()
                .map(|argument| self.write_expression(argument))
                .collect::<Result<Vec<_>, _>>()?,
        );
        let call = format!(
            "{}({})",
            rust_function_name(&method_symbol),
            generated_arguments.join(", ")
        );
        Ok(self.propagate_result(&call))
    }

    fn propagate_result(&self, call: &str) -> String {
        if let Some(label) = self.try_targets.last() {
            format!(
                "match {call} {{ Ok(__rs_value) => __rs_value, Err(__rs_error) => break '{label} Err(__rs_error) }}"
            )
        } else {
            format!("{call}?")
        }
    }

    fn write_call_expression(
        &mut self,
        function: &str,
        display_name: &str,
        arguments: &[Expression],
        expression: &Expression,
        awaited: bool,
    ) -> Result<String, Vec<Diagnostic>> {
        if function == "readLine"
            && self.lookup_binding(display_name).is_none()
            && !self.functions.contains_key(function)
        {
            if awaited {
                return Err(vec![Diagnostic::new(
                    "cannot await synchronous function `readLine`",
                    expression.span,
                )]);
            }
            if !arguments.is_empty() {
                return Err(vec![Diagnostic::new(
                    "built-in `readLine` takes no arguments",
                    expression.span,
                )]);
            }
            self.uses_runtime = true;
            let call = "__rs_runtime::read_line_from(&mut std::io::stdin().lock())";
            return Ok(self.propagate_result(call));
        }
        if function == "print"
            && self.lookup_binding(display_name).is_none()
            && !self.functions.contains_key(function)
        {
            if awaited {
                return Err(vec![Diagnostic::new(
                    "cannot await synchronous function `print`",
                    expression.span,
                )]);
            }
            let arguments = arguments
                .iter()
                .map(|argument| self.write_expression(argument))
                .collect::<Result<Vec<_>, _>>()?;
            if arguments.len() != 1 {
                return Err(vec![Diagnostic::new(
                    "built-in `print` requires exactly one string argument",
                    expression.span,
                )]);
            }
            self.uses_runtime = true;
            let call = format!(
                "__rs_runtime::write_line_to(&mut std::io::stdout().lock(), &({}))",
                arguments[0]
            );
            return Ok(self.propagate_result(&call));
        }
        let callee = if self.lookup_binding(display_name).is_some() {
            if awaited {
                return Err(vec![Diagnostic::new(
                    "local closure calls cannot be awaited in this subset",
                    expression.span,
                )]);
            }
            if self.uses_closure_cells {
                format!("(*{}.borrow()).clone()", rust_binding_name(display_name))
            } else {
                format!("{}.clone()", rust_binding_name(display_name))
            }
        } else if let Some(signature) = self.functions.get(function) {
            if signature.is_async != awaited {
                return Err(vec![Diagnostic::new(
                    "async call/await mismatch during code generation",
                    expression.span,
                )]);
            }
            rust_function_name(function)
        } else {
            return Err(vec![Diagnostic::new(
                format!("cannot generate unresolved function `{function}`"),
                expression.span,
            )]);
        };
        let arguments = arguments
            .iter()
            .map(|argument| self.write_expression(argument))
            .collect::<Result<Vec<_>, _>>()?
            .join(", ");
        let await_suffix = if awaited { ".await" } else { "" };
        let call = format!("{callee}({arguments}){await_suffix}");
        Ok(self.propagate_result(&call))
    }

    fn write_lambda_expression(
        &mut self,
        parameters: &[crate::ast::Parameter],
        body: &Expression,
        expression: &Expression,
    ) -> Result<String, Vec<Diagnostic>> {
        self.has_closures = true;
        let function_type = self.expression_type(expression)?;
        let TypeName::Function {
            parameter_types: _,
            return_type: _,
        } = &function_type
        else {
            return Err(vec![Diagnostic::new(
                "cannot determine arrow function type during code generation",
                expression.span,
            )]);
        };
        let captures = self.lambda_captures(parameters, body);
        let closure_type = self.rust_type(&function_type);
        let mut code = String::from("{ ");
        for capture in &captures {
            code.push_str(&format!(
                "let __rs_capture_{} = {}.clone(); ",
                encode_identifier(capture),
                rust_binding_name(capture)
            ));
        }

        self.scopes.push(HashMap::new());
        let mut closure_parameters = Vec::with_capacity(parameters.len());
        for (index, parameter) in parameters.iter().enumerate() {
            self.scopes
                .last_mut()
                .expect("lambda scope exists")
                .insert(parameter.name.clone(), parameter.type_name.clone());
            closure_parameters.push(format!(
                "__rs_arg_{index}: {}",
                self.rust_type(&parameter.type_name)
            ));
        }
        let try_targets = std::mem::take(&mut self.try_targets);
        let body_result = self.write_expression(body);
        self.try_targets = try_targets;
        let body_code = body_result?;
        let mut closure_body = String::new();
        for capture in &captures {
            closure_body.push_str(&format!(
                "let {} = __rs_capture_{}.clone(); ",
                rust_binding_name(capture),
                encode_identifier(capture)
            ));
        }
        for (index, parameter) in parameters.iter().enumerate() {
            closure_body.push_str(&format!(
                "let {} = Rc::new(RefCell::new(__rs_arg_{index})); ",
                rust_binding_name(&parameter.name)
            ));
        }
        closure_body.push_str(&format!(
            "let __rs_closure_result = {body_code}; Ok(__rs_closure_result)"
        ));
        self.scopes.pop();

        code.push_str(&format!(
            "let __rs_closure: {closure_type} = Rc::new(move |{}| {{ {closure_body} }}); __rs_closure }}",
            closure_parameters.join(", ")
        ));
        Ok(code)
    }

    fn lambda_captures(
        &self,
        parameters: &[crate::ast::Parameter],
        body: &Expression,
    ) -> Vec<String> {
        let mut bound = vec![parameters
            .iter()
            .map(|parameter| parameter.name.clone())
            .collect::<HashSet<_>>()];
        let mut captures = BTreeSet::new();
        self.collect_expression_captures(body, &mut bound, &mut captures);
        captures.into_iter().collect()
    }

    fn collect_expression_captures(
        &self,
        expression: &Expression,
        bound: &mut Vec<HashSet<String>>,
        captures: &mut BTreeSet<String>,
    ) {
        let is_bound = |name: &str, bound: &[HashSet<String>]| {
            bound.iter().rev().any(|scope| scope.contains(name))
        };
        match &expression.kind {
            ExpressionKind::Await(operand) => {
                self.collect_expression_captures(operand, bound, captures);
            }
            ExpressionKind::Identifier(name) => {
                if !is_bound(name, bound) && self.lookup_binding(name).is_some() {
                    captures.insert(name.clone());
                }
            }
            ExpressionKind::Unary { operand, .. } => {
                self.collect_expression_captures(operand, bound, captures);
            }
            ExpressionKind::Binary { left, right, .. } => {
                self.collect_expression_captures(left, bound, captures);
                self.collect_expression_captures(right, bound, captures);
            }
            ExpressionKind::Array(elements) => {
                for element in elements {
                    self.collect_expression_captures(element, bound, captures);
                }
            }
            ExpressionKind::Index { array, index } => {
                self.collect_expression_captures(array, bound, captures);
                self.collect_expression_captures(index, bound, captures);
            }
            ExpressionKind::RecordLiteral(fields) => {
                for field in fields {
                    self.collect_expression_captures(&field.value, bound, captures);
                }
            }
            ExpressionKind::Property { object, .. } => {
                self.collect_expression_captures(object, bound, captures);
            }
            ExpressionKind::Call {
                display_name,
                arguments,
                ..
            } => {
                if !is_bound(display_name, bound) && self.lookup_binding(display_name).is_some() {
                    captures.insert(display_name.clone());
                }
                for argument in arguments {
                    self.collect_expression_captures(argument, bound, captures);
                }
            }
            ExpressionKind::New { arguments, .. } => {
                for argument in arguments {
                    self.collect_expression_captures(argument, bound, captures);
                }
            }
            ExpressionKind::MethodCall {
                receiver,
                arguments,
                ..
            } => {
                self.collect_expression_captures(receiver, bound, captures);
                for argument in arguments {
                    self.collect_expression_captures(argument, bound, captures);
                }
            }
            ExpressionKind::Lambda { parameters, body } => {
                bound.push(
                    parameters
                        .iter()
                        .map(|parameter| parameter.name.clone())
                        .collect(),
                );
                self.collect_expression_captures(body, bound, captures);
                bound.pop();
            }
            ExpressionKind::Literal(_) => {}
        }
    }

    fn expression_type(&mut self, expression: &Expression) -> Result<TypeName, Vec<Diagnostic>> {
        match &expression.kind {
            ExpressionKind::Identifier(name) => self.lookup_binding(name).ok_or_else(|| {
                vec![Diagnostic::new(
                    format!("cannot determine type of variable `{name}` during code generation"),
                    expression.span,
                )]
            }),
            ExpressionKind::Literal(literal) => Ok(infer_literal_type(literal)),
            ExpressionKind::Array(elements) => {
                let Some(first) = elements.first() else {
                    return Err(vec![Diagnostic::new(
                        "cannot determine empty array type during code generation",
                        expression.span,
                    )]);
                };
                let element_type = self.expression_type(first)?;
                TypeName::array_of(&element_type).ok_or_else(|| {
                    vec![Diagnostic::new(
                        "cannot determine array element type during code generation",
                        first.span,
                    )]
                })
            }
            ExpressionKind::Index { array, .. } => {
                self.expression_type(array)?.array_element().ok_or_else(|| {
                    vec![Diagnostic::new(
                        "cannot determine indexed array element type during code generation",
                        expression.span,
                    )]
                })
            }
            ExpressionKind::RecordLiteral(fields) => {
                let mut record_fields = Vec::with_capacity(fields.len());
                for field in fields {
                    record_fields.push(RecordFieldType {
                        name: field.name.clone(),
                        type_name: self.expression_type(&field.value)?,
                    });
                }
                record_fields.sort_by(|left, right| left.name.cmp(&right.name));
                Ok(TypeName::Record(record_fields))
            }
            ExpressionKind::Lambda { parameters, body } => {
                let mut parameter_types = Vec::with_capacity(parameters.len());
                self.scopes.push(HashMap::new());
                for parameter in parameters {
                    parameter_types.push(parameter.type_name.clone());
                    self.scopes
                        .last_mut()
                        .expect("lambda scope exists")
                        .insert(parameter.name.clone(), parameter.type_name.clone());
                }
                let return_type = self.expression_type(body);
                self.scopes.pop();
                Ok(TypeName::Function {
                    parameter_types,
                    return_type: Box::new(return_type?),
                })
            }
            ExpressionKind::Property { object, name } => {
                let object_type = self.expression_type(object)?;
                match object_type {
                    TypeName::Record(fields) => fields
                        .into_iter()
                        .find(|field| field.name == *name)
                        .map(|field| field.type_name)
                        .ok_or_else(|| {
                            vec![Diagnostic::new(
                                format!("cannot determine record field `{name}`"),
                                expression.span,
                            )]
                        }),
                    TypeName::Class(class_name) => self
                        .classes
                        .get(&class_name)
                        .and_then(|class| {
                            class
                                .fields
                                .iter()
                                .find(|field| field.name == *name)
                                .map(|field| field.type_name.clone())
                        })
                        .ok_or_else(|| {
                            vec![Diagnostic::new(
                                format!("cannot determine class field `{name}`"),
                                expression.span,
                            )]
                        }),
                    array_type if array_type.array_element().is_some() && name == "length" => {
                        Ok(TypeName::Int)
                    }
                    _ => Err(vec![Diagnostic::new(
                        format!("cannot determine field `{name}` on a non-record value"),
                        expression.span,
                    )]),
                }
            }
            ExpressionKind::New { class_name, .. } => {
                if self.classes.contains_key(class_name) {
                    Ok(TypeName::Class(class_name.clone()))
                } else {
                    Err(vec![Diagnostic::new(
                        format!("cannot determine class `{class_name}`"),
                        expression.span,
                    )])
                }
            }
            ExpressionKind::MethodCall {
                receiver,
                method_name,
                ..
            } => {
                let receiver_type = self.expression_type(receiver)?;
                if receiver_type.array_element().is_some() {
                    return match method_name.as_str() {
                        "push" => Ok(TypeName::Int),
                        "includes" => Ok(TypeName::Bool),
                        _ => Err(vec![Diagnostic::new(
                            format!("cannot determine array method `{method_name}`"),
                            expression.span,
                        )]),
                    };
                }
                let TypeName::Class(class_name) = receiver_type else {
                    return Err(vec![Diagnostic::new(
                        format!("cannot determine method `{method_name}` on a non-class value"),
                        expression.span,
                    )]);
                };
                self.classes
                    .get(&class_name)
                    .and_then(|class| {
                        class
                            .methods
                            .iter()
                            .find(|method| method.name == *method_name)
                            .map(|method| method.return_type.clone())
                    })
                    .ok_or_else(|| {
                        vec![Diagnostic::new(
                            format!("cannot determine class method `{method_name}`"),
                            expression.span,
                        )]
                    })
            }
            ExpressionKind::Await(operand) => self.expression_type(operand),
            ExpressionKind::Unary { operator, operand } => {
                let operand_type = self.expression_type(operand)?;
                infer_unary_type(*operator, operand_type).ok_or_else(|| {
                    vec![Diagnostic::new(
                        "cannot determine unary expression type during code generation",
                        expression.span,
                    )]
                })
            }
            ExpressionKind::Binary {
                left,
                operator,
                right,
            } => {
                let left_type = self.expression_type(left)?;
                let right_type = self.expression_type(right)?;
                infer_binary_type(*operator, left_type, right_type).ok_or_else(|| {
                    vec![Diagnostic::new(
                        "cannot determine binary expression type during code generation",
                        expression.span,
                    )]
                })
            }
            ExpressionKind::Call {
                function,
                display_name,
                arguments,
            } => {
                if let Some(type_name) = self.lookup_binding(display_name) {
                    match type_name {
                        TypeName::Function { return_type, .. } => Ok(*return_type),
                        _ => Err(vec![Diagnostic::new(
                            format!("cannot determine return type of callable `{function}`"),
                            expression.span,
                        )]),
                    }
                } else if matches!(function.as_str(), "print" | "readLine")
                    && !self.functions.contains_key(function)
                {
                    if function == "print" {
                        Ok(TypeName::Void)
                    } else {
                        Ok(TypeName::String)
                    }
                } else {
                    let Some(signature) = self.functions.get(function).cloned() else {
                        return Err(vec![Diagnostic::new(
                            format!("cannot determine return type of function `{function}`"),
                            expression.span,
                        )]);
                    };
                    let mut substitutions = HashMap::new();
                    for (parameter_type, argument) in
                        signature.parameter_types.iter().zip(arguments)
                    {
                        if let TypeName::TypeParameter(name) = parameter_type {
                            substitutions
                                .entry(name.clone())
                                .or_insert(self.expression_type(argument)?);
                        }
                    }
                    for type_parameter in &signature.type_parameters {
                        if !substitutions.contains_key(type_parameter) {
                            return Err(vec![Diagnostic::new(
                                format!(
                                    "cannot infer type argument for `{type_parameter}` during code generation"
                                ),
                                expression.span,
                            )]);
                        }
                    }
                    Ok(signature
                        .return_type
                        .substitute_type_parameters(&substitutions))
                }
            }
        }
    }

    fn lookup_binding(&self, name: &str) -> Option<TypeName> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).cloned())
    }

    fn register_record_type(&mut self, type_name: TypeName) -> String {
        if let Some((_, name)) = self
            .record_types
            .iter()
            .find(|(existing, _)| existing == &type_name)
        {
            return name.clone();
        }
        let name = format!("__RsRecord{}", self.record_types.len());
        self.record_types.push((type_name, name.clone()));
        name
    }

    fn rust_type(&mut self, type_name: &TypeName) -> String {
        match type_name {
            TypeName::Int => "i64".to_owned(),
            TypeName::Float => "f64".to_owned(),
            TypeName::Bool => "bool".to_owned(),
            TypeName::Char => "char".to_owned(),
            TypeName::String => "String".to_owned(),
            TypeName::Void => "()".to_owned(),
            TypeName::IntArray => "Vec<i64>".to_owned(),
            TypeName::FloatArray => "Vec<f64>".to_owned(),
            TypeName::BoolArray => "Vec<bool>".to_owned(),
            TypeName::CharArray => "Vec<char>".to_owned(),
            TypeName::StringArray => "Vec<String>".to_owned(),
            TypeName::Class(class_name) => {
                format!("Rc<RefCell<{}>>", rust_class_name(class_name))
            }
            TypeName::TypeParameter(name) => rust_type_parameter_name(name),
            TypeName::Record(_) => {
                let name = self.register_record_type(type_name.clone());
                format!("Rc<RefCell<{name}>>")
            }
            TypeName::Function {
                parameter_types,
                return_type,
            } => {
                let mut parameters = Vec::with_capacity(parameter_types.len());
                for parameter_type in parameter_types {
                    parameters.push(self.rust_type(parameter_type));
                }
                let return_type = self.rust_type(return_type);
                format!(
                    "Rc<dyn Fn({}) -> Result<{return_type}, String>>",
                    parameters.join(", ")
                )
            }
        }
    }
}

fn function_contains_lambda(function: &FunctionDeclaration) -> bool {
    block_contains_lambda(&function.body)
}

fn block_always_returns(block: &Block) -> bool {
    block.statements.iter().any(statement_always_returns)
}

fn statement_always_returns(statement: &Statement) -> bool {
    match statement {
        Statement::Return(_) | Statement::Throw(_) => true,
        Statement::Block(block) => block_always_returns(block),
        Statement::If(statement) => statement.else_block.as_ref().is_some_and(|else_block| {
            block_always_returns(&statement.then_block) && block_always_returns(else_block)
        }),
        Statement::TryCatch(statement) => {
            block_always_returns(&statement.try_block)
                && block_always_returns(&statement.catch_block)
        }
        Statement::VariableDeclaration(_)
        | Statement::Assignment(_)
        | Statement::Expression(_)
        | Statement::While(_) => false,
    }
}

fn block_contains_lambda(block: &Block) -> bool {
    block.statements.iter().any(statement_contains_lambda)
}

fn statement_contains_lambda(statement: &Statement) -> bool {
    match statement {
        Statement::VariableDeclaration(declaration) => {
            expression_contains_lambda(&declaration.initializer)
        }
        Statement::Assignment(assignment) => expression_contains_lambda(&assignment.value),
        Statement::Expression(expression) => expression_contains_lambda(expression),
        Statement::Return(statement) => statement
            .value
            .as_ref()
            .is_some_and(expression_contains_lambda),
        Statement::Throw(statement) => expression_contains_lambda(&statement.value),
        Statement::Block(block) => block_contains_lambda(block),
        Statement::If(statement) => {
            expression_contains_lambda(&statement.condition)
                || block_contains_lambda(&statement.then_block)
                || statement
                    .else_block
                    .as_ref()
                    .is_some_and(block_contains_lambda)
        }
        Statement::While(statement) => {
            expression_contains_lambda(&statement.condition)
                || block_contains_lambda(&statement.body)
        }
        Statement::TryCatch(statement) => {
            block_contains_lambda(&statement.try_block)
                || block_contains_lambda(&statement.catch_block)
        }
    }
}

fn expression_contains_lambda(expression: &Expression) -> bool {
    match &expression.kind {
        ExpressionKind::Lambda { .. } => true,
        ExpressionKind::Unary { operand, .. } | ExpressionKind::Await(operand) => {
            expression_contains_lambda(operand)
        }
        ExpressionKind::Binary { left, right, .. } => {
            expression_contains_lambda(left) || expression_contains_lambda(right)
        }
        ExpressionKind::Array(elements) => elements.iter().any(expression_contains_lambda),
        ExpressionKind::Index { array, index } => {
            expression_contains_lambda(array) || expression_contains_lambda(index)
        }
        ExpressionKind::RecordLiteral(fields) => fields
            .iter()
            .any(|field| expression_contains_lambda(&field.value)),
        ExpressionKind::New { arguments, .. } => arguments.iter().any(expression_contains_lambda),
        ExpressionKind::MethodCall {
            receiver,
            arguments,
            ..
        } => {
            expression_contains_lambda(receiver) || arguments.iter().any(expression_contains_lambda)
        }
        ExpressionKind::Property { object, .. } => expression_contains_lambda(object),
        ExpressionKind::Call { arguments, .. } => arguments.iter().any(expression_contains_lambda),
        ExpressionKind::Identifier(_) | ExpressionKind::Literal(_) => false,
    }
}

fn rust_function_name(source_name: &str) -> String {
    encoded_name("__rs_fn_", source_name)
}

fn rust_binding_name(source_name: &str) -> String {
    encoded_name("__rs_var_", source_name)
}

fn rust_type_parameter_name(source_name: &str) -> String {
    encoded_name("__RsType_", source_name)
}

fn rust_class_name(source_name: &str) -> String {
    encoded_name("__RsClass_", source_name)
}

fn rust_field_name(source_name: &str) -> String {
    encoded_name("__rs_field_", source_name)
}

fn encoded_name(prefix: &str, source_name: &str) -> String {
    format!("{prefix}{}", encode_identifier(source_name))
}

fn encode_identifier(source_name: &str) -> String {
    let encoded = source_name
        .bytes()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    encoded
}

fn rust_binary_operator(operator: BinaryOperator) -> &'static str {
    match operator {
        BinaryOperator::Add => "+",
        BinaryOperator::Subtract => "-",
        BinaryOperator::Multiply => "*",
        BinaryOperator::Divide => "/",
        BinaryOperator::Remainder => "%",
        BinaryOperator::Less => "<",
        BinaryOperator::LessEqual => "<=",
        BinaryOperator::Greater => ">",
        BinaryOperator::GreaterEqual => ">=",
        BinaryOperator::Equal => "==",
        BinaryOperator::NotEqual => "!=",
        BinaryOperator::And => "&&",
        BinaryOperator::Or => "||",
    }
}

fn is_checked_integer_operator(operator: BinaryOperator) -> bool {
    matches!(
        operator,
        BinaryOperator::Add
            | BinaryOperator::Subtract
            | BinaryOperator::Multiply
            | BinaryOperator::Divide
            | BinaryOperator::Remainder
    )
}

fn checked_integer_method(operator: BinaryOperator) -> &'static str {
    match operator {
        BinaryOperator::Add => "checked_add",
        BinaryOperator::Subtract => "checked_sub",
        BinaryOperator::Multiply => "checked_mul",
        BinaryOperator::Divide => "checked_div",
        BinaryOperator::Remainder => "checked_rem",
        _ => unreachable!("only checked integer operators have a method"),
    }
}
