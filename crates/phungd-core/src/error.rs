use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub line: usize,
    pub col: usize,
    pub offset: usize,
}

impl Span {
    pub const fn new(line: usize, col: usize, offset: usize) -> Self {
        Self { line, col, offset }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Lex,
    Parse,
    Unsupported,
    Codegen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranspileError {
    pub kind: ErrorKind,
    pub message: String,
    pub span: Option<Span>,
}

impl TranspileError {
    pub fn lex(message: impl Into<String>, span: Span) -> Self {
        Self {
            kind: ErrorKind::Lex,
            message: message.into(),
            span: Some(span),
        }
    }

    pub fn parse(message: impl Into<String>, span: Span) -> Self {
        Self {
            kind: ErrorKind::Parse,
            message: message.into(),
            span: Some(span),
        }
    }

    pub fn unsupported(message: impl Into<String>, span: Span) -> Self {
        Self {
            kind: ErrorKind::Unsupported,
            message: message.into(),
            span: Some(span),
        }
    }

    pub fn codegen(message: impl Into<String>, span: Option<Span>) -> Self {
        Self {
            kind: ErrorKind::Codegen,
            message: message.into(),
            span,
        }
    }
}

impl fmt::Display for TranspileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self.kind {
            ErrorKind::Lex => "Lex error",
            ErrorKind::Parse => "Parse error",
            ErrorKind::Unsupported => "Unsupported PHP feature",
            ErrorKind::Codegen => "Codegen error",
        };
        if let Some(span) = self.span {
            write!(f, "{label} at line {}, col {}: {}", span.line, span.col, self.message)
        } else {
            write!(f, "{label}: {}", self.message)
        }
    }
}

impl std::error::Error for TranspileError {}
