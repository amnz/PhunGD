use crate::error::{Span, TranspileError};
use crate::token::{InterpTokenPart, Token, TokenKind};

pub struct Lexer<'a> {
    src: &'a [u8],
    pos: usize,
    line: usize,
    col: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(input: &'a str) -> Self {
        Self {
            src: input.as_bytes(),
            pos: 0,
            line: 1,
            col: 1,
        }
    }

    pub fn tokenize(mut self) -> Result<Vec<Token>, TranspileError> {
        let mut tokens = Vec::new();
        loop {
            self.skip_whitespace_and_comments(&mut tokens)?;
            let span = self.span();
            let Some(b) = self.peek() else {
                tokens.push(Token {
                    kind: TokenKind::Eof,
                    span,
                });
                break;
            };

            // <?php
            if b == b'<' && self.starts_with(b"<?php") {
                self.advance_n(5);
                tokens.push(Token {
                    kind: TokenKind::OpenTag,
                    span,
                });
                continue;
            }
            // ?>
            if b == b'?' && self.starts_with(b"?>") {
                self.advance_n(2);
                tokens.push(Token {
                    kind: TokenKind::CloseTag,
                    span,
                });
                continue;
            }
            // #[
            if b == b'#' && self.starts_with(b"#[") {
                self.advance_n(2);
                tokens.push(Token {
                    kind: TokenKind::AttrStart,
                    span,
                });
                continue;
            }

            // Variable $name
            if b == b'$' {
                self.advance();
                if self.peek() == Some(b'$') {
                    return Err(TranspileError::unsupported(
                        "Variable variables ($$var) are not supported in PhunGD",
                        span,
                    ));
                }
                let name = self.read_ident_str();
                if name.is_empty() {
                    return Err(TranspileError::lex("Expected variable name after '$'", span));
                }
                tokens.push(Token {
                    kind: TokenKind::Var(name),
                    span,
                });
                continue;
            }

            // String literals
            if b == b'\'' {
                let s = self.read_single_quoted_string(span)?;
                tokens.push(Token {
                    kind: TokenKind::Str(s),
                    span,
                });
                continue;
            }
            if b == b'"' {
                let kind = self.read_double_quoted_string(span)?;
                tokens.push(Token { kind, span });
                continue;
            }

            // Numbers
            if b.is_ascii_digit() {
                let tok = self.read_number(span)?;
                tokens.push(tok);
                continue;
            }

            // Identifiers & Keywords
            if is_ident_start(b) {
                let ident = self.read_ident_str();
                let kind = keyword_or_ident(ident);
                tokens.push(Token { kind, span });
                continue;
            }

            // Multi-char and single-char operators
            let kind = self.read_operator(span)?;
            tokens.push(Token { kind, span });
        }
        Ok(tokens)
    }

    fn span(&self) -> Span {
        Span::new(self.line, self.col, self.pos)
    }

    fn peek(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<u8> {
        self.src.get(self.pos + offset).copied()
    }

    fn starts_with(&self, prefix: &[u8]) -> bool {
        self.src[self.pos..].starts_with(prefix)
    }

    fn advance(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.pos += 1;
        if b == b'\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(b)
    }

    fn advance_n(&mut self, n: usize) {
        for _ in 0..n {
            self.advance();
        }
    }

    fn skip_whitespace_and_comments(&mut self, tokens: &mut Vec<Token>) -> Result<(), TranspileError> {
        loop {
            while let Some(b) = self.peek() {
                if b.is_ascii_whitespace() {
                    self.advance();
                } else {
                    break;
                }
            }

            // Line comment //
            if self.starts_with(b"//") {
                while let Some(b) = self.peek() {
                    self.advance();
                    if b == b'\n' {
                        break;
                    }
                }
                continue;
            }

            // Shell-style comment # (but NOT #[ which is an attribute!)
            if self.peek() == Some(b'#') && self.peek_at(1) != Some(b'[') {
                while let Some(b) = self.peek() {
                    self.advance();
                    if b == b'\n' {
                        break;
                    }
                }
                continue;
            }

            // Block comment /* ... */ or Doc comment /** ... */
            if self.starts_with(b"/*") {
                let span = self.span();
                let is_doc = self.starts_with(b"/**") && !self.starts_with(b"/**/");
                self.advance_n(if is_doc { 3 } else { 2 });
                let start = self.pos;
                let mut closed = false;
                while self.pos < self.src.len() {
                    if self.starts_with(b"*/") {
                        let content = std::str::from_utf8(&self.src[start..self.pos])
                            .unwrap_or("")
                            .to_string();
                        self.advance_n(2);
                        if is_doc {
                            tokens.push(Token {
                                kind: TokenKind::DocComment(content),
                                span,
                            });
                        }
                        closed = true;
                        break;
                    }
                    self.advance();
                }
                if !closed {
                    return Err(TranspileError::lex("Unterminated block comment", span));
                }
                continue;
            }

            break;
        }
        Ok(())
    }

    fn read_ident_str(&mut self) -> String {
        let start = self.pos;
        while let Some(b) = self.peek() {
            if is_ident_continue(b) {
                self.advance();
            } else {
                break;
            }
        }
        std::str::from_utf8(&self.src[start..self.pos])
            .unwrap_or("")
            .to_string()
    }

    fn read_single_quoted_string(&mut self, start_span: Span) -> Result<String, TranspileError> {
        self.advance(); // opening '
        let mut out = String::new();
        while let Some(b) = self.advance() {
            if b == b'\'' {
                return Ok(out);
            }
            if b == b'\\' {
                match self.peek() {
                    Some(b'\'') => {
                        self.advance();
                        out.push('\'');
                    }
                    Some(b'\\') => {
                        self.advance();
                        out.push('\\');
                    }
                    _ => out.push('\\'),
                }
            } else if b < 0x80 {
                out.push(b as char);
            } else {
                let char_start = self.pos - 1;
                let mut len = 1;
                while let Some(nb) = self.peek() {
                    if (nb & 0xC0) == 0x80 {
                        self.advance();
                        len += 1;
                    } else {
                        break;
                    }
                }
                let s = std::str::from_utf8(&self.src[char_start..char_start + len])
                    .map_err(|_| TranspileError::lex("Invalid UTF-8 in string literal", start_span))?;
                out.push_str(s);
            }
        }
        Err(TranspileError::lex("Unterminated single-quoted string", start_span))
    }

    fn read_double_quoted_string(&mut self, start_span: Span) -> Result<TokenKind, TranspileError> {
        self.advance(); // opening "
        let mut parts: Vec<InterpTokenPart> = Vec::new();
        let mut lit = String::new();
        let mut has_expr = false;

        while let Some(b) = self.peek() {
            if b == b'"' {
                self.advance();
                if !has_expr {
                    return Ok(TokenKind::Str(lit));
                }
                if !lit.is_empty() {
                    parts.push(InterpTokenPart::Lit(lit));
                }
                return Ok(TokenKind::InterpStr(parts));
            }

            if b == b'\\' {
                self.advance();
                let Some(esc) = self.advance() else {
                    return Err(TranspileError::lex("Unterminated escape sequence", start_span));
                };
                match esc {
                    b'n' => lit.push('\n'),
                    b'r' => lit.push('\r'),
                    b't' => lit.push('\t'),
                    b'\\' => lit.push('\\'),
                    b'"' => lit.push('"'),
                    b'$' => lit.push('$'),
                    b'{' => lit.push('{'),
                    b'0' => lit.push('\0'),
                    other => {
                        lit.push('\\');
                        lit.push(other as char);
                    }
                }
                continue;
            }

            // Complex interpolation: `{$expr}`
            if b == b'{' && self.peek_at(1) == Some(b'$') {
                if !lit.is_empty() {
                    parts.push(InterpTokenPart::Lit(std::mem::take(&mut lit)));
                }
                self.advance(); // {
                let expr_start = self.pos;
                let mut depth = 1usize;
                let mut in_sq = false;
                let mut in_dq = false;
                while let Some(ch) = self.peek() {
                    if in_sq {
                        self.advance();
                        if ch == b'\\' {
                            self.advance();
                        } else if ch == b'\'' {
                            in_sq = false;
                        }
                        continue;
                    }
                    if in_dq {
                        self.advance();
                        if ch == b'\\' {
                            self.advance();
                        } else if ch == b'"' {
                            in_dq = false;
                        }
                        continue;
                    }
                    match ch {
                        b'\'' => {
                            in_sq = true;
                            self.advance();
                        }
                        b'"' => {
                            in_dq = true;
                            self.advance();
                        }
                        b'{' => {
                            depth += 1;
                            self.advance();
                        }
                        b'}' => {
                            depth -= 1;
                            if depth == 0 {
                                let expr_src =
                                    std::str::from_utf8(&self.src[expr_start..self.pos])
                                        .unwrap_or("")
                                        .to_string();
                                self.advance(); // closing }
                                parts.push(InterpTokenPart::Expr(expr_src));
                                has_expr = true;
                                break;
                            }
                            self.advance();
                        }
                        _ => {
                            self.advance();
                        }
                    }
                }
                if depth != 0 {
                    return Err(TranspileError::lex(
                        "Unterminated `{$...}` string interpolation",
                        start_span,
                    ));
                }
                continue;
            }

            // Simple interpolation: `$var` or `$var->prop`
            if b == b'$' && self.peek_at(1).is_some_and(is_ident_start) {
                if !lit.is_empty() {
                    parts.push(InterpTokenPart::Lit(std::mem::take(&mut lit)));
                }
                let expr_start = self.pos;
                self.advance(); // $
                let _ = self.read_ident_str();
                if self.starts_with(b"->") && self.peek_at(2).is_some_and(is_ident_start) {
                    self.advance_n(2);
                    let _ = self.read_ident_str();
                }
                let expr_src = std::str::from_utf8(&self.src[expr_start..self.pos])
                    .unwrap_or("")
                    .to_string();
                parts.push(InterpTokenPart::Expr(expr_src));
                has_expr = true;
                continue;
            }

            // Regular character (with UTF-8 multi-byte support)
            let b = self.advance().unwrap();
            if b < 0x80 {
                lit.push(b as char);
            } else {
                let char_start = self.pos - 1;
                let mut len = 1;
                while let Some(nb) = self.peek() {
                    if (nb & 0xC0) == 0x80 {
                        self.advance();
                        len += 1;
                    } else {
                        break;
                    }
                }
                let s = std::str::from_utf8(&self.src[char_start..char_start + len])
                    .map_err(|_| TranspileError::lex("Invalid UTF-8 in string literal", start_span))?;
                lit.push_str(s);
            }
        }
        Err(TranspileError::lex("Unterminated double-quoted string", start_span))
    }

    fn read_number(&mut self, start_span: Span) -> Result<Token, TranspileError> {
        let start = self.pos;
        if self.starts_with(b"0x") || self.starts_with(b"0X") {
            self.advance_n(2);
            while let Some(b) = self.peek() {
                if b.is_ascii_hexdigit() || b == b'_' {
                    self.advance();
                } else {
                    break;
                }
            }
            let text = std::str::from_utf8(&self.src[start..self.pos])
                .unwrap()
                .replace('_', "");
            return Ok(Token {
                kind: TokenKind::Int(text),
                span: start_span,
            });
        }

        let mut is_float = false;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() || b == b'_' {
                self.advance();
            } else {
                break;
            }
        }

        if self.peek() == Some(b'.') && self.peek_at(1).is_some_and(|c| c.is_ascii_digit()) {
            is_float = true;
            self.advance();
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() || b == b'_' {
                    self.advance();
                } else {
                    break;
                }
            }
        }

        if matches!(self.peek(), Some(b'e' | b'E')) {
            is_float = true;
            self.advance();
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.advance();
            }
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() || b == b'_' {
                    self.advance();
                } else {
                    break;
                }
            }
        }

        let text = std::str::from_utf8(&self.src[start..self.pos])
            .unwrap()
            .replace('_', "");
        let kind = if is_float {
            TokenKind::Float(text)
        } else {
            TokenKind::Int(text)
        };
        Ok(Token {
            kind,
            span: start_span,
        })
    }

    fn read_operator(&mut self, span: Span) -> Result<TokenKind, TranspileError> {
        // 3-char operators
        if self.starts_with(b"===") {
            self.advance_n(3);
            return Ok(TokenKind::EqStrict);
        }
        if self.starts_with(b"!==") {
            self.advance_n(3);
            return Ok(TokenKind::NeqStrict);
        }
        if self.starts_with(b"...") {
            self.advance_n(3);
            return Ok(TokenKind::Ellipsis);
        }
        if self.starts_with(b"??=") {
            self.advance_n(3);
            return Ok(TokenKind::CoalesceAssign);
        }

        // 2-char operators
        let two = [self.peek(), self.peek_at(1)];
        match two {
            [Some(b'-'), Some(b'>')] => {
                self.advance_n(2);
                return Ok(TokenKind::Arrow);
            }
            [Some(b'='), Some(b'>')] => {
                self.advance_n(2);
                return Ok(TokenKind::DoubleArrow);
            }
            [Some(b':'), Some(b':')] => {
                self.advance_n(2);
                return Ok(TokenKind::DoubleColon);
            }
            [Some(b'|'), Some(b'>')] => {
                self.advance_n(2);
                return Ok(TokenKind::Pipe);
            }
            [Some(b'?'), Some(b'?')] => {
                self.advance_n(2);
                return Ok(TokenKind::Coalesce);
            }
            [Some(b'='), Some(b'=')] => {
                self.advance_n(2);
                return Ok(TokenKind::EqLoose);
            }
            [Some(b'!'), Some(b'=')] => {
                self.advance_n(2);
                return Ok(TokenKind::NeqLoose);
            }
            [Some(b'<'), Some(b'=')] => {
                self.advance_n(2);
                return Ok(TokenKind::Le);
            }
            [Some(b'>'), Some(b'=')] => {
                self.advance_n(2);
                return Ok(TokenKind::Ge);
            }
            [Some(b'&'), Some(b'&')] => {
                self.advance_n(2);
                return Ok(TokenKind::And);
            }
            [Some(b'|'), Some(b'|')] => {
                self.advance_n(2);
                return Ok(TokenKind::Or);
            }
            [Some(b'+'), Some(b'+')] => {
                self.advance_n(2);
                return Ok(TokenKind::PlusPlus);
            }
            [Some(b'-'), Some(b'-')] => {
                self.advance_n(2);
                return Ok(TokenKind::MinusMinus);
            }
            [Some(b'+'), Some(b'=')] => {
                self.advance_n(2);
                return Ok(TokenKind::PlusAssign);
            }
            [Some(b'-'), Some(b'=')] => {
                self.advance_n(2);
                return Ok(TokenKind::MinusAssign);
            }
            [Some(b'*'), Some(b'=')] => {
                self.advance_n(2);
                return Ok(TokenKind::StarAssign);
            }
            [Some(b'/'), Some(b'=')] => {
                self.advance_n(2);
                return Ok(TokenKind::SlashAssign);
            }
            [Some(b'%'), Some(b'=')] => {
                self.advance_n(2);
                return Ok(TokenKind::PercentAssign);
            }
            [Some(b'.'), Some(b'=')] => {
                self.advance_n(2);
                return Ok(TokenKind::DotAssign);
            }
            [Some(b'*'), Some(b'*')] => {
                self.advance_n(2);
                return Ok(TokenKind::StarStar);
            }
            [Some(b'<'), Some(b'<')] => {
                self.advance_n(2);
                return Ok(TokenKind::Shl);
            }
            [Some(b'>'), Some(b'>')] => {
                self.advance_n(2);
                return Ok(TokenKind::Shr);
            }
            _ => {}
        }

        // 1-char operators
        let b = self.advance().unwrap();
        let kind = match b {
            b'(' => TokenKind::LParen,
            b')' => TokenKind::RParen,
            b'{' => TokenKind::LBrace,
            b'}' => TokenKind::RBrace,
            b'[' => TokenKind::LBracket,
            b']' => TokenKind::RBracket,
            b',' => TokenKind::Comma,
            b';' => TokenKind::Semi,
            b':' => TokenKind::Colon,
            b'?' => TokenKind::Question,
            b'.' => TokenKind::Dot,
            b'<' => TokenKind::Lt,
            b'>' => TokenKind::Gt,
            b'!' => TokenKind::Not,
            b'+' => TokenKind::Plus,
            b'-' => TokenKind::Minus,
            b'*' => TokenKind::Star,
            b'/' => TokenKind::Slash,
            b'%' => TokenKind::Percent,
            b'=' => TokenKind::Assign,
            b'&' => TokenKind::BitAnd,
            b'|' => TokenKind::BitOr,
            b'^' => TokenKind::BitXor,
            b'~' => TokenKind::BitNot,
            other => {
                return Err(TranspileError::lex(
                    format!("Unexpected character '{}'", other as char),
                    span,
                ));
            }
        };
        Ok(kind)
    }
}

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_ident_continue(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn keyword_or_ident(ident: String) -> TokenKind {
    match ident.as_str() {
        "class" => TokenKind::Class,
        "trait" => TokenKind::Trait,
        "interface" => TokenKind::Interface,
        "implements" => TokenKind::Implements,
        "instanceof" => TokenKind::InstanceOf,
        "enum" => TokenKind::Enum,
        "case" => TokenKind::Case,
        "extends" => TokenKind::Extends,
        "const" => TokenKind::Const,
        "function" => TokenKind::Function,
        "fn" => TokenKind::Fn,
        "use" => TokenKind::Use,
        "public" => TokenKind::Public,
        "protected" => TokenKind::Protected,
        "private" => TokenKind::Private,
        "static" => TokenKind::Static,
        "readonly" => TokenKind::Readonly,
        "final" => TokenKind::Final,
        "abstract" => TokenKind::Abstract,
        "return" => TokenKind::Return,
        "if" => TokenKind::If,
        "elseif" => TokenKind::ElseIf,
        "else" => TokenKind::Else,
        "for" => TokenKind::For,
        "foreach" => TokenKind::Foreach,
        "as" => TokenKind::As,
        "while" => TokenKind::While,
        "break" => TokenKind::Break,
        "continue" => TokenKind::Continue,
        "match" => TokenKind::Match,
        "default" => TokenKind::Default,
        "true" => TokenKind::True,
        "false" => TokenKind::False,
        "null" => TokenKind::Null,
        "new" => TokenKind::New,
        "self" => TokenKind::SelfKw,
        "parent" => TokenKind::ParentKw,
        "try" => TokenKind::Try,
        "catch" => TokenKind::Catch,
        "throw" => TokenKind::Throw,
        "yield" => TokenKind::Yield,
        "namespace" => TokenKind::Namespace,
        "eval" => TokenKind::Eval,
        _ => TokenKind::Ident(ident),
    }
}
