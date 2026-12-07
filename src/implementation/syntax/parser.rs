use super::super::{Color, Span};

#[derive(Clone, Debug)]
pub(in crate::implementation) enum NumericExpression {
    Literal(i64, Span),
    Variable(String, Span),
    UnaryMinus(Box<NumericExpression>, Span),
    Binary {
        operator: NumericOperator,
        left: Box<NumericExpression>,
        right: Box<NumericExpression>,
        span: Span,
    },
}

#[derive(Clone, Copy, Debug)]
pub(in crate::implementation) enum NumericOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
}

impl NumericExpression {
    pub(in crate::implementation) fn span(&self) -> &Span {
        match self {
            Self::Literal(_, span)
            | Self::Variable(_, span)
            | Self::UnaryMinus(_, span)
            | Self::Binary { span, .. } => span,
        }
    }
}

#[derive(Clone, Debug)]
pub(in crate::implementation) enum Argument {
    Number(NumericExpression),
    Color(Color, Span),
}

#[derive(Clone, Debug)]
pub(in crate::implementation) struct ConditionCall {
    pub(in crate::implementation) name: String,
    pub(in crate::implementation) arguments: Vec<Argument>,
    pub(in crate::implementation) negate: bool,
    pub(in crate::implementation) span: Span,
}

#[derive(Clone, Debug)]
pub(in crate::implementation) enum Statement {
    Call {
        name: String,
        arguments: Vec<Argument>,
        span: Span,
    },
    If {
        condition: ConditionCall,
        then_body: Vec<Statement>,
        else_body: Vec<Statement>,
        span: Span,
    },
    Repeat {
        mode: RepeatMode,
        body: Vec<Statement>,
        span: Span,
    },
    Speed {
        fast: bool,
        span: Span,
    },
    Truth {
        value: bool,
        span: Span,
    },
}

#[derive(Clone, Debug)]
pub(in crate::implementation) enum RepeatMode {
    Counted(NumericExpression),
    While(ConditionCall),
    PostWhile(ConditionCall),
    PostUntil(ConditionCall),
    Forever,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::implementation) enum RoutineKind {
    Instruction,
    Condition,
}
