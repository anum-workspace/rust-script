use std::collections::{HashMap, HashSet};

use crate::ast::{
    AssignmentTarget, BinaryOperator, Block, ClassDeclaration, Expression, ExpressionKind,
    FunctionDeclaration, Mutability, Program, RecordFieldType, Statement, TypeName,
};
use crate::diagnostics::Diagnostic;
use crate::type_inference::{infer_binary_type, infer_literal_type, infer_unary_type};

#[derive(Clone, Debug)]
struct FunctionSignature {
    is_async: bool,
    return_type: TypeName,
    parameter_types: Vec<TypeName>,
    type_parameters: Vec<String>,
}

#[derive(Clone, Debug)]
struct ClassSignature {
    fields: HashMap<String, TypeName>,
    constructor_parameters: Vec<crate::ast::Parameter>,
    methods: HashMap<String, FunctionSignature>,
}

#[derive(Clone, Debug)]
struct Binding {
    type_name: Option<TypeName>,
    mutability: Mutability,
    initialized: bool,
}

/// Check names, scopes, function calls, and types in a parsed RustScript program.
pub fn analyze(program: &Program) -> Result<(), Vec<Diagnostic>> {
    Checker::new(program).check(program)
}

struct Checker {
    functions: HashMap<String, FunctionSignature>,
    classes: HashMap<String, ClassSignature>,
    scopes: Vec<HashMap<String, Binding>>,
    current_return_type: TypeName,
    current_async: bool,
    current_type_parameters: HashSet<String>,
    diagnostics: Vec<Diagnostic>,
}

impl Checker {
    fn new(program: &Program) -> Self {
        let mut checker = Self {
            functions: HashMap::new(),
            classes: HashMap::new(),
            scopes: Vec::new(),
            current_return_type: TypeName::Void,
            current_async: false,
            current_type_parameters: HashSet::new(),
            diagnostics: Vec::new(),
        };

        for class in &program.classes {
            if checker.classes.contains_key(&class.name) {
                checker.error(
                    format!("class `{}` is already declared", class.name),
                    class.span,
                );
                continue;
            }
            checker.classes.insert(
                class.name.clone(),
                ClassSignature {
                    fields: HashMap::new(),
                    constructor_parameters: class.constructor_parameters.clone(),
                    methods: HashMap::new(),
                },
            );
        }

        for class in &program.classes {
            let mut fields = HashMap::new();
            for field in &class.fields {
                if fields
                    .insert(field.name.clone(), field.type_name.clone())
                    .is_some()
                {
                    checker.error(
                        format!(
                            "field `{}` is already declared in class `{}`",
                            field.name, class.name
                        ),
                        field.span,
                    );
                }
                if field.type_name == TypeName::Void
                    || matches!(
                        field.type_name,
                        TypeName::Function { .. } | TypeName::TypeParameter(_)
                    )
                {
                    checker.error(
                        format!(
                            "class field `{}` must have a concrete non-void type",
                            field.name
                        ),
                        field.span,
                    );
                }
            }

            let mut methods = HashMap::new();
            for method in &class.methods {
                if method.is_async || !method.type_parameters.is_empty() {
                    checker.error(
                        "async and generic class methods are not supported yet",
                        method.span,
                    );
                }
                let signature = FunctionSignature {
                    is_async: method.is_async,
                    return_type: method.return_type.clone(),
                    parameter_types: method
                        .parameters
                        .iter()
                        .map(|parameter| parameter.type_name.clone())
                        .collect(),
                    type_parameters: method.type_parameters.clone(),
                };
                if methods.insert(method.name.clone(), signature).is_some() {
                    checker.error(
                        format!(
                            "method `{}` is already declared in class `{}`",
                            method.name, class.name
                        ),
                        method.span,
                    );
                }
            }
            if let Some(signature) = checker.classes.get_mut(&class.name) {
                signature.fields = fields;
                signature.methods = methods;
            }
        }

        for function in &program.functions {
            let declared_type_parameters: HashSet<_> =
                function.type_parameters.iter().cloned().collect();
            if declared_type_parameters.len() != function.type_parameters.len() {
                checker.error(
                    format!(
                        "function `{}` declares a type parameter more than once",
                        function.name
                    ),
                    function.span,
                );
            }
            for type_parameter in &function.type_parameters {
                if !function.parameters.iter().any(|parameter| {
                    parameter.type_name == TypeName::TypeParameter(type_parameter.clone())
                }) {
                    checker.error(
                        format!(
                            "type parameter `{type_parameter}` must appear in a parameter type so calls can infer it"
                        ),
                        function.span,
                    );
                }
            }
            for parameter in &function.parameters {
                if let TypeName::TypeParameter(name) = &parameter.type_name {
                    if !declared_type_parameters.contains(name) {
                        checker.error(format!("unknown type parameter `{name}`"), parameter.span);
                    }
                }
            }
            if let TypeName::TypeParameter(name) = &function.return_type {
                if !declared_type_parameters.contains(name) {
                    checker.error(format!("unknown type parameter `{name}`"), function.span);
                }
            }
            let signature = FunctionSignature {
                is_async: function.is_async,
                return_type: function.return_type.clone(),
                parameter_types: function
                    .parameters
                    .iter()
                    .map(|parameter| parameter.type_name.clone())
                    .collect(),
                type_parameters: function.type_parameters.clone(),
            };
            if checker.functions.contains_key(function.symbol.as_str()) {
                checker.error(
                    format!("function `{}` is already declared", function.name),
                    function.span,
                );
            } else {
                checker.functions.insert(function.symbol.clone(), signature);
            }
        }
        checker
    }

    fn check(mut self, program: &Program) -> Result<(), Vec<Diagnostic>> {
        for function in &program.functions {
            self.check_function(function, None);
        }
        for class in &program.classes {
            self.check_class(class);
            for method in &class.methods {
                self.check_function(method, Some(&class.name));
            }
        }

        if self.diagnostics.is_empty() {
            Ok(())
        } else {
            Err(self.diagnostics)
        }
    }

    fn check_function(&mut self, function: &FunctionDeclaration, class_name: Option<&str>) {
        self.current_return_type = function.return_type.clone();
        self.current_async = function.is_async;
        self.current_type_parameters = function.type_parameters.iter().cloned().collect();
        self.scopes.push(HashMap::new());

        if let Some(class_name) = class_name {
            self.scopes
                .last_mut()
                .expect("function scope exists")
                .insert(
                    "this".to_owned(),
                    Binding {
                        type_name: Some(TypeName::Class(class_name.to_owned())),
                        mutability: Mutability::Immutable,
                        initialized: true,
                    },
                );
        }
        for parameter in &function.parameters {
            let scope = self.scopes.last_mut().expect("function scope exists");
            if scope.contains_key(&parameter.name) {
                self.error(
                    format!("parameter `{}` is already declared", parameter.name),
                    parameter.span,
                );
            } else {
                scope.insert(
                    parameter.name.clone(),
                    Binding {
                        type_name: Some(parameter.type_name.clone()),
                        mutability: Mutability::Mutable,
                        initialized: true,
                    },
                );
            }
        }

        let always_returns = self.check_block_contents(&function.body);
        if function.return_type != TypeName::Void && !always_returns {
            self.error(
                format!(
                    "function `{}` may finish without returning `{}`",
                    function.name, function.return_type
                ),
                function.body.span,
            );
        }

        self.scopes.pop();
        self.current_type_parameters.clear();
    }

    fn check_class(&mut self, class: &ClassDeclaration) {
        let Some(signature) = self.classes.get(&class.name).cloned() else {
            return;
        };
        let mut parameters = HashMap::new();
        for parameter in &signature.constructor_parameters {
            if parameters
                .insert(parameter.name.as_str(), parameter.type_name.clone())
                .is_some()
            {
                self.error(
                    format!(
                        "constructor parameter `{}` is already declared",
                        parameter.name
                    ),
                    parameter.span,
                );
            }
        }

        if class.constructor_body.statements.len() != class.fields.len() {
            self.error(
                format!(
                    "constructor for class `{}` must assign every field exactly once and contain no other statements",
                    class.name
                ),
                class.constructor_body.span,
            );
        }
        if signature.constructor_parameters.len() != class.fields.len() {
            self.error(
                format!(
                    "constructor for class `{}` must have one parameter for each field",
                    class.name
                ),
                class.constructor_body.span,
            );
        }

        let mut initialized_fields = HashSet::new();
        let mut used_parameters = HashSet::new();
        for statement in &class.constructor_body.statements {
            let Statement::Assignment(assignment) = statement else {
                self.error(
                    "class constructors may contain only direct `this.field = parameter;` assignments",
                    class.constructor_body.span,
                );
                continue;
            };
            let AssignmentTarget::Property { object, name } = &assignment.target else {
                self.error(
                    "class constructors may assign only to `this.field`",
                    assignment.span,
                );
                continue;
            };
            if object != "this" {
                self.error(
                    "class constructors may assign only to `this.field`",
                    assignment.span,
                );
                continue;
            }
            let Some(field_type) = signature.fields.get(name) else {
                self.error(
                    format!("class `{}` has no field `{name}`", class.name),
                    assignment.span,
                );
                continue;
            };
            if !initialized_fields.insert(name.as_str()) {
                self.error(
                    format!("class field `{name}` is initialized more than once"),
                    assignment.span,
                );
            }
            let ExpressionKind::Identifier(parameter_name) = &assignment.value.kind else {
                self.error(
                    "class constructors must initialize fields directly from parameters",
                    assignment.value.span,
                );
                continue;
            };
            let Some(parameter_type) = parameters.get(parameter_name.as_str()) else {
                self.error(
                    format!(
                        "constructor initializer refers to unknown parameter `{parameter_name}`"
                    ),
                    assignment.value.span,
                );
                continue;
            };
            if !used_parameters.insert(parameter_name.as_str()) {
                self.error(
                    format!("constructor parameter `{parameter_name}` is used more than once"),
                    assignment.value.span,
                );
            }
            self.require_type(field_type.clone(), parameter_type.clone(), assignment.span);
        }

        for field in signature.fields.keys() {
            if !initialized_fields.contains(field.as_str()) {
                self.error(
                    format!(
                        "constructor for class `{}` does not initialize field `{field}`",
                        class.name
                    ),
                    class.constructor_body.span,
                );
            }
        }
        for parameter in &signature.constructor_parameters {
            if !used_parameters.contains(parameter.name.as_str()) {
                self.error(
                    format!(
                        "constructor parameter `{}` must initialize a class field",
                        parameter.name
                    ),
                    parameter.span,
                );
            }
        }
    }

    fn check_class_construction(
        &mut self,
        class_name: &str,
        arguments: &[Expression],
        expression: &Expression,
    ) -> Option<TypeName> {
        let Some(signature) = self.classes.get(class_name).cloned() else {
            self.error(format!("unknown class `{class_name}`"), expression.span);
            for argument in arguments {
                self.check_expression(argument);
            }
            return None;
        };
        let parameter_types = signature
            .constructor_parameters
            .iter()
            .map(|parameter| parameter.type_name.clone())
            .collect::<Vec<_>>();
        self.check_call_arguments(class_name, arguments, &parameter_types, expression);
        Some(TypeName::Class(class_name.to_owned()))
    }

    fn check_method_call(
        &mut self,
        receiver: &Expression,
        method_name: &str,
        arguments: &[Expression],
        expression: &Expression,
    ) -> Option<TypeName> {
        let receiver_type = self.check_expression(receiver)?;
        if let Some(element_type) = receiver_type.array_element() {
            return match method_name {
                "push" => {
                    match &receiver.kind {
                        ExpressionKind::Identifier(name) => {
                            if self
                                .find_binding(name)
                                .is_some_and(|binding| binding.mutability == Mutability::Immutable)
                            {
                                self.error(
                                    format!(
                                        "cannot mutate array through immutable variable `{name}`"
                                    ),
                                    receiver.span,
                                );
                            }
                        }
                        _ => self.error(
                            "array `push` requires a mutable local array binding",
                            receiver.span,
                        ),
                    }
                    self.check_call_arguments("array.push", arguments, &[element_type], expression);
                    Some(TypeName::Int)
                }
                "includes" => {
                    self.check_call_arguments(
                        "array.includes",
                        arguments,
                        &[element_type],
                        expression,
                    );
                    Some(TypeName::Bool)
                }
                _ => {
                    self.error(
                        format!("array type `{receiver_type}` has no method `{method_name}`"),
                        expression.span,
                    );
                    for argument in arguments {
                        self.check_expression(argument);
                    }
                    None
                }
            };
        }

        let TypeName::Class(class_name) = receiver_type else {
            self.error(
                format!("cannot call method `{method_name}` on value of type `{receiver_type}`"),
                receiver.span,
            );
            for argument in arguments {
                self.check_expression(argument);
            }
            return None;
        };
        let Some(signature) = self
            .classes
            .get(&class_name)
            .and_then(|class| class.methods.get(method_name))
            .cloned()
        else {
            self.error(
                format!("class `{class_name}` has no method `{method_name}`"),
                expression.span,
            );
            for argument in arguments {
                self.check_expression(argument);
            }
            return None;
        };
        self.check_call_arguments(
            method_name,
            arguments,
            &signature.parameter_types,
            expression,
        );
        Some(signature.return_type)
    }

    fn class_field_type(
        &mut self,
        class_name: &str,
        field_name: &str,
        span: crate::diagnostics::SourceSpan,
    ) -> Option<TypeName> {
        match self
            .classes
            .get(class_name)
            .and_then(|class| class.fields.get(field_name))
        {
            Some(type_name) => Some(type_name.clone()),
            None => {
                self.error(
                    format!("class `{class_name}` has no field `{field_name}`"),
                    span,
                );
                None
            }
        }
    }

    fn check_block_contents(&mut self, block: &Block) -> bool {
        let mut always_returns = false;
        for statement in &block.statements {
            let statement_returns = self.check_statement(statement);
            always_returns |= statement_returns;
        }
        always_returns
    }

    fn check_statement(&mut self, statement: &Statement) -> bool {
        match statement {
            Statement::VariableDeclaration(declaration) => {
                self.check_variable_declaration(declaration);
                false
            }
            Statement::Assignment(assignment) => {
                match &assignment.target {
                    AssignmentTarget::Variable(name) => {
                        let binding = self.find_binding(name).cloned();
                        match binding {
                            None => {
                                self.error(format!("unknown variable `{name}`"), assignment.span);
                                self.check_expression(&assignment.value);
                            }
                            Some(binding) => {
                                if binding.mutability == Mutability::Immutable {
                                    self.error(
                                        format!("cannot assign to immutable variable `{name}`"),
                                        assignment.span,
                                    );
                                }
                                self.check_expression_expected(
                                    &assignment.value,
                                    binding.type_name,
                                );
                            }
                        }
                    }
                    AssignmentTarget::ArrayIndex { name, index } => {
                        self.check_array_assignment(
                            name,
                            index,
                            &assignment.value,
                            assignment.span,
                        );
                    }
                    AssignmentTarget::Property { object, name } => {
                        self.check_property_assignment(
                            object,
                            name,
                            &assignment.value,
                            assignment.span,
                        );
                    }
                }
                false
            }
            Statement::Expression(expression) => {
                self.check_expression(expression);
                false
            }
            Statement::Return(return_statement) => {
                match (self.current_return_type.clone(), &return_statement.value) {
                    (TypeName::Void, Some(value)) => {
                        self.check_expression(value);
                        self.error("void function cannot return a value", return_statement.span);
                    }
                    (TypeName::Void, None) => {}
                    (expected, Some(value)) => {
                        self.check_expression_expected(value, Some(expected));
                    }
                    (expected, None) => self.error(
                        format!("expected return value of type `{expected}`"),
                        return_statement.span,
                    ),
                }
                true
            }
            Statement::Throw(throw_statement) => {
                self.check_expression_expected(&throw_statement.value, Some(TypeName::String));
                true
            }
            Statement::Block(block) => self.check_scoped_block(block),
            Statement::If(statement) => {
                self.check_boolean_condition(&statement.condition);
                let then_returns = self.check_scoped_block(&statement.then_block);
                let else_returns = statement
                    .else_block
                    .as_ref()
                    .is_some_and(|block| self.check_scoped_block(block));
                statement.else_block.is_some() && then_returns && else_returns
            }
            Statement::While(statement) => {
                self.check_boolean_condition(&statement.condition);
                self.check_scoped_block(&statement.body);
                false
            }
            Statement::TryCatch(statement) => {
                let try_returns = self.check_scoped_block(&statement.try_block);
                self.scopes.push(HashMap::from([(
                    statement.error_name.clone(),
                    Binding {
                        type_name: Some(TypeName::String),
                        mutability: Mutability::Immutable,
                        initialized: true,
                    },
                )]));
                let catch_returns = self.check_block_contents(&statement.catch_block);
                self.scopes.pop();
                try_returns && catch_returns
            }
        }
    }

    fn check_scoped_block(&mut self, block: &Block) -> bool {
        self.scopes.push(HashMap::new());
        let always_returns = self.check_block_contents(block);
        self.scopes.pop();
        always_returns
    }

    fn check_boolean_condition(&mut self, condition: &Expression) {
        if let Some(actual) = self.check_expression(condition) {
            self.require_type(TypeName::Bool, actual, condition.span);
        }
    }

    fn check_variable_declaration(&mut self, declaration: &crate::ast::VariableDeclaration) {
        let current_scope = self.scopes.last_mut().expect("function scope exists");
        let duplicate = current_scope.contains_key(&declaration.name);
        if duplicate {
            self.error(
                format!(
                    "variable `{}` is already declared in this scope",
                    declaration.name
                ),
                declaration.span,
            );
        } else {
            current_scope.insert(
                declaration.name.clone(),
                Binding {
                    type_name: declaration.type_annotation.clone(),
                    mutability: declaration.mutability,
                    initialized: false,
                },
            );
        }

        let initializer_type = self.check_expression_expected(
            &declaration.initializer,
            declaration.type_annotation.clone(),
        );
        if declaration.type_annotation.is_none() {
            if let Some(actual) = initializer_type {
                if actual == TypeName::Void {
                    self.error(
                        format!(
                            "void expression cannot initialize variable `{}`",
                            declaration.name
                        ),
                        declaration.initializer.span,
                    );
                } else if !duplicate {
                    if let Some(binding) = self.find_binding_mut(&declaration.name) {
                        binding.type_name = Some(actual);
                    }
                }
            }
        }

        if !duplicate {
            if let Some(binding) = self.find_binding_mut(&declaration.name) {
                binding.initialized = true;
            }
        }
    }

    fn check_expression(&mut self, expression: &Expression) -> Option<TypeName> {
        self.check_expression_expected(expression, None)
    }

    fn check_expression_expected(
        &mut self,
        expression: &Expression,
        expected: Option<TypeName>,
    ) -> Option<TypeName> {
        let actual = match &expression.kind {
            ExpressionKind::Identifier(name) => {
                let binding = self.find_binding(name).cloned();
                match binding {
                    Some(binding) if !binding.initialized => {
                        self.error(
                            format!("variable `{name}` cannot be read in its own initializer"),
                            expression.span,
                        );
                        None
                    }
                    Some(binding) => binding.type_name,
                    None => {
                        if self.functions.contains_key(name) {
                            self.error(
                                format!("function `{name}` cannot be used as a value"),
                                expression.span,
                            );
                        } else {
                            self.error(format!("unknown variable `{name}`"), expression.span);
                        }
                        None
                    }
                }
            }
            ExpressionKind::Literal(literal) => Some(infer_literal_type(literal)),
            ExpressionKind::Array(elements) => {
                self.check_array_literal(elements, expression.span, expected.clone())
            }
            ExpressionKind::RecordLiteral(fields) => self.check_record_literal(fields),
            ExpressionKind::Lambda { parameters, body } => self.check_lambda(parameters, body),
            ExpressionKind::Await(operand) => {
                if !self.current_async {
                    self.error(
                        "`await` is only allowed inside an async function",
                        expression.span,
                    );
                }
                if let ExpressionKind::Call {
                    function,
                    display_name,
                    arguments,
                } = &operand.kind
                {
                    self.check_call(function, display_name, arguments, operand, true)
                } else {
                    self.check_expression(operand);
                    self.error(
                        "`await` requires a direct call to an async function",
                        expression.span,
                    );
                    None
                }
            }
            ExpressionKind::Property { object, name } => match self.check_expression(object) {
                Some(TypeName::Record(fields)) => {
                    match fields.iter().find(|field| field.name == *name) {
                        Some(field) => Some(field.type_name.clone()),
                        None => {
                            self.error(format!("record has no field `{name}`"), expression.span);
                            None
                        }
                    }
                }
                Some(TypeName::Class(class_name)) => {
                    self.class_field_type(&class_name, name, expression.span)
                }
                Some(array_type) if array_type.array_element().is_some() && name == "length" => {
                    Some(TypeName::Int)
                }
                Some(array_type) if array_type.array_element().is_some() => {
                    self.error(
                        format!("array type `{array_type}` has no property `{name}`"),
                        expression.span,
                    );
                    None
                }
                Some(actual) => {
                    self.error(
                        format!("cannot access field `{name}` on value of type `{actual}`"),
                        expression.span,
                    );
                    None
                }
                None => None,
            },
            ExpressionKind::Index { array, index } => {
                let array_type = self.check_expression(array);
                self.check_expression_expected(index, Some(TypeName::Int));
                match array_type {
                    Some(array_type) => {
                        match array_type.array_element() {
                            Some(element_type) => Some(element_type),
                            None => {
                                self.error(
                                format!("cannot index value of type `{array_type}`; expected an array"),
                                array.span,
                            );
                                None
                            }
                        }
                    }
                    None => None,
                }
            }
            ExpressionKind::Unary { operator, operand } => {
                let operand_type = self.check_expression(operand)?;
                match infer_unary_type(*operator, operand_type.clone()) {
                    Some(type_name) => Some(type_name),
                    None => {
                        let operator = match operator {
                            crate::ast::UnaryOperator::Negate => "`-`",
                            crate::ast::UnaryOperator::Not => "`!`",
                        };
                        self.error(
                            format!("operator {operator} is not defined for type `{operand_type}`"),
                            expression.span,
                        );
                        None
                    }
                }
            }
            ExpressionKind::Binary {
                left,
                operator,
                right,
            } => {
                let left_type = self.check_expression(left);
                let right_type = self.check_expression(right);
                match (left_type, right_type) {
                    (Some(left_type), Some(right_type)) => {
                        match infer_binary_type(*operator, left_type.clone(), right_type.clone()) {
                            Some(result) => Some(result),
                            None => {
                                self.error(
                                    binary_type_error(*operator, left_type, right_type),
                                    expression.span,
                                );
                                None
                            }
                        }
                    }
                    _ => None,
                }
            }
            ExpressionKind::Call {
                function,
                display_name,
                arguments,
            } => self.check_call(function, display_name, arguments, expression, false),
            ExpressionKind::New {
                class_name,
                arguments,
            } => self.check_class_construction(class_name, arguments, expression),
            ExpressionKind::MethodCall {
                receiver,
                method_name,
                arguments,
            } => self.check_method_call(receiver, method_name, arguments, expression),
        };
        if let (Some(expected), Some(actual_type)) = (expected, actual.as_ref()) {
            self.require_type(expected, actual_type.clone(), expression.span);
        }
        actual
    }

    fn check_array_literal(
        &mut self,
        elements: &[Expression],
        span: crate::diagnostics::SourceSpan,
        expected: Option<TypeName>,
    ) -> Option<TypeName> {
        let expected_element = expected.as_ref().and_then(TypeName::array_element);
        if elements.is_empty() {
            if let Some(array_type) = expected
                .as_ref()
                .filter(|type_name| type_name.array_element().is_some())
            {
                return Some(array_type.clone());
            }
            self.error(
                "cannot infer the element type of an empty array; add an array type annotation",
                span,
            );
            return None;
        }

        let first_type = self.check_expression_expected(&elements[0], expected_element.clone())?;
        let Some(array_type) = TypeName::array_of(&first_type) else {
            self.error(
                format!("array elements must have a primitive type, found `{first_type}`"),
                elements[0].span,
            );
            return None;
        };

        let expected_element = expected_element.unwrap_or_else(|| first_type.clone());
        for element in &elements[1..] {
            self.check_expression_expected(element, Some(expected_element.clone()));
        }
        Some(
            expected
                .filter(|type_name| type_name.array_element().is_some())
                .unwrap_or(array_type),
        )
    }

    fn check_record_literal(&mut self, fields: &[crate::ast::ObjectField]) -> Option<TypeName> {
        let mut record_fields: Vec<RecordFieldType> = Vec::with_capacity(fields.len());
        let mut field_names = HashSet::with_capacity(fields.len());
        let mut valid = true;
        for field in fields {
            if !field_names.insert(field.name.as_str()) {
                self.error(
                    format!("record field `{}` is already declared", field.name),
                    field.span,
                );
                valid = false;
                continue;
            }

            match self.check_expression(&field.value) {
                Some(type_name) if type_name.is_value_type() => {
                    record_fields.push(RecordFieldType {
                        name: field.name.clone(),
                        type_name,
                    });
                }
                Some(type_name) => {
                    self.error(
                        format!("record fields must have primitive types, found `{type_name}`"),
                        field.value.span,
                    );
                    valid = false;
                }
                None => valid = false,
            }
        }

        if !valid {
            return None;
        }
        record_fields.sort_by(|left, right| left.name.cmp(&right.name));
        Some(TypeName::Record(record_fields))
    }

    fn check_lambda(
        &mut self,
        parameters: &[crate::ast::Parameter],
        body: &Expression,
    ) -> Option<TypeName> {
        self.scopes.push(HashMap::new());
        let mut parameter_types = Vec::with_capacity(parameters.len());
        for parameter in parameters {
            parameter_types.push(parameter.type_name.clone());
            if let TypeName::TypeParameter(name) = &parameter.type_name {
                if !self.current_type_parameters.contains(name) {
                    self.error(format!("unknown type parameter `{name}`"), parameter.span);
                }
            }
            let scope = self.scopes.last_mut().expect("lambda scope exists");
            if scope.contains_key(&parameter.name) {
                self.error(
                    format!("lambda parameter `{}` is already declared", parameter.name),
                    parameter.span,
                );
            } else {
                scope.insert(
                    parameter.name.clone(),
                    Binding {
                        type_name: Some(parameter.type_name.clone()),
                        mutability: Mutability::Mutable,
                        initialized: true,
                    },
                );
            }
        }

        let enclosing_async = self.current_async;
        self.current_async = false;
        let return_type = self.check_expression(body);
        self.current_async = enclosing_async;
        self.scopes.pop();
        let return_type = return_type?;
        if matches!(return_type, TypeName::Function { .. }) {
            self.error(
                "an arrow function cannot return another closure in this subset",
                body.span,
            );
            return None;
        }
        Some(TypeName::Function {
            parameter_types,
            return_type: Box::new(return_type),
        })
    }

    fn check_array_assignment(
        &mut self,
        name: &str,
        index: &Expression,
        value: &Expression,
        span: crate::diagnostics::SourceSpan,
    ) {
        let binding = self.find_binding(name).cloned();
        let element_type = match binding {
            None => {
                self.error(format!("unknown variable `{name}`"), span);
                None
            }
            Some(binding) => {
                if binding.mutability == Mutability::Immutable {
                    self.error(
                        format!("cannot mutate array through immutable variable `{name}`"),
                        span,
                    );
                }
                match binding.type_name.as_ref().and_then(TypeName::array_element) {
                    Some(element_type) => Some(element_type),
                    None => {
                        let actual = binding.type_name.as_ref().map_or_else(
                            || "unknown".to_owned(),
                            |type_name| type_name.to_string(),
                        );
                        self.error(
                            format!("cannot assign an array element through `{name}` of type `{actual}`"),
                            span,
                        );
                        None
                    }
                }
            }
        };

        self.check_expression_expected(index, Some(TypeName::Int));
        self.check_expression_expected(value, element_type);
    }

    fn check_property_assignment(
        &mut self,
        object: &str,
        name: &str,
        value: &Expression,
        span: crate::diagnostics::SourceSpan,
    ) {
        let binding = self.find_binding(object).cloned();
        let expected = match binding {
            None => {
                self.error(format!("unknown variable `{object}`"), span);
                None
            }
            Some(binding) if !binding.initialized => {
                self.error(
                    format!("variable `{object}` cannot be read before initialization"),
                    span,
                );
                None
            }
            Some(binding) => match binding.type_name {
                Some(TypeName::Record(fields)) => {
                    match fields.iter().find(|field| field.name == name) {
                        Some(field) => Some(field.type_name.clone()),
                        None => {
                            self.error(format!("record has no field `{name}`"), span);
                            None
                        }
                    }
                }
                Some(TypeName::Class(class_name)) => self.class_field_type(&class_name, name, span),
                Some(actual) => {
                    self.error(
                        format!("cannot assign a field on `{object}` of type `{actual}`"),
                        span,
                    );
                    None
                }
                None => None,
            },
        };
        self.check_expression_expected(value, expected);
    }

    fn check_call(
        &mut self,
        function_symbol: &str,
        display_name: &str,
        arguments: &[Expression],
        expression: &Expression,
        awaited: bool,
    ) -> Option<TypeName> {
        if let Some(binding) = self.find_binding(display_name).cloned() {
            if !binding.initialized {
                self.error(
                    format!("variable `{display_name}` cannot be read in its own initializer"),
                    expression.span,
                );
                for argument in arguments {
                    self.check_expression(argument);
                }
                return None;
            }

            match binding.type_name {
                Some(TypeName::Function {
                    parameter_types,
                    return_type,
                }) => {
                    if awaited {
                        self.error(
                            "local closure calls cannot be awaited in this subset",
                            expression.span,
                        );
                    }
                    self.check_call_arguments(
                        display_name,
                        arguments,
                        &parameter_types,
                        expression,
                    );
                    Some(*return_type)
                }
                type_name => {
                    let actual = type_name
                        .map_or_else(|| "unknown".to_owned(), |type_name| type_name.to_string());
                    self.error(
                        format!("value `{display_name}` of type `{actual}` is not callable"),
                        expression.span,
                    );
                    for argument in arguments {
                        self.check_expression(argument);
                    }
                    None
                }
            }
        } else {
            let Some(signature) = self.functions.get(function_symbol).cloned() else {
                match function_symbol {
                    "print" => {
                        if awaited {
                            self.error(
                                "cannot await synchronous function `print`",
                                expression.span,
                            );
                        }
                        self.check_call_arguments(
                            "print",
                            arguments,
                            &[TypeName::String],
                            expression,
                        );
                        return Some(TypeName::Void);
                    }
                    "readLine" => {
                        if awaited {
                            self.error(
                                "cannot await synchronous function `readLine`",
                                expression.span,
                            );
                        }
                        self.check_call_arguments("readLine", arguments, &[], expression);
                        return Some(TypeName::String);
                    }
                    _ => {}
                }
                self.error(
                    format!("unknown function `{display_name}`"),
                    expression.span,
                );
                for argument in arguments {
                    self.check_expression(argument);
                }
                return None;
            };

            if signature.is_async != awaited {
                if signature.is_async {
                    self.error(
                        format!("async function `{display_name}` must be called with `await`"),
                        expression.span,
                    );
                } else {
                    self.error(
                        format!("cannot await synchronous function `{display_name}`"),
                        expression.span,
                    );
                }
            }

            if signature.type_parameters.is_empty() {
                self.check_call_arguments(
                    display_name,
                    arguments,
                    &signature.parameter_types,
                    expression,
                );
                Some(signature.return_type)
            } else {
                self.check_generic_call(display_name, arguments, &signature, expression)
            }
        }
    }

    fn check_generic_call(
        &mut self,
        function_name: &str,
        arguments: &[Expression],
        signature: &FunctionSignature,
        expression: &Expression,
    ) -> Option<TypeName> {
        if arguments.len() != signature.parameter_types.len() {
            self.error(
                format!(
                    "function `{function_name}` expects {} argument(s), found {}",
                    signature.parameter_types.len(),
                    arguments.len()
                ),
                expression.span,
            );
        }

        let mut substitutions = HashMap::new();
        for (index, argument) in arguments.iter().enumerate() {
            let Some(expected_type) = signature.parameter_types.get(index) else {
                self.check_expression(argument);
                continue;
            };
            let actual_type = match expected_type {
                TypeName::TypeParameter(_) => self.check_expression(argument),
                expected_type => {
                    self.check_expression_expected(argument, Some(expected_type.clone()))
                }
            };
            let Some(actual_type) = actual_type else {
                continue;
            };
            if let TypeName::TypeParameter(name) = expected_type {
                let supported_type = actual_type != TypeName::Void
                    && match &actual_type {
                        TypeName::TypeParameter(actual_name) => {
                            self.current_type_parameters.contains(actual_name)
                        }
                        actual => actual.is_value_type() || actual.array_element().is_some(),
                    };
                if !supported_type {
                    self.error(
                        format!(
                            "generic type parameter `{name}` cannot use type `{actual_type}` in this subset"
                        ),
                        argument.span,
                    );
                }
                if let Some(previous) = substitutions.get(name) {
                    if previous != &actual_type {
                        self.error(
                            format!(
                                "type parameter `{name}` was inferred as `{previous}` and `{actual_type}`"
                            ),
                            argument.span,
                        );
                    }
                } else {
                    substitutions.insert(name.clone(), actual_type);
                }
            }
        }

        for type_parameter in &signature.type_parameters {
            if !substitutions.contains_key(type_parameter) {
                self.error(
                    format!(
                        "cannot infer type argument for `{type_parameter}` in call to `{function_name}`"
                    ),
                    expression.span,
                );
            }
        }
        Some(
            signature
                .return_type
                .substitute_type_parameters(&substitutions),
        )
    }

    fn check_call_arguments(
        &mut self,
        function_name: &str,
        arguments: &[Expression],
        parameter_types: &[TypeName],
        expression: &Expression,
    ) {
        if arguments.len() != parameter_types.len() {
            self.error(
                format!(
                    "function `{function_name}` expects {} argument(s), found {}",
                    parameter_types.len(),
                    arguments.len()
                ),
                expression.span,
            );
        }

        for (index, argument) in arguments.iter().enumerate() {
            self.check_expression_expected(argument, parameter_types.get(index).cloned());
        }
    }

    fn require_type(
        &mut self,
        expected: TypeName,
        actual: TypeName,
        span: crate::diagnostics::SourceSpan,
    ) {
        if expected != actual {
            self.error(
                format!("type mismatch: expected `{expected}`, found `{actual}`"),
                span,
            );
        }
    }

    fn find_binding(&self, name: &str) -> Option<&Binding> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    fn find_binding_mut(&mut self, name: &str) -> Option<&mut Binding> {
        self.scopes
            .iter_mut()
            .rev()
            .find_map(|scope| scope.get_mut(name))
    }

    fn error(&mut self, message: impl Into<String>, span: crate::diagnostics::SourceSpan) {
        self.diagnostics.push(Diagnostic::new(message, span));
    }
}

fn binary_type_error(operator: BinaryOperator, left: TypeName, right: TypeName) -> String {
    let operator_name = match operator {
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
    };
    format!("operator `{operator_name}` is not defined for types `{left}` and `{right}`")
}
