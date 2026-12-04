#[derive(Clone, Debug)]
enum NumericExpression {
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
enum NumericOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
}

impl NumericExpression {
    fn span(&self) -> &Span {
        match self {
            Self::Literal(_, span)
            | Self::Variable(_, span)
            | Self::UnaryMinus(_, span)
            | Self::Binary { span, .. } => span,
        }
    }
}

#[derive(Clone, Debug)]
enum Argument {
    Number(NumericExpression),
    Color(Color, Span),
}

#[derive(Clone, Debug)]
struct ConditionCall {
    name: String,
    arguments: Vec<Argument>,
    negate: bool,
    span: Span,
}

#[derive(Clone, Debug)]
enum Statement {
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
enum RepeatMode {
    Counted(NumericExpression),
    While(ConditionCall),
    PostWhile(ConditionCall),
    PostUntil(ConditionCall),
    Forever,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RoutineKind {
    Instruction,
    Condition,
}
