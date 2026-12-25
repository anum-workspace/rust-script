use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::ast::{
    Block, Expression, ExpressionKind, FunctionDeclaration, ImportDeclaration, ParsedModule,
    Program, Statement,
};
use crate::diagnostics::{Diagnostic, SourceLocation, SourceSpan};
use crate::{lexer, parser};

#[derive(Clone, Debug)]
pub struct SourceFile {
    pub path: PathBuf,
    pub start_offset: usize,
    pub end_offset: usize,
}

#[derive(Clone, Debug)]
pub struct ResolvedModules {
    pub program: Program,
    pub source_files: Vec<SourceFile>,
}

impl ResolvedModules {
    pub fn path_for_offset(&self, offset: usize) -> Option<&Path> {
        self.source_files
            .iter()
            .find(|file| file.start_offset <= offset && offset <= file.end_offset)
            .map(|file| file.path.as_path())
    }
}

#[derive(Clone, Debug)]
pub struct ModuleDiagnostic {
    pub path: PathBuf,
    pub diagnostic: Diagnostic,
}

struct ModuleData {
    path: PathBuf,
    parsed: ParsedModule,
    imported_modules: Vec<usize>,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum VisitState {
    Visiting,
    Complete,
}

const SOURCE_EXTENSION: &str = "rss";

struct Resolver {
    modules: Vec<Option<ModuleData>>,
    visits: HashMap<PathBuf, (usize, VisitState)>,
    source_files: Vec<SourceFile>,
    next_source_offset: usize,
    diagnostics: Vec<ModuleDiagnostic>,
}

pub fn resolve(entry_path: &Path) -> Result<ResolvedModules, Vec<ModuleDiagnostic>> {
    if entry_path
        .extension()
        .and_then(|extension| extension.to_str())
        != Some(SOURCE_EXTENSION)
    {
        return Err(vec![ModuleDiagnostic {
            path: entry_path.to_path_buf(),
            diagnostic: Diagnostic::new(
                "RustScript source files must use the `.rss` extension; `.rsx` UI files are not supported yet",
                SourceSpan::empty(SourceLocation::new(0, 1, 1)),
            ),
        }]);
    }

    let mut resolver = Resolver {
        modules: Vec::new(),
        visits: HashMap::new(),
        source_files: Vec::new(),
        next_source_offset: 0,
        diagnostics: Vec::new(),
    };

    let entry = match fs::canonicalize(entry_path) {
        Ok(path) => path,
        Err(error) => {
            return Err(vec![ModuleDiagnostic {
                path: entry_path.to_path_buf(),
                diagnostic: Diagnostic::new(
                    format!("failed to read source `{}`: {error}", entry_path.display()),
                    SourceSpan::empty(SourceLocation::new(0, 1, 1)),
                ),
            }]);
        }
    };
    resolver.visit(&entry, None);
    if !resolver.diagnostics.is_empty() {
        return Err(resolver.diagnostics);
    }

    let modules: Vec<ModuleData> = resolver.modules.into_iter().flatten().collect();
    let mut program = Program {
        classes: Vec::new(),
        functions: Vec::new(),
    };
    let mut symbol_tables = Vec::with_capacity(modules.len());
    for (module_index, module) in modules.iter().enumerate() {
        let mut local_symbols = HashMap::new();
        let mut seen_names = HashSet::new();
        let mut functions = module.parsed.program.functions.clone();
        for (function_index, function) in functions.iter_mut().enumerate() {
            if !seen_names.insert(function.name.clone()) {
                resolver.diagnostics.push(ModuleDiagnostic {
                    path: module.path.clone(),
                    diagnostic: Diagnostic::new(
                        format!("function `{}` is already declared", function.name),
                        function.span,
                    ),
                });
            }
            function.symbol = if module_index == 0 && function.name == "main" {
                "main".to_owned()
            } else {
                format!("__rs_module_{module_index}_function_{function_index}")
            };
            local_symbols
                .entry(function.name.clone())
                .or_insert_with(|| function.symbol.clone());
        }
        symbol_tables.push(local_symbols);
    }

    let mut imported_symbols = Vec::with_capacity(modules.len());
    for (module_index, module) in modules.iter().enumerate() {
        let mut imports_by_name = HashMap::new();
        for (import_index, import) in module.parsed.imports.iter().enumerate() {
            let target_index = module.imported_modules[import_index];
            let target = &modules[target_index];
            for item in &import.items {
                if imports_by_name.contains_key(&item.local_name) {
                    resolver.diagnostics.push(ModuleDiagnostic {
                        path: module.path.clone(),
                        diagnostic: Diagnostic::new(
                            format!(
                                "import name `{}` is already declared in this module",
                                item.local_name
                            ),
                            item.span,
                        ),
                    });
                    continue;
                }
                if symbol_tables[module_index].contains_key(&item.local_name) {
                    resolver.diagnostics.push(ModuleDiagnostic {
                        path: module.path.clone(),
                        diagnostic: Diagnostic::new(
                            format!(
                                "import name `{}` conflicts with a local function",
                                item.local_name
                            ),
                            item.span,
                        ),
                    });
                    continue;
                }
                if !target
                    .parsed
                    .exported_functions
                    .iter()
                    .any(|name| name == &item.imported_name)
                {
                    resolver.diagnostics.push(ModuleDiagnostic {
                        path: module.path.clone(),
                        diagnostic: Diagnostic::new(
                            format!(
                                "module `{}` does not export function `{}`",
                                import.path, item.imported_name
                            ),
                            item.span,
                        ),
                    });
                    continue;
                }
                let Some(symbol) = symbol_tables[target_index].get(&item.imported_name) else {
                    continue;
                };
                imports_by_name.insert(item.local_name.clone(), symbol.clone());
            }
        }
        imported_symbols.push(imports_by_name);
    }
    if !resolver.diagnostics.is_empty() {
        return Err(resolver.diagnostics);
    }

    let mut resolved_functions = Vec::new();
    for (module_index, module) in modules.iter().enumerate() {
        let local = &symbol_tables[module_index];
        let imported = &imported_symbols[module_index];
        for mut function in module.parsed.program.functions.clone() {
            function.symbol = local[&function.name].clone();
            rewrite_function(&mut function, local, imported);
            resolved_functions.push(function);
        }
    }
    program.functions = resolved_functions;
    let mut resolved_classes = Vec::new();
    for (module_index, module) in modules.iter().enumerate() {
        for mut class in module.parsed.program.classes.clone() {
            for method in &mut class.methods {
                rewrite_function(
                    method,
                    &symbol_tables[module_index],
                    &imported_symbols[module_index],
                );
            }
            resolved_classes.push(class);
        }
    }
    program.classes = resolved_classes;

    Ok(ResolvedModules {
        program,
        source_files: resolver.source_files,
    })
}

impl Resolver {
    fn visit(&mut self, path: &Path, import_site: Option<(&Path, SourceSpan)>) -> Option<usize> {
        let canonical_path = match fs::canonicalize(path) {
            Ok(path) => path,
            Err(error) => {
                let (diagnostic_path, span) = import_site.map_or_else(
                    || {
                        (
                            path.to_path_buf(),
                            SourceSpan::empty(SourceLocation::new(0, 1, 1)),
                        )
                    },
                    |(source, span)| (source.to_path_buf(), span),
                );
                self.diagnostics.push(ModuleDiagnostic {
                    path: diagnostic_path,
                    diagnostic: Diagnostic::new(
                        format!("failed to resolve module `{}`: {error}", path.display()),
                        span,
                    ),
                });
                return None;
            }
        };
        if let Some((index, state)) = self.visits.get(&canonical_path).copied() {
            if state == VisitState::Visiting {
                if let Some((source, span)) = import_site {
                    self.diagnostics.push(ModuleDiagnostic {
                        path: source.to_path_buf(),
                        diagnostic: Diagnostic::new(
                            format!(
                                "module dependency cycle detected while importing `{}`",
                                canonical_path.display()
                            ),
                            span,
                        ),
                    });
                }
                return None;
            }
            return Some(index);
        }

        let source = match fs::read_to_string(&canonical_path) {
            Ok(source) => source,
            Err(error) => {
                let (diagnostic_path, span) = import_site.map_or_else(
                    || {
                        (
                            canonical_path.clone(),
                            SourceSpan::empty(SourceLocation::new(0, 1, 1)),
                        )
                    },
                    |(source, span)| (source.to_path_buf(), span),
                );
                self.diagnostics.push(ModuleDiagnostic {
                    path: diagnostic_path,
                    diagnostic: Diagnostic::new(
                        format!(
                            "failed to read module `{}`: {error}",
                            canonical_path.display()
                        ),
                        span,
                    ),
                });
                return None;
            }
        };
        let mut tokens = match lexer::lex(&source) {
            Ok(tokens) => tokens,
            Err(diagnostics) => {
                self.diagnostics
                    .extend(diagnostics.into_iter().map(|diagnostic| ModuleDiagnostic {
                        path: canonical_path.clone(),
                        diagnostic,
                    }));
                return None;
            }
        };
        let source_start = self.next_source_offset;
        let source_end = source_start + source.len();
        self.next_source_offset = source_end + 1;
        for token in &mut tokens {
            token.span.start.offset += source_start;
            token.span.end.offset += source_start;
        }
        let parsed = match parser::parse_module(&tokens) {
            Ok(parsed) => parsed,
            Err(diagnostics) => {
                self.diagnostics
                    .extend(diagnostics.into_iter().map(|diagnostic| ModuleDiagnostic {
                        path: canonical_path.clone(),
                        diagnostic,
                    }));
                return None;
            }
        };
        let index = self.modules.len();
        self.modules.push(None);
        self.visits
            .insert(canonical_path.clone(), (index, VisitState::Visiting));
        self.source_files.push(SourceFile {
            path: canonical_path.clone(),
            start_offset: source_start,
            end_offset: source_end,
        });

        let mut imported_modules = Vec::with_capacity(parsed.imports.len());
        for import in &parsed.imports {
            let imported_path = match import_path(&canonical_path, import) {
                Ok(path) => path,
                Err(diagnostic) => {
                    self.diagnostics.push(ModuleDiagnostic {
                        path: canonical_path.clone(),
                        diagnostic,
                    });
                    continue;
                }
            };
            if let Some(imported_index) =
                self.visit(&imported_path, Some((&canonical_path, import.span)))
            {
                imported_modules.push(imported_index);
            }
        }
        if imported_modules.len() != parsed.imports.len() {
            self.modules[index] = Some(ModuleData {
                path: canonical_path,
                parsed,
                imported_modules,
            });
            self.visits.insert(
                self.modules[index]
                    .as_ref()
                    .expect("module stored")
                    .path
                    .clone(),
                (index, VisitState::Complete),
            );
            return None;
        }
        self.modules[index] = Some(ModuleData {
            path: canonical_path.clone(),
            parsed,
            imported_modules,
        });
        self.visits
            .insert(canonical_path, (index, VisitState::Complete));
        Some(index)
    }
}

fn import_path(importer: &Path, import: &ImportDeclaration) -> Result<PathBuf, Diagnostic> {
    let relative_path = Path::new(&import.path);
    let relative_prefix = import.path.starts_with("./") || import.path.starts_with("../");
    if !relative_prefix || relative_path.is_absolute() {
        return Err(Diagnostic::new(
            "module imports must use a relative path beginning with `./` or `../`",
            import.span,
        ));
    }
    if relative_path
        .extension()
        .and_then(|extension| extension.to_str())
        != Some(SOURCE_EXTENSION)
    {
        return Err(Diagnostic::new(
            "module imports must target `.rss` source files; `.rsx` UI files are not supported yet",
            import.span,
        ));
    }
    Ok(importer
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(relative_path))
}

fn rewrite_function(
    function: &mut FunctionDeclaration,
    local_functions: &HashMap<String, String>,
    imported_functions: &HashMap<String, String>,
) {
    let mut scopes = vec![function
        .parameters
        .iter()
        .map(|parameter| parameter.name.clone())
        .collect()];
    rewrite_block_contents(
        &mut function.body,
        local_functions,
        imported_functions,
        &mut scopes,
    );
}

fn rewrite_block_contents(
    block: &mut Block,
    local_functions: &HashMap<String, String>,
    imported_functions: &HashMap<String, String>,
    scopes: &mut Vec<HashSet<String>>,
) {
    for statement in &mut block.statements {
        rewrite_statement(statement, local_functions, imported_functions, scopes);
    }
}

fn rewrite_scoped_block(
    block: &mut Block,
    local_functions: &HashMap<String, String>,
    imported_functions: &HashMap<String, String>,
    scopes: &mut Vec<HashSet<String>>,
) {
    scopes.push(HashSet::new());
    rewrite_block_contents(block, local_functions, imported_functions, scopes);
    scopes.pop();
}

fn rewrite_statement(
    statement: &mut Statement,
    local_functions: &HashMap<String, String>,
    imported_functions: &HashMap<String, String>,
    scopes: &mut Vec<HashSet<String>>,
) {
    match statement {
        Statement::VariableDeclaration(declaration) => {
            scopes
                .last_mut()
                .expect("function scope exists")
                .insert(declaration.name.clone());
            rewrite_expression(
                &mut declaration.initializer,
                local_functions,
                imported_functions,
                scopes,
            );
        }
        Statement::Assignment(assignment) => {
            if let crate::ast::AssignmentTarget::ArrayIndex { index, .. } = &mut assignment.target {
                rewrite_expression(index, local_functions, imported_functions, scopes);
            }
            rewrite_expression(
                &mut assignment.value,
                local_functions,
                imported_functions,
                scopes,
            );
        }
        Statement::Expression(expression) => {
            rewrite_expression(expression, local_functions, imported_functions, scopes);
        }
        Statement::Return(statement) => {
            if let Some(value) = &mut statement.value {
                rewrite_expression(value, local_functions, imported_functions, scopes);
            }
        }
        Statement::Throw(statement) => {
            rewrite_expression(
                &mut statement.value,
                local_functions,
                imported_functions,
                scopes,
            );
        }
        Statement::Block(block) => {
            rewrite_scoped_block(block, local_functions, imported_functions, scopes);
        }
        Statement::If(statement) => {
            rewrite_expression(
                &mut statement.condition,
                local_functions,
                imported_functions,
                scopes,
            );
            rewrite_scoped_block(
                &mut statement.then_block,
                local_functions,
                imported_functions,
                scopes,
            );
            if let Some(block) = &mut statement.else_block {
                rewrite_scoped_block(block, local_functions, imported_functions, scopes);
            }
        }
        Statement::While(statement) => {
            rewrite_expression(
                &mut statement.condition,
                local_functions,
                imported_functions,
                scopes,
            );
            rewrite_scoped_block(
                &mut statement.body,
                local_functions,
                imported_functions,
                scopes,
            );
        }
        Statement::TryCatch(statement) => {
            rewrite_scoped_block(
                &mut statement.try_block,
                local_functions,
                imported_functions,
                scopes,
            );
            scopes.push(HashSet::from([statement.error_name.clone()]));
            rewrite_block_contents(
                &mut statement.catch_block,
                local_functions,
                imported_functions,
                scopes,
            );
            scopes.pop();
        }
    }
}

fn rewrite_expression(
    expression: &mut Expression,
    local_functions: &HashMap<String, String>,
    imported_functions: &HashMap<String, String>,
    scopes: &mut Vec<HashSet<String>>,
) {
    match &mut expression.kind {
        ExpressionKind::Unary { operand, .. } => {
            rewrite_expression(operand, local_functions, imported_functions, scopes);
        }
        ExpressionKind::Await(operand) => {
            rewrite_expression(operand, local_functions, imported_functions, scopes);
        }
        ExpressionKind::New { arguments, .. } => {
            for argument in arguments {
                rewrite_expression(argument, local_functions, imported_functions, scopes);
            }
        }
        ExpressionKind::MethodCall {
            receiver,
            arguments,
            ..
        } => {
            rewrite_expression(receiver, local_functions, imported_functions, scopes);
            for argument in arguments {
                rewrite_expression(argument, local_functions, imported_functions, scopes);
            }
        }
        ExpressionKind::Binary { left, right, .. } => {
            rewrite_expression(left, local_functions, imported_functions, scopes);
            rewrite_expression(right, local_functions, imported_functions, scopes);
        }
        ExpressionKind::Array(elements) => {
            for element in elements {
                rewrite_expression(element, local_functions, imported_functions, scopes);
            }
        }
        ExpressionKind::Index { array, index } => {
            rewrite_expression(array, local_functions, imported_functions, scopes);
            rewrite_expression(index, local_functions, imported_functions, scopes);
        }
        ExpressionKind::RecordLiteral(fields) => {
            for field in fields {
                rewrite_expression(
                    &mut field.value,
                    local_functions,
                    imported_functions,
                    scopes,
                );
            }
        }
        ExpressionKind::Lambda { parameters, body } => {
            scopes.push(
                parameters
                    .iter()
                    .map(|parameter| parameter.name.clone())
                    .collect(),
            );
            rewrite_expression(body, local_functions, imported_functions, scopes);
            scopes.pop();
        }
        ExpressionKind::Property { object, .. } => {
            rewrite_expression(object, local_functions, imported_functions, scopes);
        }
        ExpressionKind::Call {
            function,
            display_name,
            arguments,
        } => {
            let is_shadowed = scopes
                .iter()
                .rev()
                .any(|scope| scope.contains(display_name));
            if !is_shadowed {
                if let Some(symbol) = local_functions.get(display_name) {
                    *function = symbol.clone();
                } else if let Some(symbol) = imported_functions.get(display_name) {
                    *function = symbol.clone();
                }
            }
            for argument in arguments {
                rewrite_expression(argument, local_functions, imported_functions, scopes);
            }
        }
        ExpressionKind::Identifier(_) | ExpressionKind::Literal(_) => {}
    }
}
