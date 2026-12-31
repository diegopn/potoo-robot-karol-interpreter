use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use super::*;

const MAX_NESTING: usize = 256;
const MAX_STEPS: u64 = 1_000_000;

mod engine;
mod parser;

pub use parser::{parse, parse_with_resolver};

#[derive(Clone, Debug)]
struct Routine {
    name: String,
    parameters: Vec<String>,
    kind: RoutineKind,
    body: Vec<Statement>,
    span: Span,
}

enum Environment<'a> {
    Single(Option<(&'a str, i64)>),
    Multiple(HashMap<&'a str, i64>),
}

impl<'a> Environment<'a> {
    fn with_capacity(capacity: usize) -> Self {
        if capacity <= 1 {
            Self::Single(None)
        } else {
            Self::Multiple(HashMap::with_capacity(capacity))
        }
    }

    fn insert(&mut self, name: &'a str, value: i64) {
        match self {
            Self::Single(slot) => *slot = Some((name, value)),
            Self::Multiple(values) => {
                values.insert(name, value);
            }
        }
    }

    fn get(&self, name: &str) -> Option<i64> {
        match self {
            Self::Single(Some((key, value))) if *key == name => Some(*value),
            Self::Single(_) => None,
            Self::Multiple(values) => values.get(name).copied(),
        }
    }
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
        names.sort_by_cached_key(|name| canonical(name));
        names
    }

    pub fn condition_names(&self) -> Vec<String> {
        let mut names = self
            .routines
            .values()
            .filter(|routine| routine.kind == RoutineKind::Condition)
            .map(|routine| routine.name.clone())
            .collect::<Vec<_>>();
        names.sort_by_cached_key(|name| canonical(name));
        names
    }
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
        condition_value: None,
        halted: false,
    };
    let flow = machine
        .execute_block(&program.body, &Environment::with_capacity(0))
        .map_err(RunError::Runtime)?;
    if flow == Flow::Stop {
        machine.host.on_event(WorldEvent::ProgramEnded);
    }
    Ok(())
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
    // The outer option tracks whether a condition is active, the inner its result.
    condition_value: Option<Option<bool>>,
    halted: bool,
}
