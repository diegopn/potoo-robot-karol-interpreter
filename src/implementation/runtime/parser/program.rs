use super::*;
use std::collections::HashSet;

impl<'a> Parser<'a> {
    pub(super) fn parse_module(mut self) -> Result<Module, Vec<Diagnostic>> {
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
        if matches!(first.kind, TokenKind::String(_))
            && self.tokens[self.cursor + 1..terminator_index]
                .iter()
                .any(|token| !matches!(token.kind, TokenKind::Separator))
        {
            return Err(vec![self.diagnostic(
                self.tokens[self.cursor + 1].span.clone(),
                "unexpected content after quoted library path",
            )]);
        }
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
        let mut parameter_names: Option<HashSet<String>> = None;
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
                    if parameters.len() == 16 {
                        parameter_names = Some(parameters.iter().cloned().collect());
                    }
                    let duplicate = match &mut parameter_names {
                        Some(names) => !names.insert(key.clone()),
                        None => parameters.contains(&key),
                    };
                    if duplicate {
                        return Err(vec![
                            self.diagnostic(parameter.span, "duplicate parameter name"),
                        ]);
                    }
                    parameters.push(key);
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
}
