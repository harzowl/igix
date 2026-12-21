//! Task-expression lexer.

use super::types::ExpressionError;

/// One expression token category.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TokenKind {
    /// Integer literal value.
    Int {
        /// Parsed integer payload.
        value: i64,
    },

    /// Float literal value.
    Float {
        /// Parsed float payload.
        value: f64,
    },

    /// Identifier or dotted reference name.
    Ident {
        /// Identifier or reference text.
        name: String,
    },

    /// Quoted string literal value.
    Text {
        /// Decoded literal text.
        value: String,
    },

    /// `TRUE` literal.
    True,

    /// `FALSE` literal.
    False,

    /// Opening parenthesis.
    LParen,

    /// Closing parenthesis.
    RParen,

    /// Argument separator.
    Comma,

    /// Logical or operator.
    Or,

    /// Logical and operator.
    And,

    /// Bitwise or operator.
    BitwiseOr,

    /// Bitwise xor operator.
    BitwiseXor,

    /// Bitwise and operator.
    BitwiseAnd,

    /// Left shift operator.
    Shl,

    /// Right shift operator.
    Shr,

    /// Bitwise complement operator.
    BitwiseNot,

    /// Assignment operator.
    Assign,

    /// Ternary condition separator.
    Question,

    /// Ternary branch separator.
    Colon,

    /// Equality operator.
    Eq,

    /// Inequality operator.
    Ne,

    /// Less-than operator.
    Lt,

    /// Less-than-or-equal operator.
    Le,

    /// Greater-than operator.
    Gt,

    /// Greater-than-or-equal operator.
    Ge,

    /// Addition operator.
    Add,

    /// Subtraction operator.
    Sub,

    /// Multiplication operator.
    Mul,

    /// Division operator.
    Div,

    /// Logical negation operator.
    Not,

    /// End-of-input sentinel.
    End,
}

/// One token and its source offset.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Token {
    /// Token category and payload.
    pub(crate) kind: TokenKind,

    /// Character offset of the token start.
    pub(crate) offset: usize,
}

impl Token {
    /// Formats this token for parser diagnostics.
    pub(crate) fn describe(&self) -> String {
        match &self.kind {
            TokenKind::Int { value } => value.to_string(),
            TokenKind::Float { value } => value.to_string(),
            TokenKind::Ident { name } => name.clone(),
            TokenKind::Text { value } => format!("\"{value}\""),
            TokenKind::True => "TRUE".to_owned(),
            TokenKind::False => "FALSE".to_owned(),
            TokenKind::LParen => "(".to_owned(),
            TokenKind::RParen => ")".to_owned(),
            TokenKind::Comma => ",".to_owned(),
            TokenKind::Or => "||".to_owned(),
            TokenKind::And => "&&".to_owned(),
            TokenKind::BitwiseOr => "|".to_owned(),
            TokenKind::BitwiseXor => "^".to_owned(),
            TokenKind::BitwiseAnd => "&".to_owned(),
            TokenKind::Shl => "<<".to_owned(),
            TokenKind::Shr => ">>".to_owned(),
            TokenKind::BitwiseNot => "~".to_owned(),
            TokenKind::Assign => "=".to_owned(),
            TokenKind::Question => "?".to_owned(),
            TokenKind::Colon => ":".to_owned(),
            TokenKind::Eq => "==".to_owned(),
            TokenKind::Ne => "!=".to_owned(),
            TokenKind::Lt => "<".to_owned(),
            TokenKind::Le => "<=".to_owned(),
            TokenKind::Gt => ">".to_owned(),
            TokenKind::Ge => ">=".to_owned(),
            TokenKind::Add => "+".to_owned(),
            TokenKind::Sub => "-".to_owned(),
            TokenKind::Mul => "*".to_owned(),
            TokenKind::Div => "/".to_owned(),
            TokenKind::Not => "!".to_owned(),
            TokenKind::End => "end of expression".to_owned(),
        }
    }
}

impl Token {
    /// Tokenizes one task-expression source string.
    pub(crate) fn tokenize(source: &str) -> Result<Vec<Self>, ExpressionError> {
        let bytes = source.as_bytes();
        let mut tokens = Vec::new();
        let mut index = 0;

        while index < bytes.len() {
            let byte = bytes[index];

            if byte.is_ascii_whitespace() {
                index += 1;

                continue;
            }

            let offset = index;

            let Some(kind) = next_kind(source, bytes, &mut index, offset)? else {
                break;
            };

            tokens.push(Token { kind, offset });
        }

        tokens.push(Token {
            kind: TokenKind::End,
            offset: source.len(),
        });

        Ok(tokens)
    }
}

/// Decodes the next token at the current byte offset.
fn next_kind(
    source: &str,
    bytes: &[u8],
    index: &mut usize,
    offset: usize,
) -> Result<Option<TokenKind>, ExpressionError> {
    let byte = bytes[*index];

    if byte.is_ascii_digit() {
        return number_kind(source, bytes, index, offset).map(Some);
    }

    if is_ident_start(byte) {
        return ident_kind(source, bytes, index).map(Some);
    }

    if byte == b'"' {
        return quoted_text(source, bytes, index, offset).map(Some);
    }

    operator_kind(bytes, index, offset)
}

/// Reports whether a byte can start an identifier.
fn is_ident_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

/// Reports whether a byte can continue an identifier or dotted reference.
fn is_ident_continue(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'.'
}

/// Decodes an integer or float literal.
fn number_kind(
    source: &str,
    bytes: &[u8],
    index: &mut usize,
    offset: usize,
) -> Result<TokenKind, ExpressionError> {
    let start = *index;

    while *index < bytes.len() && bytes[*index].is_ascii_digit() {
        *index += 1;
    }

    if bytes.get(*index) != Some(&b'.') {
        let value = source[start..*index]
            .parse::<i64>()
            .map_err(|_| ExpressionError::at("invalid integer literal", offset))?;

        return Ok(TokenKind::Int { value });
    }

    *index += 1;

    while *index < bytes.len() && bytes[*index].is_ascii_digit() {
        *index += 1;
    }

    let value = source[start..*index]
        .parse::<f64>()
        .map_err(|_| ExpressionError::at("invalid float literal", offset))?;

    Ok(TokenKind::Float { value })
}

/// Decodes an identifier, dotted reference or boolean keyword.
fn ident_kind(source: &str, bytes: &[u8], index: &mut usize) -> Result<TokenKind, ExpressionError> {
    let start = *index;

    while *index < bytes.len() && is_ident_continue(bytes[*index]) {
        *index += 1;
    }

    let name = &source[start..*index];

    if name.eq_ignore_ascii_case("TRUE") {
        return Ok(TokenKind::True);
    }

    if name.eq_ignore_ascii_case("FALSE") {
        return Ok(TokenKind::False);
    }

    Ok(TokenKind::Ident {
        name: name.to_owned(),
    })
}

/// Decodes a quoted string literal.
fn quoted_text(
    source: &str,
    bytes: &[u8],
    index: &mut usize,
    offset: usize,
) -> Result<TokenKind, ExpressionError> {
    *index += 1;

    let start = *index;

    while *index < bytes.len() && bytes[*index] != b'"' {
        *index += 1;
    }

    if *index >= bytes.len() {
        return Err(ExpressionError::at("unterminated string", offset));
    }

    let value = source[start..*index].to_owned();

    *index += 1;

    Ok(TokenKind::Text { value })
}

/// Decodes punctuation and multi-character operators.
fn operator_kind(
    bytes: &[u8],
    index: &mut usize,
    _offset: usize,
) -> Result<Option<TokenKind>, ExpressionError> {
    let byte = bytes[*index];
    let next = bytes.get(*index + 1).copied();
    let kind = match byte {
        b'(' => single(index, TokenKind::LParen)?,
        b')' => single(index, TokenKind::RParen)?,
        b',' => single(index, TokenKind::Comma)?,
        b'+' => single(index, TokenKind::Add)?,
        b'-' => single(index, TokenKind::Sub)?,
        b'*' => single(index, TokenKind::Mul)?,
        b'/' => single(index, TokenKind::Div)?,
        b'!' if next == Some(b'=') => double(index, TokenKind::Ne)?,
        b'!' => single(index, TokenKind::Not)?,
        b'=' if next == Some(b'=') => double(index, TokenKind::Eq)?,
        b'=' => single(index, TokenKind::Assign)?,
        b'<' if next == Some(b'<') => double(index, TokenKind::Shl)?,
        b'<' if next == Some(b'=') => double(index, TokenKind::Le)?,
        b'<' => single(index, TokenKind::Lt)?,
        b'>' if next == Some(b'>') => double(index, TokenKind::Shr)?,
        b'>' if next == Some(b'=') => double(index, TokenKind::Ge)?,
        b'>' => single(index, TokenKind::Gt)?,
        b'&' if next == Some(b'&') => double(index, TokenKind::And)?,
        b'&' => single(index, TokenKind::BitwiseAnd)?,
        b'|' if next == Some(b'|') => double(index, TokenKind::Or)?,
        b'|' => single(index, TokenKind::BitwiseOr)?,
        b'^' => single(index, TokenKind::BitwiseXor)?,
        b'~' => single(index, TokenKind::BitwiseNot)?,
        b'?' => single(index, TokenKind::Question)?,
        b':' => single(index, TokenKind::Colon)?,
        _ => return Ok(None),
    };

    Ok(Some(kind))
}

/// Advances one byte and returns a single-character token.
fn single(index: &mut usize, kind: TokenKind) -> Result<TokenKind, ExpressionError> {
    *index += 1;

    Ok(kind)
}

/// Advances two bytes and returns a two-character token.
fn double(index: &mut usize, kind: TokenKind) -> Result<TokenKind, ExpressionError> {
    *index += 2;

    Ok(kind)
}
