use super::*;

impl<'a> Parser<'a> {
    pub(super) fn expression(
        &mut self,
        minimum_precedence: u8,
    ) -> Result<NumericExpression, Vec<Diagnostic>> {
        self.expression_with_height(minimum_precedence)
            .map(|(expression, _)| expression)
    }

    fn expression_with_height(
        &mut self,
        minimum_precedence: u8,
    ) -> Result<(NumericExpression, usize), Vec<Diagnostic>> {
        self.expression_depth += 1;
        if self.expression_depth > MAX_NESTING {
            self.expression_depth -= 1;
            return Err(vec![
                self.error_here("maximum expression nesting depth exceeded"),
            ]);
        }
        let result = self.expression_inner(minimum_precedence);
        self.expression_depth -= 1;
        result
    }

    fn expression_inner(
        &mut self,
        minimum_precedence: u8,
    ) -> Result<(NumericExpression, usize), Vec<Diagnostic>> {
        let token = self.advance();
        let (mut left, mut height) = match token.kind {
            TokenKind::Integer(value) => (NumericExpression::Literal(value, token.span), 1),
            TokenKind::Word(name) => (NumericExpression::Variable(canonical(&name), token.span), 1),
            TokenKind::Minus => {
                let (inner, height) = self.expression_with_height(3)?;
                (
                    NumericExpression::UnaryMinus(Box::new(inner), token.span),
                    height + 1,
                )
            }
            TokenKind::Plus => self.expression_with_height(3)?,
            TokenKind::LeftParen => {
                let expression = self.expression_with_height(0)?;
                self.expect_if(
                    |kind| matches!(kind, TokenKind::RightParen),
                    "expected ')' in numeric expression",
                )?;
                expression
            }
            _ => {
                return Err(vec![
                    self.diagnostic(token.span, "expected an integer expression"),
                ]);
            }
        };
        loop {
            let (operator, precedence) = match self.current().kind {
                TokenKind::Plus => (NumericOperator::Add, 1),
                TokenKind::Minus => (NumericOperator::Subtract, 1),
                TokenKind::Multiply => (NumericOperator::Multiply, 2),
                TokenKind::Divide => (NumericOperator::Divide, 2),
                TokenKind::Remainder => (NumericOperator::Remainder, 2),
                TokenKind::Word(ref word) if canonical(word) == "DIV" => {
                    (NumericOperator::Divide, 2)
                }
                TokenKind::Word(ref word) if canonical(word) == "MOD" => {
                    (NumericOperator::Remainder, 2)
                }
                _ => break,
            };
            if precedence < minimum_precedence {
                break;
            }
            let operator_span = self.advance().span;
            if matches!(self.current().kind, TokenKind::Plus | TokenKind::Minus) {
                return Err(vec![self.diagnostic(
                    self.current().span.clone(),
                    "parenthesize a signed operand after a binary operator, for example 3 + (-2)",
                )]);
            }
            let (right, right_height) = self.expression_with_height(precedence + 1)?;
            height = height.max(right_height) + 1;
            if height > MAX_NESTING {
                return Err(vec![self.diagnostic(
                    operator_span,
                    "maximum expression nesting depth exceeded",
                )]);
            }
            left = NumericExpression::Binary {
                operator,
                left: Box::new(left),
                right: Box::new(right),
                span: operator_span,
            };
        }
        Ok((left, height))
    }
}
