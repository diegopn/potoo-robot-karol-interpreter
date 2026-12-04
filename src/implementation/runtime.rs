#[derive(Clone, Debug)]
struct Routine {
    name: String,
    parameters: Vec<String>,
    kind: RoutineKind,
    body: Vec<Statement>,
    span: Span,
}

struct Module {
    routines: Vec<Routine>,
    imports: Vec<(String, Span)>,
    body: Vec<Statement>,
}

pub struct Program {
    routines: HashMap<String, Arc<Routine>>,
    body: Vec<Statement>,
}

impl Program {
    pub fn instruction_names(&self) -> Vec<String> {
        let mut names = self
            .routines
            .values()
            .filter(|routine| routine.kind == RoutineKind::Instruction)
            .map(|routine| routine.name.clone())
            .collect::<Vec<_>>();
        names.sort_by_key(|name| canonical(name));
        names
    }

    pub fn condition_names(&self) -> Vec<String> {
        let mut names = self
            .routines
            .values()
            .filter(|routine| routine.kind == RoutineKind::Condition)
            .map(|routine| routine.name.clone())
            .collect::<Vec<_>>();
        names.sort_by_key(|name| canonical(name));
        names
    }
}

struct Parser<'a> {
    source: &'a str,
    tokens: Vec<Token>,
    cursor: usize,
    expression_depth: usize,
}

impl<'a> Parser<'a> {
    fn new(source: &'a str, source_name: &str) -> Result<Self, Vec<Diagnostic>> {
        Ok(Self {
            source,
            tokens: lex(source, source_name)?,
            cursor: 0,
            expression_depth: 0,
        })
    }

    fn parse_module(mut self) -> Result<Module, Vec<Diagnostic>> {
        let mut module = Module {
            routines: Vec::new(),
            imports: Vec::new(),
            body: Vec::new(),
        };
        while !self.at_end() {
            self.skip_separators();
            if self.at_end() {
                break;
            }
            if self.word_is("EINFÜGEN") {
                module.imports.push(self.parse_import()?);
            } else if self.word_is("ANWEISUNG") || self.word_is("METHODE") {
                module
                    .routines
                    .push(self.parse_routine(RoutineKind::Instruction)?);
            } else if self.word_is("BEDINGUNG") {
                module
                    .routines
                    .push(self.parse_routine(RoutineKind::Condition)?);
            } else if self.word_is("PROGRAMM") {
                let span = self.advance().span;
                module
                    .body
                    .extend(self.block_until(&["ENDEPROGRAMM", "*PROGRAMM"], 0)?);
                if self.at_end() {
                    return Err(vec![self.diagnostic(span, "missing endeProgramm")]);
                }
                self.advance();
                self.skip_separators();
                if !self.at_end() {
                    return Err(vec![self.error_here("content after endeProgramm")]);
                }
            } else {
                module.body.push(self.statement(0)?);
            }
        }
        Ok(module)
    }

    fn parse_import(&mut self) -> Result<(String, Span), Vec<Diagnostic>> {
        let start_token = self.advance();
        let start = start_token.span.clone();
        self.skip_separators();
        let first = self.current().clone();
        debug_assert!(first.end >= first.start);
        if matches!(first.kind, TokenKind::End) {
            return Err(vec![
                self.diagnostic(start, "Einfügen requires a library path"),
            ]);
        }
        let terminator_index = (self.cursor..self.tokens.len())
            .find(|index| {
                matches!(
                    &self.tokens[*index].kind,
                    TokenKind::Word(word)
                        if matches!(canonical(word).as_str(), "ENDEEINFÜGEN" | "*EINFÜGEN")
                )
            })
            .ok_or_else(|| vec![self.diagnostic(start.clone(), "missing endeEinfügen")])?;
        let request = match &first.kind {
            TokenKind::String(value) => value.clone(),
            _ => self.source[first.start..self.tokens[terminator_index].start]
                .lines()
                .next()
                .unwrap_or_default()
                .trim()
                .to_owned(),
        };
        if request.is_empty() {
            return Err(vec![
                self.diagnostic(start, "Einfügen requires a library path"),
            ]);
        }
        self.cursor = terminator_index + 1;
        Ok((request, start))
    }

    fn parse_routine(&mut self, kind: RoutineKind) -> Result<Routine, Vec<Diagnostic>> {
        let header = self.advance();
        let name_token = self.take_word("expected a routine name")?;
        let name = match name_token.kind {
            TokenKind::Word(name) => name,
            _ => unreachable!(),
        };
        if !valid_identifier(&name) {
            return Err(vec![
                self.diagnostic(name_token.span, "invalid routine name"),
            ]);
        }
        if is_reserved_identifier(&name) {
            return Err(vec![self.diagnostic(
                name_token.span,
                "routine names cannot replace reserved Robot Karol names",
            )]);
        }
        let mut parameters: Vec<String> = Vec::new();
        if self.take_if(|kind| matches!(kind, TokenKind::LeftParen)) {
            if !self.take_if(|kind| matches!(kind, TokenKind::RightParen)) {
                loop {
                    let parameter = self.take_word("expected a parameter name")?;
                    let TokenKind::Word(parameter_name) = parameter.kind else {
                        unreachable!()
                    };
                    if !valid_identifier(&parameter_name) {
                        return Err(vec![
                            self.diagnostic(parameter.span, "invalid parameter name"),
                        ]);
                    }
                    if is_reserved_identifier(&parameter_name) {
                        return Err(vec![self.diagnostic(
                            parameter.span,
                            "parameter names cannot use reserved Robot Karol names",
                        )]);
                    }
                    let key = canonical(&parameter_name);
                    if parameters.iter().any(|existing| canonical(existing) == key) {
                        return Err(vec![
                            self.diagnostic(parameter.span, "duplicate parameter name"),
                        ]);
                    }
                    parameters.push(parameter_name);
                    if self.take_if(|kind| matches!(kind, TokenKind::Comma)) {
                        continue;
                    }
                    self.expect_if(
                        |kind| matches!(kind, TokenKind::RightParen),
                        "expected ')' after routine parameters",
                    )?;
                    break;
                }
            }
        }
        let stops: &[&str] = match kind {
            RoutineKind::Instruction => &["ENDEANWEISUNG", "ENDEMETHODE", "*ANWEISUNG", "*METHODE"],
            RoutineKind::Condition => &["ENDEBEDINGUNG", "*BEDINGUNG"],
        };
        let body = self.block_until(stops, 1)?;
        if self.at_end() {
            return Err(vec![self.diagnostic(
                header.span,
                "routine definition is missing its end marker",
            )]);
        }
        self.advance();
        Ok(Routine {
            name,
            parameters,
            kind,
            body,
            span: header.span,
        })
    }

    fn block_until(
        &mut self,
        stops: &[&str],
        depth: usize,
    ) -> Result<Vec<Statement>, Vec<Diagnostic>> {
        if depth > MAX_NESTING {
            return Err(vec![
                self.error_here("maximum block nesting depth exceeded"),
            ]);
        }
        let mut statements = Vec::new();
        loop {
            self.skip_separators();
            if self.at_end()
                || self
                    .current_word()
                    .is_some_and(|word| stops.contains(&word.as_str()))
            {
                return Ok(statements);
            }
            statements.push(self.statement(depth)?);
        }
    }

    fn statement(&mut self, depth: usize) -> Result<Statement, Vec<Diagnostic>> {
        if depth > MAX_NESTING {
            return Err(vec![
                self.error_here("maximum block nesting depth exceeded"),
            ]);
        }
        if self.word_is("WENN") {
            return self.parse_if(depth);
        }
        if self.word_is("WIEDERHOLE") {
            return self.parse_repeat(depth);
        }
        if self.word_is("SCHNELL") || self.word_is("LANGSAM") {
            let token = self.advance();
            let fast = self
                .token_word(&token)
                .is_some_and(|word| canonical(word) == "SCHNELL");
            return Ok(Statement::Speed {
                fast,
                span: token.span,
            });
        }
        if self.word_is("WAHR") || self.word_is("FALSCH") {
            let token = self.advance();
            let value = self
                .token_word(&token)
                .is_some_and(|word| canonical(word) == "WAHR");
            return Ok(Statement::Truth {
                value,
                span: token.span,
            });
        }
        if self.word_is("SONST")
            || self.word_is("ENDEWENN")
            || self.word_is("*WENN")
            || self.word_is("ENDEWIEDERHOLE")
            || self.word_is("*WIEDERHOLE")
        {
            return Err(vec![
                self.error_here("unexpected control-structure end marker"),
            ]);
        }
        let (name, span) = self.parse_call_name()?;
        let arguments = self.parse_arguments()?;
        Ok(Statement::Call {
            name: canonical(&name),
            arguments,
            span,
        })
    }

    fn parse_if(&mut self, depth: usize) -> Result<Statement, Vec<Diagnostic>> {
        let start = self.advance();
        let condition = self.parse_condition()?;
        self.expect_word("DANN")?;
        let then_body = self.block_until(&["SONST", "ENDEWENN", "*WENN"], depth + 1)?;
        let else_body = if self.word_is("SONST") {
            self.advance();
            self.block_until(&["ENDEWENN", "*WENN"], depth + 1)?
        } else {
            Vec::new()
        };
        if self.at_end() {
            return Err(vec![
                self.diagnostic(start.span, "wenn block is missing endewenn"),
            ]);
        }
        self.advance();
        Ok(Statement::If {
            condition,
            then_body,
            else_body,
            span: start.span,
        })
    }

    fn parse_repeat(&mut self, depth: usize) -> Result<Statement, Vec<Diagnostic>> {
        let start = self.advance();
        self.skip_separators();
        if self.word_is("IMMER") {
            self.advance();
            let body = self.block_repeat_body(depth + 1)?;
            return self.finish_repeat(RepeatMode::Forever, body, start.span, false);
        } else if self.word_is("SOLANGE") {
            self.advance();
            let condition = self.parse_condition()?;
            let body = self.block_repeat_body(depth + 1)?;
            return self.finish_repeat(RepeatMode::While(condition), body, start.span, false);
        }
        let count_cursor = self.cursor;
        let possible_count = self.expression(0);
        let (mode, post_test) = if possible_count.is_ok() && self.word_is("MAL") {
            let count = possible_count.expect("checked as a successful count expression");
            self.advance();
            (RepeatMode::Counted(count), false)
        } else {
            self.cursor = count_cursor;
            (RepeatMode::Forever, true)
        };
        let body = self.block_repeat_body(depth + 1)?;
        self.finish_repeat(mode, body, start.span, post_test)
    }

    fn block_repeat_body(&mut self, depth: usize) -> Result<Vec<Statement>, Vec<Diagnostic>> {
        self.block_until(&["ENDEWIEDERHOLE", "*WIEDERHOLE"], depth)
    }

    fn finish_repeat(
        &mut self,
        mut mode: RepeatMode,
        body: Vec<Statement>,
        span: Span,
        post_test: bool,
    ) -> Result<Statement, Vec<Diagnostic>> {
        if self.at_end() {
            return Err(vec![
                self.diagnostic(span, "wiederhole block is missing endewiederhole"),
            ]);
        }
        self.advance();
        self.skip_separators();
        if self.word_is("SOLANGE") {
            if !post_test {
                return Err(vec![
                    self.error_here("post-test solange requires a bare wiederhole block"),
                ]);
            }
            self.advance();
            let condition = self.parse_condition()?;
            mode = RepeatMode::PostWhile(condition);
        } else if self.word_is("BIS") {
            if !post_test {
                return Err(vec![
                    self.error_here("post-test bis requires a bare wiederhole block"),
                ]);
            }
            self.advance();
            let condition = self.parse_condition()?;
            mode = RepeatMode::PostUntil(condition);
        } else if post_test {
            return Err(vec![self.error_here(
                "bare wiederhole block requires a post-test solange or bis condition",
            )]);
        } else {
            return Ok(Statement::Repeat { mode, body, span });
        }
        Ok(Statement::Repeat { mode, body, span })
    }

    fn parse_condition(&mut self) -> Result<ConditionCall, Vec<Diagnostic>> {
        let negate = self.word_is("NICHT");
        if negate {
            self.advance();
        }
        let (name, span) = self.parse_call_name()?;
        let arguments = self.parse_arguments()?;
        Ok(ConditionCall {
            name: canonical(&name),
            arguments,
            negate,
            span,
        })
    }

    fn parse_call_name(&mut self) -> Result<(String, Span), Vec<Diagnostic>> {
        let token = self.take_word("expected an instruction or condition")?;
        let TokenKind::Word(mut name) = token.kind else {
            unreachable!()
        };
        if self.take_if(|kind| matches!(kind, TokenKind::Dot)) {
            if canonical(&name) != "KAROL" {
                return Err(vec![self.diagnostic(
                    token.span,
                    "only the Karol object may qualify a method",
                )]);
            }
            let member = self.take_word("expected a Karol method after '.'")?;
            let TokenKind::Word(member) = member.kind else {
                unreachable!()
            };
            name = member;
        }
        Ok((name, token.span))
    }

    fn parse_arguments(&mut self) -> Result<Vec<Argument>, Vec<Diagnostic>> {
        if !self.take_if(|kind| matches!(kind, TokenKind::LeftParen)) {
            return Ok(Vec::new());
        }
        let mut arguments = Vec::new();
        if self.take_if(|kind| matches!(kind, TokenKind::RightParen)) {
            return Ok(arguments);
        }
        loop {
            if let Some(color) = self.current_word().and_then(|word| Color::from_name(&word)) {
                let token = self.advance();
                arguments.push(Argument::Color(color, token.span));
            } else {
                arguments.push(Argument::Number(self.expression(0)?));
            }
            if self.take_if(|kind| matches!(kind, TokenKind::Comma)) {
                continue;
            }
            self.expect_if(
                |kind| matches!(kind, TokenKind::RightParen),
                "expected ')' after arguments",
            )?;
            return Ok(arguments);
        }
    }

    fn expression(&mut self, minimum_precedence: u8) -> Result<NumericExpression, Vec<Diagnostic>> {
        self.expression_depth += 1;
        if self.expression_depth > MAX_NESTING {
            self.expression_depth -= 1;
            return Err(vec![
                self.error_here("maximum expression nesting depth exceeded"),
            ]);
        }
        let result = self.expression_inner(minimum_precedence);
        self.expression_depth -= 1;
        result
    }

    fn expression_inner(
        &mut self,
        minimum_precedence: u8,
    ) -> Result<NumericExpression, Vec<Diagnostic>> {
        let token = self.advance();
        let mut left = match token.kind {
            TokenKind::Integer(value) => NumericExpression::Literal(value, token.span),
            TokenKind::Word(name) => NumericExpression::Variable(canonical(&name), token.span),
            TokenKind::Minus => {
                NumericExpression::UnaryMinus(Box::new(self.expression(3)?), token.span)
            }
            TokenKind::Plus => self.expression(3)?,
            TokenKind::LeftParen => {
                let expression = self.expression(0)?;
                self.expect_if(
                    |kind| matches!(kind, TokenKind::RightParen),
                    "expected ')' in numeric expression",
                )?;
                expression
            }
            _ => {
                return Err(vec![
                    self.diagnostic(token.span, "expected an integer expression"),
                ]);
            }
        };
        loop {
            let (operator, precedence) = match self.current().kind {
                TokenKind::Plus => (NumericOperator::Add, 1),
                TokenKind::Minus => (NumericOperator::Subtract, 1),
                TokenKind::Multiply => (NumericOperator::Multiply, 2),
                TokenKind::Divide => (NumericOperator::Divide, 2),
                TokenKind::Remainder => (NumericOperator::Remainder, 2),
                TokenKind::Word(ref word) if canonical(word) == "DIV" => {
                    (NumericOperator::Divide, 2)
                }
                TokenKind::Word(ref word) if canonical(word) == "MOD" => {
                    (NumericOperator::Remainder, 2)
                }
                _ => break,
            };
            if precedence < minimum_precedence {
                break;
            }
            let operator_span = self.advance().span;
            let right = self.expression(precedence + 1)?;
            left = NumericExpression::Binary {
                operator,
                left: Box::new(left),
                right: Box::new(right),
                span: operator_span,
            };
        }
        Ok(left)
    }

    fn current(&self) -> &Token {
        &self.tokens[self.cursor]
    }

    fn current_word(&self) -> Option<String> {
        match &self.current().kind {
            TokenKind::Word(word) => Some(canonical(word)),
            _ => None,
        }
    }

    fn token_word<'b>(&self, token: &'b Token) -> Option<&'b str> {
        match &token.kind {
            TokenKind::Word(word) => Some(word),
            _ => None,
        }
    }

    fn word_is(&self, expected: &str) -> bool {
        self.current_word().is_some_and(|word| word == expected)
    }

    fn at_end(&self) -> bool {
        matches!(self.current().kind, TokenKind::End)
    }

    fn advance(&mut self) -> Token {
        let token = self.current().clone();
        if !matches!(token.kind, TokenKind::End) {
            self.cursor += 1;
        }
        token
    }

    fn skip_separators(&mut self) {
        while matches!(self.current().kind, TokenKind::Separator) {
            self.advance();
        }
    }

    fn take_if(&mut self, predicate: impl FnOnce(&TokenKind) -> bool) -> bool {
        if predicate(&self.current().kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect_if(
        &mut self,
        predicate: impl FnOnce(&TokenKind) -> bool,
        message: &str,
    ) -> Result<Token, Vec<Diagnostic>> {
        if predicate(&self.current().kind) {
            Ok(self.advance())
        } else {
            Err(vec![self.error_here(message)])
        }
    }

    fn take_word(&mut self, message: &str) -> Result<Token, Vec<Diagnostic>> {
        if matches!(self.current().kind, TokenKind::Word(_)) {
            Ok(self.advance())
        } else {
            Err(vec![self.error_here(message)])
        }
    }

    fn expect_word(&mut self, expected: &str) -> Result<Token, Vec<Diagnostic>> {
        if self.word_is(expected) {
            Ok(self.advance())
        } else {
            Err(vec![self.error_here(&format!("expected {expected}"))])
        }
    }

    fn error_here(&self, message: &str) -> Diagnostic {
        Diagnostic {
            span: self.current().span.clone(),
            message: message.to_owned(),
        }
    }

    fn diagnostic(&self, span: Span, message: &str) -> Diagnostic {
        Diagnostic {
            span,
            message: message.to_owned(),
        }
    }
}

fn canonical(value: &str) -> String {
    value.trim().to_uppercase()
}

fn valid_identifier(value: &str) -> bool {
    let mut characters = value.chars();
    characters
        .next()
        .is_some_and(|first| first.is_alphabetic() || first == '_')
        && characters.all(|character| character.is_alphanumeric() || character == '_')
}

fn is_reserved_identifier(value: &str) -> bool {
    let name = canonical(value);
    matches!(
        name.as_str(),
        "ANWEISUNG"
            | "METHODE"
            | "BEDINGUNG"
            | "PROGRAMM"
            | "ENDEANWEISUNG"
            | "ENDEMETHODE"
            | "ENDEBEDINGUNG"
            | "ENDEPROGRAMM"
            | "EINFÜGEN"
            | "ENDEEINFÜGEN"
            | "WENN"
            | "DANN"
            | "SONST"
            | "ENDEWENN"
            | "WIEDERHOLE"
            | "ENDEWIEDERHOLE"
            | "MAL"
            | "SOLANGE"
            | "BIS"
            | "IMMER"
            | "NICHT"
            | "WAHR"
            | "FALSCH"
            | "SCHNELL"
            | "LANGSAM"
            | "SCHRITT"
            | "LINKSDREHEN"
            | "RECHTSDREHEN"
            | "HINLEGEN"
            | "AUFHEBEN"
            | "MARKESETZEN"
            | "MARKELÖSCHEN"
            | "WARTEN"
            | "TON"
            | "BEENDEN"
            | "ISTWAND"
            | "NICHTISTWAND"
            | "ISTZIEGEL"
            | "NICHTISTZIEGEL"
            | "ISTMARKE"
            | "NICHTISTMARKE"
            | "ISTSÜDEN"
            | "ISTSUDEN"
            | "NICHTISTSÜDEN"
            | "NICHTISTSUDEN"
            | "ISTNORDEN"
            | "ISTWESTEN"
            | "ISTOSTEN"
            | "ISTVOLL"
            | "NICHTISTVOLL"
            | "ISTLEER"
            | "NICHTISTLEER"
            | "HATZIEGEL"
            | "NICHTHATZIEGEL"
            | "KAROL"
            | "DIV"
            | "MOD"
    ) || Color::from_name(value).is_some()
}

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

/// Parses and executes a source string without external libraries.
pub fn run(source: &str, host: &mut impl Host) -> Result<(), RunError> {
    let program = parse(source).map_err(RunError::Parse)?;
    execute(&program, host)
}

/// Parses and executes a source string, resolving `Einfügen` libraries first.
pub fn run_with_resolver(
    source: &str,
    source_identifier: &str,
    resolver: &mut impl SourceResolver,
    host: &mut impl Host,
) -> Result<(), RunError> {
    let program =
        parse_with_resolver(source, source_identifier, resolver).map_err(RunError::Parse)?;
    execute(&program, host)
}

/// Executes a previously parsed Robot Karol program against a host.
pub fn execute(program: &Program, host: &mut impl Host) -> Result<(), RunError> {
    let mut machine = Machine {
        program,
        host,
        steps: 0,
        call_depth: 0,
        condition_values: Vec::new(),
        halted: false,
    };
    machine
        .execute_block(&program.body, &HashMap::new())
        .map(|_| ())
        .map_err(RunError::Runtime)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Flow {
    Continue,
    Stop,
}

struct Machine<'a, H: Host> {
    program: &'a Program,
    host: &'a mut H,
    steps: u64,
    call_depth: usize,
    condition_values: Vec<bool>,
    halted: bool,
}

impl<H: Host> Machine<'_, H> {
    fn runtime_error(span: &Span, message: impl Into<String>) -> RuntimeError {
        RuntimeError {
            span: span.clone(),
            message: message.into(),
        }
    }

    fn tick(&mut self, span: &Span) -> Result<(), RuntimeError> {
        self.steps = self.steps.saturating_add(1);
        if self.steps > MAX_STEPS {
            Err(Self::runtime_error(
                span,
                "execution exceeded the one-million-step limit",
            ))
        } else {
            Ok(())
        }
    }

    fn execute_block(
        &mut self,
        statements: &[Statement],
        environment: &HashMap<String, i64>,
    ) -> Result<Flow, RuntimeError> {
        for statement in statements {
            if self.execute_statement(statement, environment)? == Flow::Stop {
                return Ok(Flow::Stop);
            }
        }
        Ok(Flow::Continue)
    }

    fn execute_statement(
        &mut self,
        statement: &Statement,
        environment: &HashMap<String, i64>,
    ) -> Result<Flow, RuntimeError> {
        if self.halted {
            return Ok(Flow::Stop);
        }
        let span = match statement {
            Statement::Call { span, .. }
            | Statement::If { span, .. }
            | Statement::Repeat { span, .. }
            | Statement::Speed { span, .. }
            | Statement::Truth { span, .. } => span,
        };
        self.tick(span)?;
        match statement {
            Statement::Call {
                name,
                arguments,
                span,
            } => self.execute_call(name, arguments, span, environment),
            Statement::If {
                condition,
                then_body,
                else_body,
                ..
            } => {
                let condition = self.evaluate_condition(condition, environment)?;
                if self.halted {
                    return Ok(Flow::Stop);
                }
                if condition {
                    self.execute_block(then_body, environment)
                } else {
                    self.execute_block(else_body, environment)
                }
            }
            Statement::Repeat { mode, body, span } => {
                self.execute_repeat(mode, body, span, environment)
            }
            Statement::Speed { fast, .. } => {
                self.host.world_mut().fast = *fast;
                self.host.on_event(WorldEvent::SpeedChanged { fast: *fast });
                Ok(Flow::Continue)
            }
            Statement::Truth { value, span } => {
                let Some(result) = self.condition_values.last_mut() else {
                    return Err(Self::runtime_error(
                        span,
                        "WAHR and FALSCH are only valid inside a Bedingung definition",
                    ));
                };
                *result = *value;
                Ok(Flow::Continue)
            }
        }
    }

    fn execute_repeat(
        &mut self,
        mode: &RepeatMode,
        body: &[Statement],
        span: &Span,
        environment: &HashMap<String, i64>,
    ) -> Result<Flow, RuntimeError> {
        match mode {
            RepeatMode::Counted(expression) => {
                let count = self.evaluate_number(expression, environment)?;
                let count = u64::try_from(count).map_err(|_| {
                    Self::runtime_error(expression.span(), "repeat count cannot be negative")
                })?;
                for _ in 0..count {
                    self.tick(span)?;
                    if self.execute_block(body, environment)? == Flow::Stop {
                        return Ok(Flow::Stop);
                    }
                }
            }
            RepeatMode::While(condition) => loop {
                if !self.evaluate_condition(condition, environment)? {
                    if self.halted {
                        return Ok(Flow::Stop);
                    }
                    break;
                }
                if self.halted {
                    return Ok(Flow::Stop);
                }
                self.tick(span)?;
                if self.execute_block(body, environment)? == Flow::Stop {
                    return Ok(Flow::Stop);
                }
            },
            RepeatMode::PostWhile(condition) => loop {
                self.tick(span)?;
                if self.execute_block(body, environment)? == Flow::Stop {
                    return Ok(Flow::Stop);
                }
                if !self.evaluate_condition(condition, environment)? {
                    if self.halted {
                        return Ok(Flow::Stop);
                    }
                    break;
                }
                if self.halted {
                    return Ok(Flow::Stop);
                }
            },
            RepeatMode::PostUntil(condition) => loop {
                self.tick(span)?;
                if self.execute_block(body, environment)? == Flow::Stop {
                    return Ok(Flow::Stop);
                }
                if self.evaluate_condition(condition, environment)? {
                    break;
                }
                if self.halted {
                    return Ok(Flow::Stop);
                }
            },
            RepeatMode::Forever => loop {
                self.tick(span)?;
                if self.execute_block(body, environment)? == Flow::Stop {
                    return Ok(Flow::Stop);
                }
            },
        }
        Ok(Flow::Continue)
    }

    fn execute_call(
        &mut self,
        name: &str,
        arguments: &[Argument],
        span: &Span,
        environment: &HashMap<String, i64>,
    ) -> Result<Flow, RuntimeError> {
        match name {
            "SCHRITT" => {
                let count = self.optional_count(arguments, 1, environment, span)?;
                for _ in 0..count {
                    self.tick(span)?;
                    let (from, to) = self
                        .host
                        .world_mut()
                        .move_forward()
                        .map_err(|message| Self::runtime_error(span, message))?;
                    self.host.on_event(WorldEvent::Moved { from, to });
                }
            }
            "LINKSDREHEN" | "RECHTSDREHEN" => {
                require_arity(arguments, 0, span)?;
                let direction = if name == "LINKSDREHEN" {
                    self.host.world().direction.left()
                } else {
                    self.host.world().direction.right()
                };
                self.host.world_mut().direction = direction;
                self.host.on_event(WorldEvent::Turned { direction });
            }
            "HINLEGEN" => {
                let (count, color) = match arguments {
                    [] => (1, Color::Red),
                    [Argument::Number(_)] => (
                        self.optional_count(arguments, 1, environment, span)?,
                        Color::Red,
                    ),
                    [Argument::Color(color, color_span)] => {
                        if *color == Color::Black {
                            return Err(Self::runtime_error(
                                color_span,
                                "black is not a valid brick color",
                            ));
                        }
                        (1, *color)
                    }
                    _ => {
                        return Err(Self::runtime_error(
                            span,
                            "Hinlegen expects one count or one color",
                        ));
                    }
                };
                for _ in 0..count {
                    self.tick(span)?;
                    let position = self
                        .host
                        .world_mut()
                        .place_brick(color)
                        .map_err(|message| Self::runtime_error(span, message))?;
                    self.host
                        .on_event(WorldEvent::BrickPlaced { position, color });
                }
            }
            "AUFHEBEN" => {
                let count = self.optional_count(arguments, 1, environment, span)?;
                for _ in 0..count {
                    self.tick(span)?;
                    let (position, color) = self
                        .host
                        .world_mut()
                        .pick_up_brick()
                        .map_err(|message| Self::runtime_error(span, message))?;
                    self.host
                        .on_event(WorldEvent::BrickPickedUp { position, color });
                }
            }
            "MARKESETZEN" => {
                let color = match arguments {
                    [] => Color::Yellow,
                    [Argument::Color(color, _)] => *color,
                    _ => return Err(Self::runtime_error(span, "MarkeSetzen expects one color")),
                };
                let position = self.host.world().robot;
                self.host
                    .world_mut()
                    .marks
                    .insert((position.x, position.y), color);
                self.host.on_event(WorldEvent::MarkSet { position, color });
            }
            "MARKELÖSCHEN" => {
                require_arity(arguments, 0, span)?;
                let position = self.host.world().robot;
                self.host
                    .world_mut()
                    .marks
                    .remove(&(position.x, position.y));
                self.host.on_event(WorldEvent::MarkCleared { position });
            }
            "WARTEN" => {
                let milliseconds = self.optional_count(arguments, 1000, environment, span)?;
                self.host.on_event(WorldEvent::Waited { milliseconds });
            }
            "TON" => {
                require_arity(arguments, 0, span)?;
                self.host.on_event(WorldEvent::Tone);
            }
            "BEENDEN" => {
                require_arity(arguments, 0, span)?;
                self.host.on_event(WorldEvent::ProgramEnded);
                return Ok(Flow::Stop);
            }
            "SCHNELL" | "LANGSAM" => {
                require_arity(arguments, 0, span)?;
                let fast = name == "SCHNELL";
                self.host.world_mut().fast = fast;
                self.host.on_event(WorldEvent::SpeedChanged { fast });
            }
            _ => {
                let flow = self.call_routine(
                    name,
                    arguments,
                    RoutineKind::Instruction,
                    environment,
                    span,
                )?;
                if flow == Flow::Stop {
                    return Ok(Flow::Stop);
                }
            }
        }
        Ok(Flow::Continue)
    }

    fn optional_count(
        &self,
        arguments: &[Argument],
        default: u64,
        environment: &HashMap<String, i64>,
        span: &Span,
    ) -> Result<u64, RuntimeError> {
        match arguments {
            [] => Ok(default),
            [Argument::Number(expression)] => {
                let value = self.evaluate_number(expression, environment)?;
                u64::try_from(value).map_err(|_| {
                    Self::runtime_error(span, "count and duration arguments must be non-negative")
                })
            }
            _ => Err(Self::runtime_error(span, "expected one integer argument")),
        }
    }

    fn evaluate_condition(
        &mut self,
        condition: &ConditionCall,
        environment: &HashMap<String, i64>,
    ) -> Result<bool, RuntimeError> {
        let (name, negate) = split_condition_name(&condition.name, condition.negate);
        let result = match name.as_str() {
            "WAHR" => {
                require_arity(&condition.arguments, 0, &condition.span)?;
                true
            }
            "FALSCH" => {
                require_arity(&condition.arguments, 0, &condition.span)?;
                false
            }
            "ISTWAND" => {
                require_arity(&condition.arguments, 0, &condition.span)?;
                self.host.world().front_is_wall()
            }
            "ISTZIEGEL" => {
                let cell = self.host.world().front_cell();
                match condition.arguments.as_slice() {
                    [] => cell.is_some_and(|(x, y)| self.host.world().brick_count_at(x, y) > 0),
                    [Argument::Number(expression)] => {
                        let expected = self.evaluate_number(expression, environment)?;
                        expected > 0
                            && cell.is_some_and(|(x, y)| {
                                self.host.world().brick_count_at(x, y) == expected as usize
                            })
                    }
                    [Argument::Color(color, _)] => {
                        cell.is_some_and(|(x, y)| self.host.world().bricks_at(x, y).contains(color))
                    }
                    _ => {
                        return Err(Self::runtime_error(
                            &condition.span,
                            "IstZiegel accepts one count or one color",
                        ));
                    }
                }
            }
            "ISTMARKE" => {
                let position = self.host.world().robot;
                match condition.arguments.as_slice() {
                    [] => self.host.world().mark_at(position.x, position.y).is_some(),
                    [Argument::Color(color, _)] => {
                        self.host.world().mark_at(position.x, position.y) == Some(*color)
                    }
                    _ => {
                        return Err(Self::runtime_error(
                            &condition.span,
                            "IstMarke accepts one color",
                        ));
                    }
                }
            }
            "ISTSÜDEN" | "ISTSUDEN" | "ISTNORDEN" | "ISTWESTEN" | "ISTOSTEN" => {
                require_arity(&condition.arguments, 0, &condition.span)?;
                let expected = match name.as_str() {
                    "ISTSÜDEN" | "ISTSUDEN" => Direction::South,
                    "ISTNORDEN" => Direction::North,
                    "ISTWESTEN" => Direction::West,
                    _ => Direction::East,
                };
                self.host.world().direction == expected
            }
            "ISTVOLL" | "ISTLEER" | "HATZIEGEL" => {
                self.check_backpack_monitoring(&condition.span)?;
                match name.as_str() {
                    "ISTVOLL" => {
                        require_arity(&condition.arguments, 0, &condition.span)?;
                        self.host.world().backpack_capacity.is_some_and(|capacity| {
                            self.host
                                .world()
                                .backpack
                                .is_some_and(|count| count >= capacity)
                        })
                    }
                    "ISTLEER" => {
                        require_arity(&condition.arguments, 0, &condition.span)?;
                        self.host.world().backpack == Some(0)
                    }
                    _ => match condition.arguments.as_slice() {
                        [] => self.host.world().backpack.is_none_or(|count| count > 0),
                        [Argument::Number(expression)] => {
                            let count = self.evaluate_number(expression, environment)?;
                            count >= 0 && self.host.world().backpack == Some(count as u64)
                        }
                        _ => {
                            return Err(Self::runtime_error(
                                &condition.span,
                                "HatZiegel accepts one count",
                            ));
                        }
                    },
                }
            }
            _ if name.starts_with("IST") && name.ends_with("ZIEGEL") => {
                return Err(Self::runtime_error(
                    &condition.span,
                    "unknown brick condition",
                ));
            }
            _ => {
                let flow = self.call_routine(
                    &condition.name,
                    &condition.arguments,
                    RoutineKind::Condition,
                    environment,
                    &condition.span,
                )?;
                if flow == Flow::Stop {
                    self.halted = true;
                    return Ok(false);
                }
                self.condition_values.pop().unwrap_or(false)
            }
        };
        Ok(if negate { !result } else { result })
    }

    fn check_backpack_monitoring(&self, span: &Span) -> Result<(), RuntimeError> {
        if self.host.world().backpack_monitoring {
            Ok(())
        } else {
            Err(Self::runtime_error(
                span,
                "backpack conditions require backpack monitoring to be enabled",
            ))
        }
    }

    fn call_routine(
        &mut self,
        name: &str,
        arguments: &[Argument],
        expected_kind: RoutineKind,
        environment: &HashMap<String, i64>,
        span: &Span,
    ) -> Result<Flow, RuntimeError> {
        let key = canonical(name);
        let routine = self.program.routines.get(&key).cloned().ok_or_else(|| {
            Self::runtime_error(span, format!("unknown Robot Karol routine `{name}`"))
        })?;
        if routine.kind != expected_kind {
            return Err(Self::runtime_error(
                span,
                format!(
                    "`{}` is not a {}",
                    routine.name,
                    routine_kind_name(expected_kind)
                ),
            ));
        }
        if arguments.len() != routine.parameters.len() {
            return Err(Self::runtime_error(
                span,
                format!(
                    "`{}` expects {} argument(s), received {}",
                    routine.name,
                    routine.parameters.len(),
                    arguments.len()
                ),
            ));
        }
        if self.call_depth >= MAX_NESTING {
            return Err(Self::runtime_error(
                span,
                "maximum routine call depth exceeded",
            ));
        }
        let mut values = HashMap::new();
        for (parameter, argument) in routine.parameters.iter().zip(arguments) {
            let Argument::Number(expression) = argument else {
                return Err(Self::runtime_error(
                    span,
                    "routine parameters must be integers",
                ));
            };
            values.insert(
                canonical(parameter),
                self.evaluate_number(expression, environment)?,
            );
        }
        let old_speed = self.host.world().fast;
        self.call_depth += 1;
        if expected_kind == RoutineKind::Condition {
            self.condition_values.push(false);
        }
        let flow = self.execute_block(&routine.body, &values);
        let condition_value = if expected_kind == RoutineKind::Condition {
            self.condition_values.pop().unwrap_or(false)
        } else {
            false
        };
        let speed_changed = self.host.world().fast != old_speed;
        self.host.world_mut().fast = old_speed;
        if speed_changed {
            self.host
                .on_event(WorldEvent::SpeedChanged { fast: old_speed });
        }
        self.call_depth -= 1;
        match flow {
            Ok(flow) if expected_kind == RoutineKind::Instruction => Ok(flow),
            Ok(flow) if flow == Flow::Stop => Ok(Flow::Stop),
            Ok(_) => {
                self.condition_values.push(condition_value);
                Ok(Flow::Continue)
            }
            Err(error) => Err(error),
        }
    }

    fn evaluate_number(
        &self,
        expression: &NumericExpression,
        environment: &HashMap<String, i64>,
    ) -> Result<i64, RuntimeError> {
        match expression {
            NumericExpression::Literal(value, _) => Ok(*value),
            NumericExpression::Variable(name, span) => {
                environment.get(name).copied().ok_or_else(|| {
                    Self::runtime_error(span, format!("unknown integer parameter `{name}`"))
                })
            }
            NumericExpression::UnaryMinus(inner, span) => self
                .evaluate_number(inner, environment)?
                .checked_neg()
                .ok_or_else(|| Self::runtime_error(span, "integer negation overflowed")),
            NumericExpression::Binary {
                operator,
                left,
                right,
                span,
            } => {
                let left = self.evaluate_number(left, environment)?;
                let right = self.evaluate_number(right, environment)?;
                let value = match operator {
                    NumericOperator::Add => left.checked_add(right),
                    NumericOperator::Subtract => left.checked_sub(right),
                    NumericOperator::Multiply => left.checked_mul(right),
                    NumericOperator::Divide => left.checked_div(right),
                    NumericOperator::Remainder => left.checked_rem(right),
                };
                value.ok_or_else(|| {
                    Self::runtime_error(span, "integer expression overflowed or divided by zero")
                })
            }
        }
    }
}

fn split_condition_name(name: &str, explicit_negation: bool) -> (String, bool) {
    for prefix in ["NICHTIST", "NICHTHAT"] {
        if let Some(suffix) = name.strip_prefix(prefix) {
            return (format!("{}{}", &prefix[5..], suffix), !explicit_negation);
        }
    }
    (name.to_owned(), explicit_negation)
}

fn routine_kind_name(kind: RoutineKind) -> &'static str {
    match kind {
        RoutineKind::Instruction => "an instruction",
        RoutineKind::Condition => "a condition",
    }
}

fn require_arity(arguments: &[Argument], expected: usize, span: &Span) -> Result<(), RuntimeError> {
    if arguments.len() == expected {
        Ok(())
    } else {
        Err(Machine::<World>::runtime_error(
            span,
            format!(
                "expected {expected} argument(s), received {}",
                arguments.len()
            ),
        ))
    }
}
