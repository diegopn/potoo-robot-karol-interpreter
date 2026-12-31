use super::*;

impl<H: Host> Machine<'_, H> {
    pub(super) fn evaluate_condition(
        &mut self,
        condition: &ConditionCall,
        environment: &Environment<'_>,
    ) -> Result<bool, RuntimeError> {
        let (name, negate) = split_condition_name(&condition.name, condition.negate);
        // A user-defined routine can have a name that begins with NICHT.
        let (name, negate) = if name.len() != condition.name.len()
            && self.program.routines.contains_key(&condition.name)
        {
            (condition.name.as_str(), condition.negate)
        } else {
            (name, negate)
        };
        let result = match name {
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
                    [Argument::Color(Color::Black, span)] => {
                        return Err(Self::runtime_error(
                            span,
                            "black is not a valid brick color",
                        ));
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
                let expected = match name {
                    "ISTSÜDEN" | "ISTSUDEN" => Direction::South,
                    "ISTNORDEN" => Direction::North,
                    "ISTWESTEN" => Direction::West,
                    _ => Direction::East,
                };
                self.host.world().direction == expected
            }
            "ISTVOLL" | "ISTLEER" | "HATZIEGEL" => {
                self.check_backpack_monitoring(&condition.span)?;
                match name {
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
            _ => {
                let (flow, value) = self.call_routine(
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
                value.unwrap_or(false)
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
}

fn split_condition_name(name: &str, explicit_negation: bool) -> (&str, bool) {
    if name.starts_with("NICHTIST") || name.starts_with("NICHTHAT") {
        return (&name[5..], !explicit_negation);
    }
    (name, explicit_negation)
}
