use super::*;

struct SourceCollector<'a> {
    resolver: Option<&'a mut dyn SourceResolver>,
    routines: HashMap<String, Arc<Routine>>,
    visited: HashSet<String>,
    active: HashSet<String>,
    diagnostics: Vec<Diagnostic>,
}

impl SourceCollector<'_> {
    fn include_module(
        &mut self,
        source: &str,
        identifier: &str,
        is_root: bool,
        depth: usize,
    ) -> Option<Vec<Statement>> {
        if depth > MAX_NESTING {
            self.diagnostics.push(Diagnostic {
                span: Span {
                    source: identifier.to_owned(),
                    ..Span::default()
                },
                message: "maximum Einfügen nesting depth exceeded".to_owned(),
            });
            return None;
        }
        if self.active.contains(identifier) {
            self.diagnostics.push(Diagnostic {
                span: Span {
                    source: identifier.to_owned(),
                    ..Span::default()
                },
                message: "cyclic Einfügen library reference".to_owned(),
            });
            return None;
        }
        if self.visited.contains(identifier) {
            return Some(Vec::new());
        }
        self.active.insert(identifier.to_owned());
        let module = match Parser::new(source, identifier).and_then(Parser::parse_module) {
            Ok(module) => module,
            Err(diagnostics) => {
                self.diagnostics.extend(diagnostics);
                self.active.remove(identifier);
                return None;
            }
        };
        for routine in module.routines {
            let key = canonical(&routine.name);
            if self.routines.contains_key(&key) {
                self.diagnostics.push(Diagnostic {
                    span: routine.span.clone(),
                    message: format!("routine `{}` is defined more than once", routine.name),
                });
            } else {
                self.routines.insert(key, Arc::new(routine));
            }
        }
        for (request, span) in module.imports {
            let Some(resolver) = self.resolver.as_deref_mut() else {
                self.diagnostics.push(Diagnostic {
                    span,
                    message: "Einfügen requires parse_with_resolver".to_owned(),
                });
                continue;
            };
            match resolver.resolve(identifier, &request) {
                Ok(file) => {
                    self.include_module(&file.contents, &file.identifier, false, depth + 1);
                }
                Err(error) => self.diagnostics.push(Diagnostic {
                    span,
                    message: format!("cannot load library `{request}`: {error}"),
                }),
            }
        }
        self.visited.insert(identifier.to_owned());
        self.active.remove(identifier);
        if !is_root && !module.body.is_empty() {
            self.diagnostics.push(Diagnostic {
                span: Span {
                    source: identifier.to_owned(),
                    ..Span::default()
                },
                message: "an Einfügen library may contain routines but no main program".to_owned(),
            });
        }
        Some(if is_root { module.body } else { Vec::new() })
    }
}

fn build_program(
    source: &str,
    source_name: &str,
    resolver: Option<&mut dyn SourceResolver>,
) -> Result<Program, Vec<Diagnostic>> {
    let mut collector = SourceCollector {
        resolver,
        routines: HashMap::new(),
        visited: HashSet::new(),
        active: HashSet::new(),
        diagnostics: Vec::new(),
    };
    let body = collector
        .include_module(source, source_name, true, 0)
        .unwrap_or_default();
    validate_declaration_order(&body, &collector.routines, &mut collector.diagnostics);
    for routine in collector.routines.values() {
        validate_declaration_order(
            &routine.body,
            &collector.routines,
            &mut collector.diagnostics,
        );
    }
    if collector.diagnostics.is_empty() {
        Ok(Program {
            routines: collector.routines,
            body,
        })
    } else {
        Err(collector.diagnostics)
    }
}

/// Parses a Robot Karol program that does not use `Einfügen`.
pub fn parse(source: &str) -> Result<Program, Vec<Diagnostic>> {
    build_program(source, "<source>", None)
}

/// Parses a program and resolves any `Einfügen` directives through `resolver`.
pub fn parse_with_resolver(
    source: &str,
    source_identifier: &str,
    resolver: &mut impl SourceResolver,
) -> Result<Program, Vec<Diagnostic>> {
    build_program(source, source_identifier, Some(resolver))
}

fn validate_declaration_order(
    statements: &[Statement],
    routines: &HashMap<String, Arc<Routine>>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    fn check(
        name: &str,
        span: &Span,
        routines: &HashMap<String, Arc<Routine>>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        if let Some(routine) = routines.get(name)
            && span.source == routine.span.source
            && (span.line, span.column) < (routine.span.line, routine.span.column)
        {
            diagnostics.push(Diagnostic {
                span: span.clone(),
                message: format!("routine `{}` is used before its declaration", routine.name),
            });
        }
    }
    fn condition(
        call: &ConditionCall,
        routines: &HashMap<String, Arc<Routine>>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let name = if routines.contains_key(&call.name) {
            call.name.as_str()
        } else {
            call.name.strip_prefix("NICHT").unwrap_or(&call.name)
        };
        check(name, &call.span, routines, diagnostics);
    }
    for statement in statements {
        match statement {
            Statement::Call { name, span, .. } => check(name, span, routines, diagnostics),
            Statement::If {
                condition: call,
                then_body,
                else_body,
                ..
            } => {
                condition(call, routines, diagnostics);
                validate_declaration_order(then_body, routines, diagnostics);
                validate_declaration_order(else_body, routines, diagnostics);
            }
            Statement::Repeat { mode, body, .. } => {
                match mode {
                    RepeatMode::While(call)
                    | RepeatMode::PostWhile(call)
                    | RepeatMode::PostUntil(call) => condition(call, routines, diagnostics),
                    _ => {}
                }
                validate_declaration_order(body, routines, diagnostics);
            }
            _ => {}
        }
    }
}
