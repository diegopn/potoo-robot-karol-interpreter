use super::*;

mod expressions;
mod program;
mod sources;
mod statements;

struct Parser<'a> {
    source: &'a str,
    tokens: Vec<Token>,
    cursor: usize,
    expression_depth: usize,
}

impl<'a> Parser<'a> {
    fn new(source: &'a str, source_name: &str) -> Result<Self, Vec<Diagnostic>> {
        Ok(Self {
            source,
            tokens: lex(source, source_name)?,
            cursor: 0,
            expression_depth: 0,
        })
    }

    fn current(&self) -> &Token {
        &self.tokens[self.cursor]
    }

    fn current_word(&self) -> Option<String> {
        match &self.current().kind {
            TokenKind::Word(word) => Some(canonical(word)),
            _ => None,
        }
    }

    fn token_word<'b>(&self, token: &'b Token) -> Option<&'b str> {
        match &token.kind {
            TokenKind::Word(word) => Some(word),
            _ => None,
        }
    }

    fn word_is(&self, expected: &str) -> bool {
        match &self.current().kind {
            TokenKind::Word(word) if word.is_ascii() => word.trim().eq_ignore_ascii_case(expected),
            TokenKind::Word(word) => canonical(word) == expected,
            _ => false,
        }
    }

    fn at_end(&self) -> bool {
        matches!(self.current().kind, TokenKind::End)
    }

    fn advance(&mut self) -> Token {
        let token = self.current().clone();
        if !matches!(token.kind, TokenKind::End) {
            self.cursor += 1;
        }
        token
    }

    fn skip_separators(&mut self) {
        while matches!(self.current().kind, TokenKind::Separator) {
            self.advance();
        }
    }

    fn take_if(&mut self, predicate: impl FnOnce(&TokenKind) -> bool) -> bool {
        if predicate(&self.current().kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect_if(
        &mut self,
        predicate: impl FnOnce(&TokenKind) -> bool,
        message: &str,
    ) -> Result<Token, Vec<Diagnostic>> {
        if predicate(&self.current().kind) {
            Ok(self.advance())
        } else {
            Err(vec![self.error_here(message)])
        }
    }

    fn take_word(&mut self, message: &str) -> Result<Token, Vec<Diagnostic>> {
        if matches!(self.current().kind, TokenKind::Word(_)) {
            Ok(self.advance())
        } else {
            Err(vec![self.error_here(message)])
        }
    }

    fn expect_word(&mut self, expected: &str) -> Result<Token, Vec<Diagnostic>> {
        if self.word_is(expected) {
            Ok(self.advance())
        } else {
            Err(vec![self.error_here(&format!("expected {expected}"))])
        }
    }

    fn error_here(&self, message: &str) -> Diagnostic {
        Diagnostic {
            span: self.current().span.clone(),
            message: message.to_owned(),
        }
    }

    fn diagnostic(&self, span: Span, message: &str) -> Diagnostic {
        Diagnostic {
            span,
            message: message.to_owned(),
        }
    }
}

fn valid_identifier(value: &str) -> bool {
    let mut characters = value.chars();
    characters
        .next()
        .is_some_and(|first| first.is_alphabetic() || first == '_')
        && characters.all(|character| character.is_alphanumeric() || character == '_')
}

fn is_reserved_identifier(value: &str) -> bool {
    let name = canonical(value);
    matches!(
        name.as_str(),
        "ANWEISUNG"
            | "METHODE"
            | "BEDINGUNG"
            | "PROGRAMM"
            | "ENDEANWEISUNG"
            | "ENDEMETHODE"
            | "ENDEBEDINGUNG"
            | "ENDEPROGRAMM"
            | "EINFÜGEN"
            | "ENDEEINFÜGEN"
            | "WENN"
            | "DANN"
            | "SONST"
            | "ENDEWENN"
            | "WIEDERHOLE"
            | "ENDEWIEDERHOLE"
            | "MAL"
            | "SOLANGE"
            | "BIS"
            | "IMMER"
            | "NICHT"
            | "WAHR"
            | "FALSCH"
            | "SCHNELL"
            | "LANGSAM"
            | "SCHRITT"
            | "LINKSDREHEN"
            | "RECHTSDREHEN"
            | "HINLEGEN"
            | "AUFHEBEN"
            | "MARKESETZEN"
            | "MARKELÖSCHEN"
            | "WARTEN"
            | "TON"
            | "BEENDEN"
            | "ISTWAND"
            | "NICHTISTWAND"
            | "ISTZIEGEL"
            | "NICHTISTZIEGEL"
            | "ISTMARKE"
            | "NICHTISTMARKE"
            | "ISTSÜDEN"
            | "ISTSUDEN"
            | "NICHTISTSÜDEN"
            | "NICHTISTSUDEN"
            | "ISTNORDEN"
            | "ISTWESTEN"
            | "ISTOSTEN"
            | "ISTVOLL"
            | "NICHTISTVOLL"
            | "ISTLEER"
            | "NICHTISTLEER"
            | "HATZIEGEL"
            | "NICHTHATZIEGEL"
            | "KAROL"
            | "DIV"
            | "MOD"
    ) || Color::from_name(value).is_some()
}

pub use sources::{parse, parse_with_resolver};
