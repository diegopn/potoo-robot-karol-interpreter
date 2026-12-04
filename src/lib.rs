#![forbid(unsafe_code)]

mod implementation {
    use std::{
        collections::{HashMap, HashSet},
        fmt,
        path::Path,
        sync::Arc,
    };

    include!("implementation/world.rs");
    include!("implementation/syntax/lexer.rs");
    include!("implementation/syntax/parser.rs");
    include!("implementation/runtime.rs");
}

pub use implementation::*;
