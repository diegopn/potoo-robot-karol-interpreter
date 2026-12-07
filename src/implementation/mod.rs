mod diagnostic;
mod runtime;
mod syntax;
mod world;

pub use diagnostic::*;
pub use runtime::{Program, execute, parse, parse_with_resolver, run, run_with_resolver};
pub use world::*;

use syntax::*;

fn canonical(value: &str) -> String {
    value.trim().to_uppercase()
}
