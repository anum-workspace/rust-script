use rustscript_compiler::ast::{
    BinaryOperator, ExpressionKind, Literal, Mutability, Statement, TypeName,
};
use rustscript_compiler::lexer::lex;
use rustscript_compiler::parser::parse;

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
