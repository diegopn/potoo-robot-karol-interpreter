use super::super::{Diagnostic, Span};

#[derive(Clone, Debug)]
pub(in crate::implementation) enum TokenKind {
    Word(String),
    Integer(i64),
    String(String),
    LeftParen,
    RightParen,
    Comma,
    Dot,
    Plus,
    Minus,
    Multiply,
    Divide,
    Remainder,
    Separator,
    Other,
    End,
}

#[derive(Clone, Debug)]
pub(in crate::implementation) struct Token {
    pub(in crate::implementation) kind: TokenKind,
    pub(in crate::implementation) span: Span,
    pub(in crate::implementation) start: usize,
    pub(in crate::implementation) end: usize,
}

pub(in crate::implementation) fn lex(
    source: &str,
    source_name: &str,
) -> Result<Vec<Token>, Vec<Diagnostic>> {
    let source_len = source.len();
    let trailing_spaces = source.len() - source.trim_end_matches(' ').len();
    let scan_source = &source[..source.len() - trailing_spaces];
    let mut tokens = Vec::new();
    let mut diagnostics = Vec::new();
    let mut offset = 0;
    let mut line = 1;
    let mut column = 1;
    let mut chars = scan_source.char_indices().peekable();
    while let Some((start, ch)) = chars.next() {
        if start == 0 && ch == '\u{feff}' {
            offset = ch.len_utf8();
            continue;
        }
        let span = Span {
            source: source_name.to_owned(),
            line,
            column,
        };
        let mut end = start + ch.len_utf8();
        if ch == '\r' {
            if chars.peek().is_some_and(|(_, next)| *next == '\n') {
                let (next_start, next) = chars.next().expect("peeked newline exists");
                end = next_start + next.len_utf8();
            }
            tokens.push(Token {
                kind: TokenKind::Separator,
                span,
                start,
                end,
            });
            line += 1;
            column = 1;
            offset = end;
            continue;
        }
        match ch {
            '\n' => {
                tokens.push(Token {
                    kind: TokenKind::Separator,
                    span,
                    start,
                    end,
                });
                line += 1;
                column = 1;
            }
            ' ' | '\t' | '\u{000b}' | '\u{000c}' => column += 1,
            ';' => {
                tokens.push(Token {
                    kind: TokenKind::Separator,
                    span,
                    start,
                    end,
                });
                column += 1;
            }
            '{' => {
                column += 1;
                let mut closed = false;
                while let Some((index, comment_ch)) = chars.next() {
                    end = index + comment_ch.len_utf8();
                    if comment_ch == '}' {
                        closed = true;
                        break;
                    }
                    if comment_ch == '\r' || comment_ch == '\n' {
                        if comment_ch == '\r' && chars.peek().is_some_and(|(_, next)| *next == '\n')
                        {
                            let (index, next) = chars.next().expect("peeked newline");
                            end = index + next.len_utf8();
                        }
                        line += 1;
                        column = 1;
                    } else {
                        column += 1;
                    }
                }
                if !closed {
                    diagnostics.push(Diagnostic {
                        span,
                        message: "unterminated brace comment".to_owned(),
                    });
                }
                column += 1;
            }
            '"' => {
                column += 1;
                let mut value = String::new();
                let mut closed = false;
                let mut escaped = false;
                for (index, string_ch) in chars.by_ref() {
                    end = index + string_ch.len_utf8();
                    if escaped {
                        value.push(match string_ch {
                            'n' => '\n',
                            'r' => '\r',
                            't' => '\t',
                            other => other,
                        });
                        escaped = false;
                    } else if string_ch == '\\' {
                        escaped = true;
                    } else if string_ch == '"' {
                        closed = true;
                        break;
                    } else if string_ch == '\n' {
                        diagnostics.push(Diagnostic {
                            span: span.clone(),
                            message: "string literals cannot contain a newline".to_owned(),
                        });
                        line += 1;
                        column = 1;
                    } else {
                        value.push(string_ch);
                    }
                    column += 1;
                }
                if !closed {
                    diagnostics.push(Diagnostic {
                        span,
                        message: "unterminated string literal".to_owned(),
                    });
                } else {
                    tokens.push(Token {
                        kind: TokenKind::String(value),
                        span,
                        start,
                        end,
                    });
                }
                column += 1;
            }
            '(' => push_token(
                &mut tokens,
                TokenKind::LeftParen,
                span,
                start,
                end,
                &mut column,
            ),
            ')' => push_token(
                &mut tokens,
                TokenKind::RightParen,
                span,
                start,
                end,
                &mut column,
            ),
            ',' => push_token(&mut tokens, TokenKind::Comma, span, start, end, &mut column),
            '.' => push_token(&mut tokens, TokenKind::Dot, span, start, end, &mut column),
            '+' => push_token(&mut tokens, TokenKind::Plus, span, start, end, &mut column),
            '-' => push_token(&mut tokens, TokenKind::Minus, span, start, end, &mut column),
            '*' => {
                let closing = chars
                    .clone()
                    .take_while(|(_, next)| next.is_alphanumeric() || *next == '_')
                    .map(|(_, next)| next)
                    .collect::<String>()
                    .to_uppercase();
                if matches!(
                    closing.as_str(),
                    "PROGRAMM"
                        | "EINFÜGEN"
                        | "ANWEISUNG"
                        | "METHODE"
                        | "BEDINGUNG"
                        | "WENN"
                        | "WIEDERHOLE"
                ) {
                    let mut word = String::from("*");
                    while let Some((index, next)) = chars.peek().copied() {
                        if next.is_alphanumeric() || next == '_' {
                            chars.next();
                            word.push(next);
                            end = index + next.len_utf8();
                            column += 1;
                        } else {
                            break;
                        }
                    }
                    tokens.push(Token {
                        kind: TokenKind::Word(word),
                        span,
                        start,
                        end,
                    });
                    column += 1;
                } else {
                    push_token(
                        &mut tokens,
                        TokenKind::Multiply,
                        span,
                        start,
                        end,
                        &mut column,
                    );
                }
            }
            '/' => push_token(
                &mut tokens,
                TokenKind::Divide,
                span,
                start,
                end,
                &mut column,
            ),
            '%' => push_token(
                &mut tokens,
                TokenKind::Remainder,
                span,
                start,
                end,
                &mut column,
            ),
            _ if ch.is_alphanumeric() || ch == '_' => {
                let mut word = String::from(ch);
                while let Some((index, next)) = chars.peek().copied() {
                    if next.is_alphanumeric() || next == '_' {
                        chars.next();
                        word.push(next);
                        end = index + next.len_utf8();
                        column += 1;
                    } else {
                        break;
                    }
                }
                if word.chars().all(|character| character.is_ascii_digit()) {
                    match word.parse::<i64>() {
                        Ok(number) => tokens.push(Token {
                            kind: TokenKind::Integer(number),
                            span,
                            start,
                            end,
                        }),
                        Err(_) => diagnostics.push(Diagnostic {
                            span,
                            message: "integer literal is outside the supported range".to_owned(),
                        }),
                    }
                } else {
                    tokens.push(Token {
                        kind: TokenKind::Word(word),
                        span,
                        start,
                        end,
                    });
                }
                column += 1;
            }
            _ => {
                tokens.push(Token {
                    kind: TokenKind::Other,
                    span,
                    start,
                    end,
                });
                column += 1;
            }
        }
        offset = end;
    }
    let _ = offset;
    column += trailing_spaces;
    tokens.push(Token {
        kind: TokenKind::End,
        span: Span {
            source: source_name.to_owned(),
            line,
            column,
        },
        start: source_len,
        end: source_len,
    });
    if diagnostics.is_empty() {
        Ok(tokens)
    } else {
        Err(diagnostics)
    }
}

fn push_token(
    tokens: &mut Vec<Token>,
    kind: TokenKind,
    span: Span,
    start: usize,
    end: usize,
    column: &mut usize,
) {
    tokens.push(Token {
        kind,
        span,
        start,
        end,
    });
    *column += 1;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_and_strings_preserve_columns() {
        let tokens = lex("{x} Unbekannt", "test").unwrap();
        assert_eq!(tokens[0].span.column, 5);
        let tokens = lex("Warten(\"x\") )", "test").unwrap();
        assert_eq!(tokens[4].span.column, 13);
        let tokens = lex("{ä\r\nβ} X", "test").unwrap();
        assert_eq!((tokens[0].span.line, tokens[0].span.column), (2, 4));
    }
}
