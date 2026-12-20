//! Task-expression recursive-descent parser.

use super::lexer::{Token, TokenKind, tokenize};
use super::types::{BinaryOp, Expr, ExpressionError, UnaryOp};

/// Parses one task-expression source string into an AST.
pub(crate) fn parse(source: &str) -> Result<Expr, ExpressionError> {
    let tokens = tokenize(source)?;
    let mut parser = Parser {
        tokens,
        position: 0,
    };
    let expression = parser.parse_or()?;

    if let Some(token) = parser.peek()
        && !matches!(token.kind, TokenKind::End)
    {
        return Err(ExpressionError::at(
            format!("unexpected token {}", token.describe()),
            token.offset,
        ));
    }

    Ok(expression)
}

/// Token cursor for one expression source.
struct Parser {
    /// Lexed tokens ending with an End sentinel.
    tokens: Vec<Token>,

    /// Index of the next unconsumed token.
    position: usize,
}

impl Parser {
    /// Returns the current token when one remains.
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    /// Returns the current token category.
    fn peek_kind(&self) -> Option<&TokenKind> {
        self.peek().map(|token| &token.kind)
    }

    /// Consumes and returns the current token.
    fn next(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.position).cloned();

        if token.is_some() {
            self.position += 1;
        }

        token
    }

    /// Consumes a token matching a predicate or reports a parse error.
    fn expect(
        &mut self,
        predicate: fn(&TokenKind) -> bool,
        description: &str,
    ) -> Result<Token, ExpressionError> {
        let token = self
            .next()
            .ok_or_else(|| ExpressionError::new(format!("expected {description}")))?;

        if predicate(&token.kind) {
            return Ok(token);
        }

        Err(ExpressionError::at(
            format!("expected {description}, found {}", token.describe()),
            token.offset,
        ))
    }

    /// Parses a left-associative binary level using one operator matcher.
    fn parse_binary_level(
        &mut self,
        operand: fn(&mut Parser) -> Result<Expr, ExpressionError>,
        operator: fn(&TokenKind) -> Option<BinaryOp>,
    ) -> Result<Expr, ExpressionError> {
        let mut expression = operand(self)?;

        while let Some(next_operator) = self.peek_kind().and_then(operator) {
            self.position += 1;

            let right = operand(self)?;

            expression = Expr::Binary {
                operator: next_operator,
                left: Box::new(expression),
                right: Box::new(right),
            };
        }

        Ok(expression)
    }

    /// Parses a logical-or expression.
    fn parse_or(&mut self) -> Result<Expr, ExpressionError> {
        self.parse_binary_level(Self::parse_and, |kind| match kind {
            TokenKind::Or => Some(BinaryOp::Or),
            _ => None,
        })
    }

    /// Parses a logical-and expression.
    fn parse_and(&mut self) -> Result<Expr, ExpressionError> {
        self.parse_binary_level(Self::parse_comparison, |kind| match kind {
            TokenKind::And => Some(BinaryOp::And),
            _ => None,
        })
    }

    /// Parses a comparison expression.
    fn parse_comparison(&mut self) -> Result<Expr, ExpressionError> {
        self.parse_binary_level(Self::parse_additive, comparison_operator)
    }

    /// Parses an additive expression.
    fn parse_additive(&mut self) -> Result<Expr, ExpressionError> {
        self.parse_binary_level(Self::parse_multiplicative, |kind| match kind {
            TokenKind::Add => Some(BinaryOp::Add),
            TokenKind::Sub => Some(BinaryOp::Sub),
            _ => None,
        })
    }

    /// Parses a multiplicative expression.
    fn parse_multiplicative(&mut self) -> Result<Expr, ExpressionError> {
        self.parse_binary_level(Self::parse_unary, |kind| match kind {
            TokenKind::Mul => Some(BinaryOp::Mul),
            TokenKind::Div => Some(BinaryOp::Div),
            _ => None,
        })
    }

    /// Parses a unary operator prefix or delegates to a primary expression.
    fn parse_unary(&mut self) -> Result<Expr, ExpressionError> {
        let operator = match self.peek_kind() {
            Some(TokenKind::Not) => Some(UnaryOp::Not),
            Some(TokenKind::Sub) => Some(UnaryOp::Negate),
            Some(TokenKind::Add) => Some(UnaryOp::Plus),
            _ => None,
        };

        if let Some(operator) = operator {
            self.position += 1;

            let operand = self.parse_unary()?;

            return Ok(Expr::Unary {
                operator,
                operand: Box::new(operand),
            });
        }

        self.parse_primary()
    }

    /// Parses a literal, reference, function call or parenthesized expression.
    fn parse_primary(&mut self) -> Result<Expr, ExpressionError> {
        let Some(token) = self.next() else {
            return Err(ExpressionError::new("unexpected end of expression"));
        };

        match token.kind {
            TokenKind::Int { value } => Ok(Expr::Int { value }),
            TokenKind::Float { value } => Ok(Expr::Float { value }),
            TokenKind::True => Ok(Expr::Bool { value: true }),
            TokenKind::False => Ok(Expr::Bool { value: false }),
            TokenKind::Text { value } => Ok(Expr::Text { value }),
            TokenKind::Ident { name } => self.parse_identifier(name),
            TokenKind::LParen => self.parse_group(),
            _ => Err(ExpressionError::at(
                format!("unexpected token {}", token.describe()),
                token.offset,
            )),
        }
    }

    /// Parses an identifier reference or function call.
    fn parse_identifier(&mut self, name: String) -> Result<Expr, ExpressionError> {
        if !matches!(self.peek_kind(), Some(TokenKind::LParen)) {
            return Ok(Expr::Reference { name });
        }

        self.position += 1;

        let arguments = self.parse_arguments()?;

        self.expect(|kind| matches!(kind, TokenKind::RParen), "')'")?;

        Ok(Expr::Call { name, arguments })
    }

    /// Parses zero or more comma-separated call arguments.
    fn parse_arguments(&mut self) -> Result<Vec<Expr>, ExpressionError> {
        let mut arguments = Vec::new();

        if matches!(self.peek_kind(), Some(TokenKind::RParen)) {
            return Ok(arguments);
        }

        loop {
            arguments.push(self.parse_or()?);

            if !matches!(self.peek_kind(), Some(TokenKind::Comma)) {
                return Ok(arguments);
            }

            self.position += 1;
        }
    }

    /// Parses a parenthesized sub-expression.
    fn parse_group(&mut self) -> Result<Expr, ExpressionError> {
        let expression = self.parse_or()?;

        self.expect(|kind| matches!(kind, TokenKind::RParen), "')'")?;

        Ok(expression)
    }
}

/// Maps comparison tokens to binary operators.
fn comparison_operator(kind: &TokenKind) -> Option<BinaryOp> {
    match kind {
        TokenKind::Eq => Some(BinaryOp::Eq),
        TokenKind::Ne => Some(BinaryOp::Ne),
        TokenKind::Lt => Some(BinaryOp::Lt),
        TokenKind::Le => Some(BinaryOp::Le),
        TokenKind::Gt => Some(BinaryOp::Gt),
        TokenKind::Ge => Some(BinaryOp::Ge),
        _ => None,
    }
}
