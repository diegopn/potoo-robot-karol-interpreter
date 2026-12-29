use super::*;

impl<H: Host> Machine<'_, H> {
    pub(super) fn call_routine(
        &mut self,
        name: &str,
        arguments: &[Argument],
        expected_kind: RoutineKind,
        environment: &Environment<'_>,
        span: &Span,
    ) -> Result<Flow, RuntimeError> {
        let routine = self.program.routines.get(name).cloned().ok_or_else(|| {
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
        let mut values = HashMap::with_capacity(routine.parameters.len());
        for (parameter, argument) in routine.parameters.iter().zip(arguments) {
            let Argument::Number(expression) = argument else {
                return Err(Self::runtime_error(
                    span,
                    "routine parameters must be integers",
                ));
            };
            values.insert(
                parameter.as_str(),
                self.evaluate_number(expression, environment)?,
            );
        }
        let old_speed = self.host.world().fast;
        self.call_depth += 1;
        let previous_conditions = std::mem::take(&mut self.condition_values);
        if expected_kind == RoutineKind::Condition {
            self.condition_values.push(None);
        }
        let flow = self.execute_block(&routine.body, &values);
        let condition_value = self.condition_values.pop().flatten();
        self.condition_values = previous_conditions;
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
                let value = condition_value.ok_or_else(|| {
                    Self::runtime_error(span, "a Bedingung must produce WAHR or FALSCH")
                })?;
                self.condition_values.push(Some(value));
                Ok(Flow::Continue)
            }
            Err(error) => Err(error),
        }
    }

    pub(super) fn evaluate_number(
        &self,
        expression: &NumericExpression,
        environment: &Environment<'_>,
    ) -> Result<i64, RuntimeError> {
        match expression {
            NumericExpression::Literal(value, _) => Ok(*value),
            NumericExpression::Variable(name, span) => {
                environment.get(name.as_str()).copied().ok_or_else(|| {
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

fn routine_kind_name(kind: RoutineKind) -> &'static str {
    match kind {
        RoutineKind::Instruction => "an instruction",
        RoutineKind::Condition => "a condition",
    }
}
