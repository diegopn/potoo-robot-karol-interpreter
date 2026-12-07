use super::*;

impl<H: Host> Machine<'_, H> {
    pub(super) fn execute_call(
        &mut self,
        name: &str,
        arguments: &[Argument],
        span: &Span,
        environment: &Environment<'_>,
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
        environment: &Environment<'_>,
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
}
