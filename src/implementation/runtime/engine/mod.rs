use super::*;

mod commands;
mod conditions;
mod routines;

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

    pub(super) fn execute_block(
        &mut self,
        statements: &[Statement],
        environment: &Environment<'_>,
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
        environment: &Environment<'_>,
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
                *result = Some(*value);
                Ok(Flow::Continue)
            }
        }
    }

    fn execute_repeat(
        &mut self,
        mode: &RepeatMode,
        body: &[Statement],
        span: &Span,
        environment: &Environment<'_>,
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
