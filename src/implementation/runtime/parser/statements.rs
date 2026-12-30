use super::*;

impl<'a> Parser<'a> {
    pub(super) fn block_until(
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

    pub(super) fn statement(&mut self, depth: usize) -> Result<Statement, Vec<Diagnostic>> {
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
            let arguments = self.parse_arguments()?;
            if !arguments.is_empty() {
                return Err(vec![
                    self.diagnostic(token.span, "speed commands take no arguments"),
                ]);
            }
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
}
