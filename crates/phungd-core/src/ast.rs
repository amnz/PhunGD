use crate::error::Span;
use crate::phpdoc::PhpDoc;

#[derive(Debug, Clone, PartialEq)]
pub struct File {
    pub item: FileItem,
}

impl File {
    pub fn is_interface(&self) -> bool {
        matches!(self.item, FileItem::Interface(_))
    }

    pub fn is_trait(&self) -> bool {
        matches!(self.item, FileItem::Trait(_))
    }

    pub fn is_erased(&self) -> bool {
        matches!(self.item, FileItem::Interface(_) | FileItem::Trait(_))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum FileItem {
    Class(ClassDecl),
    Enum(EnumDecl),
    Interface(InterfaceDecl),
    Trait(TraitDecl),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TraitDecl {
    pub attributes: Vec<Attribute>,
    pub doc: Option<PhpDoc>,
    pub name: String,
    pub members: Vec<ClassMember>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TraitUseDecl {
    pub traits: Vec<String>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InterfaceDecl {
    pub attributes: Vec<Attribute>,
    pub doc: Option<PhpDoc>,
    pub name: String,
    pub extends: Vec<String>,
    pub methods: Vec<InterfaceMethod>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InterfaceMethod {
    pub doc: Option<PhpDoc>,
    pub is_static: bool,
    pub name: String,
    pub params: Vec<Param>,
    pub return_type: Option<TypeExpr>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnumBackingType {
    Int,
    String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnumCase {
    pub name: String,
    pub value: Option<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnumDecl {
    pub attributes: Vec<Attribute>,
    pub doc: Option<PhpDoc>,
    pub name: String,
    pub backing_type: Option<EnumBackingType>,
    pub cases: Vec<EnumCase>,
    pub methods: Vec<MethodDecl>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClassDecl {
    pub attributes: Vec<Attribute>,
    pub doc: Option<PhpDoc>,
    pub name: String,
    pub parent: Option<String>,
    pub implements: Vec<String>,
    pub members: Vec<ClassMember>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Attribute {
    pub name: String,
    pub args: Vec<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Public,
    Protected,
    Private,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClassMember {
    Const(ConstDecl),
    Property(PropertyDecl),
    Method(MethodDecl),
    TraitUse(TraitUseDecl),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConstDecl {
    pub attributes: Vec<Attribute>,
    pub doc: Option<PhpDoc>,
    pub visibility: Visibility,
    pub ty: Option<TypeExpr>,
    pub name: String,
    pub value: Option<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PropertyDecl {
    pub attributes: Vec<Attribute>,
    pub doc: Option<PhpDoc>,
    pub visibility: Visibility,
    pub set_visibility: Option<Visibility>,
    pub is_static: bool,
    pub is_readonly: bool,
    pub ty: Option<TypeExpr>,
    pub name: String,
    pub default: Option<Expr>,
    pub hooks: Vec<PropertyHook>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PropertyHook {
    pub kind: PropertyHookKind,
    pub param: Option<Param>,
    pub body: PropertyHookBody,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropertyHookKind {
    Get,
    Set,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PropertyHookBody {
    Expr(Expr),
    Block(Vec<Stmt>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct MethodDecl {
    pub attributes: Vec<Attribute>,
    pub doc: Option<PhpDoc>,
    pub visibility: Visibility,
    pub is_static: bool,
    pub name: String,
    pub params: Vec<Param>,
    pub return_type: Option<TypeExpr>,
    pub body: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub attributes: Vec<Attribute>,
    pub visibility: Option<Visibility>,
    pub set_visibility: Option<Visibility>,
    pub is_readonly: bool,
    pub name: String,
    pub ty: Option<TypeExpr>,
    pub default: Option<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeExpr {
    Named(String),
    Generic {
        name: String,
        args: Vec<TypeExpr>,
    },
    Nullable(Box<TypeExpr>),
    Union(Vec<TypeExpr>),
}

impl TypeExpr {
    pub fn is_dictionary_like(&self) -> bool {
        match self {
            TypeExpr::Named(n) => n == "GDDictionary",
            TypeExpr::Generic { name, .. } => name == "GDDictionary",
            TypeExpr::Nullable(inner) => inner.is_dictionary_like(),
            TypeExpr::Union(items) => items.iter().any(|t| t.is_dictionary_like()),
        }
    }

    pub fn is_array_like(&self) -> bool {
        match self {
            TypeExpr::Named(n) => n == "GDArray" || n == "PackedStringArray",
            TypeExpr::Generic { name, .. } => name == "GDArray" || name == "PackedStringArray",
            TypeExpr::Nullable(inner) => inner.is_array_like(),
            TypeExpr::Union(items) => items.iter().any(|t| t.is_array_like()),
        }
    }

    pub fn dict_value_type(&self) -> Option<&TypeExpr> {
        match self {
            TypeExpr::Generic { name, args } if name == "GDDictionary" && args.len() == 2 => {
                Some(&args[1])
            }
            TypeExpr::Nullable(inner) => inner.dict_value_type(),
            TypeExpr::Union(items) => items.iter().find_map(|t| t.dict_value_type()),
            _ => None,
        }
    }

    pub fn array_element_type(&self) -> Option<&TypeExpr> {
        match self {
            TypeExpr::Generic { name, args } if name == "GDArray" && args.len() == 1 => {
                Some(&args[0])
            }
            TypeExpr::Nullable(inner) => inner.array_element_type(),
            TypeExpr::Union(items) => items.iter().find_map(|t| t.array_element_type()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Expr(Expr, Span),
    Assign {
        doc: Option<PhpDoc>,
        target: Expr,
        op: AssignOp,
        value: Expr,
        span: Span,
    },
    Return {
        value: Option<Expr>,
        span: Span,
    },
    If {
        cond: Expr,
        then_body: Vec<Stmt>,
        elseifs: Vec<(Expr, Vec<Stmt>)>,
        else_body: Option<Vec<Stmt>>,
        span: Span,
    },
    While {
        cond: Expr,
        body: Vec<Stmt>,
        span: Span,
    },
    For {
        init: Option<Box<Stmt>>,
        cond: Option<Expr>,
        update: Option<Expr>,
        body: Vec<Stmt>,
        span: Span,
    },
    Foreach {
        iter: Expr,
        key: Option<String>,
        value: String,
        body: Vec<Stmt>,
        span: Span,
    },
    Break(Span),
    Continue(Span),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignOp {
    Assign,
    AddAssign,
    SubAssign,
    MulAssign,
    DivAssign,
    ModAssign,
    ConcatAssign,
    CoalesceAssign,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
    BitNot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Concat,
    Eq,
    Neq,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArrayItem {
    pub key: Option<Expr>,
    pub value: Expr,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchArm {
    pub conds: Option<Vec<Expr>>, // None means `default`
    pub body: Expr,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InterpPart {
    Lit(String),
    Expr(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Int(String, Span),
    Float(String, Span),
    Str(String, Span),
    InterpStr {
        parts: Vec<InterpPart>,
        span: Span,
    },
    Bool(bool, Span),
    Null(Span),
    Var(String, Span),
    Ident(String, Span),
    This(Span),
    SelfRef(Span),
    ParentRef(Span),
    Placeholder(Span),
    ArrayLit {
        items: Vec<ArrayItem>,
        span: Span,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
        span: Span,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
        span: Span,
    },
    Cast {
        ty: String,
        expr: Box<Expr>,
        span: Span,
    },
    Ternary {
        cond: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
        span: Span,
    },
    Coalesce {
        left: Box<Expr>,
        right: Box<Expr>,
        span: Span,
    },
    Pipe {
        left: Box<Expr>,
        right: Box<Expr>,
        span: Span,
    },
    Index {
        target: Box<Expr>,
        index: Box<Expr>,
        span: Span,
    },
    PropAccess {
        target: Box<Expr>,
        prop: String,
        span: Span,
    },
    MethodCall {
        target: Box<Expr>,
        method: String,
        args: Vec<Expr>,
        span: Span,
    },
    StaticAccess {
        class: Box<Expr>,
        member: String,
        span: Span,
    },
    StaticCall {
        class: Box<Expr>,
        method: String,
        args: Vec<Expr>,
        span: Span,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
        span: Span,
    },
    FirstClassCallable {
        target: Box<Expr>,
        span: Span,
    },
    ArrowFn {
        params: Vec<Param>,
        return_type: Option<TypeExpr>,
        body: Box<Expr>,
        span: Span,
    },
    Closure {
        params: Vec<Param>,
        return_type: Option<TypeExpr>,
        body: Vec<Stmt>,
        span: Span,
    },
    Match {
        subject: Box<Expr>,
        arms: Vec<MatchArm>,
        span: Span,
    },
    New {
        class: String,
        args: Vec<Expr>,
        span: Span,
    },
    PostfixInc {
        target: Box<Expr>,
        is_dec: bool,
        span: Span,
    },
    PrefixInc {
        target: Box<Expr>,
        is_dec: bool,
        span: Span,
    },
    ArrayPush {
        target: Box<Expr>,
        span: Span,
    },
    AssignExpr {
        target: Box<Expr>,
        op: AssignOp,
        value: Box<Expr>,
        span: Span,
    },
    InstanceOf {
        expr: Box<Expr>,
        class: String,
        span: Span,
    },
}

impl Expr {
    pub fn span(&self) -> Span {
        match self {
            Expr::Int(_, s)
            | Expr::Float(_, s)
            | Expr::Str(_, s)
            | Expr::InterpStr { span: s, .. }
            | Expr::Bool(_, s)
            | Expr::Null(s)
            | Expr::Var(_, s)
            | Expr::Ident(_, s)
            | Expr::This(s)
            | Expr::SelfRef(s)
            | Expr::ParentRef(s)
            | Expr::Placeholder(s)
            | Expr::ArrayLit { span: s, .. }
            | Expr::Unary { span: s, .. }
            | Expr::Binary { span: s, .. }
            | Expr::Cast { span: s, .. }
            | Expr::Ternary { span: s, .. }
            | Expr::Coalesce { span: s, .. }
            | Expr::Pipe { span: s, .. }
            | Expr::Index { span: s, .. }
            | Expr::PropAccess { span: s, .. }
            | Expr::MethodCall { span: s, .. }
            | Expr::StaticAccess { span: s, .. }
            | Expr::StaticCall { span: s, .. }
            | Expr::Call { span: s, .. }
            | Expr::FirstClassCallable { span: s, .. }
            | Expr::ArrowFn { span: s, .. }
            | Expr::Closure { span: s, .. }
            | Expr::Match { span: s, .. }
            | Expr::New { span: s, .. }
            | Expr::PostfixInc { span: s, .. }
            | Expr::PrefixInc { span: s, .. }
            | Expr::ArrayPush { span: s, .. }
            | Expr::AssignExpr { span: s, .. }
            | Expr::InstanceOf { span: s, .. } => *s,
        }
    }
}
