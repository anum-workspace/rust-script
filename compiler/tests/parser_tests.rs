use rustscript_compiler::ast::{
    BinaryOperator, ExpressionKind, Literal, Mutability, Statement, TypeName,
};
use rustscript_compiler::lexer::lex;
use rustscript_compiler::parser::{parse, parse_module};

fn parse_source(source: &str) -> rustscript_compiler::ast::Program {
    parse(&lex(source).expect("source should lex")).expect("source should parse")
}

#[test]
fn parses_typed_functions_and_variable_forms() {
    let program = parse_source(
        r#"
int function add(int left, int right) {
    int total = left + right;
    let count = 0;
    const string label = "sum";
    const answer = total;
    count = count + 1;
    return total;
}
"#,
    );

    let function = &program.functions[0];
    assert_eq!(function.return_type, TypeName::Int);
    assert_eq!(function.name, "add");
    assert_eq!(function.parameters.len(), 2);
    assert_eq!(function.parameters[0].type_name, TypeName::Int);
    assert_eq!(function.parameters[0].name, "left");
    assert_eq!(function.body.statements.len(), 6);

    let Statement::VariableDeclaration(typed) = &function.body.statements[0] else {
        panic!("expected explicitly typed declaration");
    };
    assert_eq!(typed.type_annotation, Some(TypeName::Int));
    assert_eq!(typed.mutability, Mutability::Mutable);

    let Statement::VariableDeclaration(inferred) = &function.body.statements[1] else {
        panic!("expected inferred let declaration");
    };
    assert_eq!(inferred.type_annotation, None);
    assert_eq!(inferred.mutability, Mutability::Mutable);

    let Statement::VariableDeclaration(typed_const) = &function.body.statements[2] else {
        panic!("expected explicitly typed const declaration");
    };
    assert_eq!(typed_const.type_annotation, Some(TypeName::String));
    assert_eq!(typed_const.mutability, Mutability::Immutable);

    let Statement::VariableDeclaration(inferred_const) = &function.body.statements[3] else {
        panic!("expected inferred const declaration");
    };
    assert_eq!(inferred_const.type_annotation, None);
    assert_eq!(inferred_const.mutability, Mutability::Immutable);
}

#[test]
fn parses_generic_function_type_parameters_and_local_types() {
    let program = parse_source(
        "T function identity<T>(T value) { T copy = value; return copy; } \
         int function main() { return identity(42); }",
    );
    let identity = &program.functions[0];
    assert_eq!(identity.name, "identity");
    assert_eq!(identity.type_parameters, ["T"]);
    assert_eq!(
        identity.return_type,
        TypeName::TypeParameter("T".to_owned())
    );
    assert_eq!(
        identity.parameters[0].type_name,
        TypeName::TypeParameter("T".to_owned())
    );
    assert_eq!(identity.symbol, "identity");
}

#[test]
fn rejects_duplicate_generic_type_parameters() {
    let tokens = lex("T function pair<T, T>(T first, T second) { return first; }")
        .expect("generic declaration should lex");
    let diagnostics = parse(&tokens).expect_err("duplicate type parameters must fail parsing");
    assert!(diagnostics[0]
        .message
        .contains("type parameter `T` is already declared"));
}

#[test]
fn parses_named_imports_and_function_exports() {
    let tokens = lex(r#"
import { add, multiply as product } from "./math.rss";
export int function sum(int left, int right) { return left + right; }
"#)
    .expect("module source should lex");
    let module = parse_module(&tokens).expect("module source should parse");

    assert_eq!(module.imports.len(), 1);
    assert_eq!(module.imports[0].path, "./math.rss");
    assert_eq!(module.imports[0].items[0].imported_name, "add");
    assert_eq!(module.imports[0].items[0].local_name, "add");
    assert_eq!(module.imports[0].items[1].imported_name, "multiply");
    assert_eq!(module.imports[0].items[1].local_name, "product");
    assert_eq!(module.exported_functions, ["sum"]);
    assert_eq!(module.program.functions[0].name, "sum");
    assert_eq!(module.program.functions[0].symbol, "sum");
}

#[test]
fn single_program_parser_does_not_discard_module_metadata() {
    let tokens = lex("import { run } from \"./library.rss\";").expect("module should lex");
    let diagnostics = parse(&tokens).expect_err("single-program parser must reject imports");
    assert!(diagnostics[0]
        .message
        .contains("module imports require module-graph resolution"));
}

#[test]
fn parses_operator_precedence_and_left_associativity() {
    let program = parse_source("int function main() { return 1 + 2 * 3 - 4; }");
    let Statement::Return(return_statement) = &program.functions[0].body.statements[0] else {
        panic!("expected return statement");
    };
    let Some(expression) = &return_statement.value else {
        panic!("expected return expression");
    };
    let ExpressionKind::Binary {
        left,
        operator: BinaryOperator::Subtract,
        right,
    } = &expression.kind
    else {
        panic!("expected subtraction at the root");
    };
    assert!(matches!(
        right.kind,
        ExpressionKind::Literal(Literal::Integer(4))
    ));

    let ExpressionKind::Binary {
        left: add_left,
        operator: BinaryOperator::Add,
        right: multiply,
    } = &left.kind
    else {
        panic!("expected addition on the left side");
    };
    assert!(matches!(
        add_left.kind,
        ExpressionKind::Literal(Literal::Integer(1))
    ));
    assert!(matches!(
        multiply.kind,
        ExpressionKind::Binary {
            operator: BinaryOperator::Multiply,
            ..
        }
    ));
}

#[test]
fn parses_nested_calls_and_void_functions() {
    let program = parse_source("void function log(string value) { print(wrap(value)); return; }");
    let function = &program.functions[0];
    assert_eq!(function.return_type, TypeName::Void);

    let Statement::Expression(call) = &function.body.statements[0] else {
        panic!("expected call statement");
    };
    let ExpressionKind::Call {
        function,
        arguments,
        ..
    } = &call.kind
    else {
        panic!("expected outer call");
    };
    assert_eq!(function, "print");
    assert!(matches!(
        arguments[0].kind,
        ExpressionKind::Call { ref function, .. } if function == "wrap"
    ));
}

#[test]
fn reports_missing_tokens_and_invalid_declaration_forms() {
    let cases = [
        ("int function main() { return 1 }", "expected `;`"),
        ("function main() {}", "expected a type"),
        ("int function main( { }", "expected a type"),
        ("int function main() { 1 + 2; }", "only function calls"),
        (
            "int function main() { let f = (x) => x; return 0; }",
            "expected `;`",
        ),
        ("int function main() { return 1;", "expected `}`"),
    ];

    for (source, expected_message) in cases {
        let diagnostics =
            parse(&lex(source).expect("case should lex")).expect_err("invalid syntax should fail");
        assert!(
            diagnostics[0].message.contains(expected_message),
            "expected `{expected_message}` for {source:?}, got {diagnostics:?}"
        );
        assert!(diagnostics[0].span.start.line >= 1);
        assert!(diagnostics[0].span.start.column >= 1);
    }
}

#[test]
fn leaves_return_type_validation_to_semantic_analysis() {
    let program = parse_source("void function helper() { return 1; }");
    let Statement::Return(statement) = &program.functions[0].body.statements[0] else {
        panic!("expected return statement");
    };
    assert!(statement.value.is_some());
}

#[test]
fn parses_if_else_and_while_statements() {
    let program = parse_source(
        r#"
int function main() {
    let count = 0;
    while (count < 2) {
        count = count + 1;
    }
    if (count == 2) {
        return 42;
    } else {
        return 1;
    }
}
"#,
    );

    assert!(matches!(
        program.functions[0].body.statements[1],
        Statement::While(_)
    ));
    let Statement::If(statement) = &program.functions[0].body.statements[2] else {
        panic!("expected if statement");
    };
    assert!(statement.else_block.is_some());
}

#[test]
fn requires_braced_bodies_and_defers_else_if_syntax() {
    let program = parse_source("void function loop() { while (true) {} }");
    assert!(matches!(
        program.functions[0].body.statements[0],
        Statement::While(_)
    ));

    let cases = [
        "int function main() { if (true) return 1; }",
        "void function main() { if (true) {} else if (false) {} }",
    ];

    for source in cases {
        let tokens = lex(source).expect("source should lex");
        let diagnostics =
            parse(&tokens).expect_err("body and conditional syntax should be rejected");
        assert!(diagnostics[0].message.contains("expected `{`"));
    }
}

#[test]
fn parses_typed_and_inferred_array_literals_access_and_assignment() {
    let program = parse_source(
        r#"
int[] function update(int[] values) {
    values[0] = values[1] + 1;
    return values;
}
int function main() {
    int[] numbers = [1, 2, 3];
    let inferred = [4, 5,];
    return update(numbers)[0];
}
"#,
    );

    let update = &program.functions[0];
    assert_eq!(update.return_type, TypeName::IntArray);
    assert_eq!(update.parameters[0].type_name, TypeName::IntArray);
    let Statement::Assignment(assignment) = &update.body.statements[0] else {
        panic!("expected array element assignment");
    };
    assert!(matches!(
        assignment.target,
        rustscript_compiler::ast::AssignmentTarget::ArrayIndex { .. }
    ));

    let main = &program.functions[1];
    let Statement::VariableDeclaration(numbers) = &main.body.statements[0] else {
        panic!("expected typed array declaration");
    };
    assert_eq!(numbers.type_annotation, Some(TypeName::IntArray));
    let Statement::VariableDeclaration(inferred) = &main.body.statements[1] else {
        panic!("expected inferred array declaration");
    };
    assert!(matches!(
        inferred.initializer.kind,
        ExpressionKind::Array(ref elements) if elements.len() == 2
    ));
}

#[test]
fn parses_record_literals_property_access_and_assignment() {
    let program = parse_source(
        r#"
int function main() {
    const user = { name: "Ada", age: 36, };
    let alias = user;
    alias.age = 42;
    return alias.age;
}
"#,
    );

    let statements = &program.functions[0].body.statements;
    let Statement::VariableDeclaration(user) = &statements[0] else {
        panic!("expected record declaration");
    };
    assert!(matches!(
        user.initializer.kind,
        ExpressionKind::RecordLiteral(ref fields) if fields.len() == 2
    ));
    let Statement::Assignment(assignment) = &statements[2] else {
        panic!("expected property assignment");
    };
    assert!(matches!(
        assignment.target,
        rustscript_compiler::ast::AssignmentTarget::Property { ref object, ref name }
            if object == "alias" && name == "age"
    ));
    let Statement::Return(return_statement) = &statements[3] else {
        panic!("expected return statement");
    };
    assert!(matches!(
        return_statement.value.as_ref().map(|value| &value.kind),
        Some(ExpressionKind::Property { name, .. }) if name == "age"
    ));
}

#[test]
fn parses_typed_arrow_parameters_and_expression_bodies() {
    let program = parse_source(
        r#"
int function main() {
    let add = (int left, int right) => left + right;
    let read = () => add(20, 22);
    return read();
}
"#,
    );
    let Statement::VariableDeclaration(add) = &program.functions[0].body.statements[0] else {
        panic!("expected arrow function declaration");
    };
    let ExpressionKind::Lambda { parameters, body } = &add.initializer.kind else {
        panic!("expected lambda expression");
    };
    assert_eq!(parameters.len(), 2);
    assert_eq!(parameters[0].type_name, TypeName::Int);
    assert!(matches!(body.kind, ExpressionKind::Binary { .. }));

    let Statement::VariableDeclaration(read) = &program.functions[0].body.statements[1] else {
        panic!("expected zero-parameter arrow declaration");
    };
    assert!(matches!(
        read.initializer.kind,
        ExpressionKind::Lambda { ref parameters, .. } if parameters.is_empty()
    ));
}

#[test]
fn parses_throw_and_typed_try_catch_statements() {
    let program = parse_source(
        r#"
void function run() {
    try {
        throw "failure";
    } catch (string message) {
        print(message);
    }
}
"#,
    );
    let Statement::TryCatch(statement) = &program.functions[0].body.statements[0] else {
        panic!("expected try/catch statement");
    };
    assert_eq!(statement.error_name, "message");
    assert!(matches!(
        statement.try_block.statements[0],
        Statement::Throw(_)
    ));

    let tokens =
        lex("void function run() { try {} catch (int error) {} }").expect("source should lex");
    let diagnostics = parse(&tokens).expect_err("catch binding must have string type");
    assert!(diagnostics[0]
        .message
        .contains("expected `string` catch parameter type"));
}

#[test]
fn parses_async_functions_and_await_expressions() {
    let program = parse_source(
        r#"
async int function value() {
    return 42;
}

async int function main() {
    return await value();
}
"#,
    );
    assert!(program.functions[0].is_async);
    assert!(program.functions[1].is_async);
    let Statement::Return(return_statement) = &program.functions[1].body.statements[0] else {
        panic!("expected return statement");
    };
    assert!(matches!(
        return_statement.value.as_ref().map(|value| &value.kind),
        Some(ExpressionKind::Await(_))
    ));
}

#[test]
fn rejects_void_array_types() {
    let tokens = lex("void[] function invalid() { return; }").expect("source should lex");
    let diagnostics = parse(&tokens).expect_err("void arrays are not valid types");
    assert!(diagnostics[0]
        .message
        .contains("array element type must be a non-void primitive type"));
}

#[test]
fn parses_classes_with_typed_fields_constructors_methods_and_calls() {
    let program = parse_source(
        r#"
class Counter {
    int value;
    constructor(int initial) {
        this.value = initial;
    }
    int function add(int amount) {
        this.value = this.value + amount;
        return this.value;
    }
}

int function main() {
    Counter counter = new Counter(40);
    return counter.add(2);
}
"#,
    );

    let class = &program.classes[0];
    assert_eq!(class.name, "Counter");
    assert_eq!(class.fields.len(), 1);
    assert_eq!(class.fields[0].name, "value");
    assert_eq!(class.constructor_parameters[0].name, "initial");
    assert_eq!(class.methods[0].name, "add");

    let Statement::VariableDeclaration(declaration) = &program.functions[0].body.statements[0]
    else {
        panic!("expected class instance declaration");
    };
    assert!(matches!(
        declaration.initializer.kind,
        ExpressionKind::New { .. }
    ));

    let Statement::Return(return_statement) = &program.functions[0].body.statements[1] else {
        panic!("expected return statement");
    };
    let Some(expression) = &return_statement.value else {
        panic!("expected return expression");
    };
    assert!(matches!(expression.kind, ExpressionKind::MethodCall { .. }));
}
