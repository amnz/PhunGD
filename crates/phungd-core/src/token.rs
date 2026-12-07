use crate::error::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    OpenTag,  // <?php
    CloseTag, // ?>

    DocComment(String), // /** ... */

    // Identifiers & Literals
    Ident(String),
    Var(String),   // $name -> "name"
    Int(String),   // 42, 0xFF
    Float(String), // 3.14, -1.0
    Str(String),   // decoded string literal

    // Keywords
    Class,
    Interface,
    Implements,
    InstanceOf,
    Enum,
    Case,
    Extends,
    Const,
    Function,
    Fn,
    Public,
    Protected,
    Private,
    Static,
    Readonly,
    Final,
    Abstract,
    Return,
    If,
    ElseIf,
    Else,
    For,
    Foreach,
    As,
    While,
    Break,
    Continue,
    Match,
    Default,
    True,
    False,
    Null,
    New,
    SelfKw,
    ParentKw,
    Try,
    Catch,
    Throw,
    Yield,
    Namespace,
    Eval,

    // Delimiters & Punctuation
    AttrStart, // #[
    LParen,    // (
    RParen,    // )
    LBrace,    // {
    RBrace,    // }
    LBracket,  // [
    RBracket,  // ]
    Comma,     // ,
    Semi,      // ;
    Colon,     // :
    Question,  // ?
    Dot,       // .
    Ellipsis,  // ...

    // Operators
    Arrow,          // ->
    DoubleArrow,    // =>
    DoubleColon,    // ::
    Pipe,           // |>
    Coalesce,       // ??
    CoalesceAssign, // ??=
    EqStrict,       // ===
    NeqStrict,      // !==
    EqLoose,        // ==
    NeqLoose,       // !=
    Lt,             // <
    Le,             // <=
    Gt,             // >
    Ge,             // >=
    And,            // &&
    Or,             // ||
    Not,            // !
    Plus,           // +
    Minus,          // -
    Star,           // *
    Slash,          // /
    Percent,        // %
    StarStar,       // **
    PlusPlus,       // ++
    MinusMinus,     // --
    Assign,         // =
    PlusAssign,     // +=
    MinusAssign,    // -=
    StarAssign,     // *=
    SlashAssign,    // /=
    PercentAssign,  // %=
    DotAssign,      // .=
    BitAnd,         // &
    BitOr,          // |
    BitXor,         // ^
    BitNot,         // ~
    Shl,            // <<
    Shr,            // >>

    Eof,
}
