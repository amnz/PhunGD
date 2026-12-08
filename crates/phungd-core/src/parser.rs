use crate::ast::*;
use crate::error::{Span, TranspileError};
use crate::lexer::Lexer;
use crate::phpdoc::PhpDoc;
use crate::token::{InterpTokenPart, Token, TokenKind};

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    pub fn parse_file(&mut self) -> Result<File, TranspileError> {
        // Expect `<?php`
        if self.check(&TokenKind::OpenTag) {
            self.advance();
        } else {
            return Err(TranspileError::parse(
                "PhunGD file must start with `<?php`",
                self.current_span(),
            ));
        }

        let doc = self.take_doc_comments();

        if self.check(&TokenKind::Namespace) {
            return Err(TranspileError::unsupported(
                "`namespace` is not supported in PhunGD (1 file = 1 class)",
                self.current_span(),
            ));
        }

        let attributes = self.parse_attributes()?;
        // Optional `final` / `abstract` before `class`
        while matches!(self.peek_kind(), TokenKind::Final | TokenKind::Abstract | TokenKind::Readonly) {
            self.advance();
        }

        let item = if self.check(&TokenKind::Enum) {
            FileItem::Enum(self.parse_enum(attributes, doc)?)
        } else if self.check(&TokenKind::Interface) {
            FileItem::Interface(self.parse_interface(attributes, doc)?)
        } else if self.check(&TokenKind::Trait) {
            FileItem::Trait(self.parse_trait(attributes, doc)?)
        } else {
            FileItem::Class(self.parse_class(attributes, doc)?)
        };

        // Optional trailing ?> or doc comments
        let _ = self.take_doc_comments();
        if self.check(&TokenKind::CloseTag) {
            self.advance();
        }

        if !self.check(&TokenKind::Eof) {
            return Err(TranspileError::parse(
                format!("Unexpected token after top-level declaration: {:?}", self.peek_kind()),
                self.current_span(),
            ));
        }

        Ok(File { item })
    }

    fn parse_enum(
        &mut self,
        attributes: Vec<Attribute>,
        doc: Option<PhpDoc>,
    ) -> Result<EnumDecl, TranspileError> {
        let span = self.expect(&TokenKind::Enum)?;
        let name = self.expect_ident()?;
        let backing_type = if self.match_kind(&TokenKind::Colon) {
            let bt_span = self.current_span();
            let bt_name = self.expect_ident()?;
            match bt_name.as_str() {
                "int" => Some(EnumBackingType::Int),
                "string" => Some(EnumBackingType::String),
                other => {
                    return Err(TranspileError::parse(
                        format!("Unsupported enum backing type `{other}`, expected `int` or `string`"),
                        bt_span,
                    ));
                }
            }
        } else {
            None
        };

        self.expect(&TokenKind::LBrace)?;
        let mut cases = Vec::new();
        let mut methods = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            let _case_doc = self.take_doc_comments();
            if self.check(&TokenKind::Case) {
                let cspan = self.advance().span;
                let cname = self.expect_member_name()?;
                let value = if self.match_kind(&TokenKind::Assign) {
                    Some(self.parse_expr()?)
                } else {
                    None
                };
                self.expect(&TokenKind::Semi)?;
                cases.push(EnumCase {
                    name: cname,
                    value,
                    span: cspan,
                });
            } else {
                match self.parse_class_member()? {
                    ClassMember::Method(m) => methods.push(m),
                    _ => {
                        return Err(TranspileError::parse(
                            "Only `case` entries and methods are supported inside `enum`",
                            self.current_span(),
                        ));
                    }
                }
            }
        }
        self.expect(&TokenKind::RBrace)?;

        Ok(EnumDecl {
            attributes,
            doc,
            name,
            backing_type,
            cases,
            methods,
            span,
        })
    }

    fn parse_interface(
        &mut self,
        attributes: Vec<Attribute>,
        doc: Option<PhpDoc>,
    ) -> Result<InterfaceDecl, TranspileError> {
        let span = self.expect(&TokenKind::Interface)?;
        let name = self.expect_ident()?;
        let mut extends = Vec::new();
        if self.match_kind(&TokenKind::Extends) {
            loop {
                extends.push(self.expect_ident()?);
                if !self.match_kind(&TokenKind::Comma) {
                    break;
                }
            }
        }

        self.expect(&TokenKind::LBrace)?;
        let mut methods = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            let mdoc = self.take_doc_comments();
            let _mattrs = self.parse_attributes()?;
            let mdoc = self.take_doc_comments().or(mdoc);
            let mspan = self.current_span();
            let mut is_static = false;
            loop {
                match self.peek_kind() {
                    TokenKind::Public | TokenKind::Protected | TokenKind::Private => {
                        self.advance();
                    }
                    TokenKind::Static => {
                        self.advance();
                        is_static = true;
                    }
                    _ => break,
                }
            }
            self.expect(&TokenKind::Function)?;
            let mname = self.expect_member_name()?;
            self.expect(&TokenKind::LParen)?;
            let params = self.parse_params()?;
            let return_type = if self.match_kind(&TokenKind::Colon) {
                Some(self.parse_type_expr()?)
            } else {
                None
            };
            self.expect(&TokenKind::Semi)?;
            methods.push(InterfaceMethod {
                doc: mdoc,
                is_static,
                name: mname,
                params,
                return_type,
                span: mspan,
            });
        }
        self.expect(&TokenKind::RBrace)?;

        Ok(InterfaceDecl {
            attributes,
            doc,
            name,
            extends,
            methods,
            span,
        })
    }

    fn parse_trait(
        &mut self,
        attributes: Vec<Attribute>,
        doc: Option<PhpDoc>,
    ) -> Result<TraitDecl, TranspileError> {
        let span = self.expect(&TokenKind::Trait)?;
        let name = self.expect_ident()?;

        self.expect(&TokenKind::LBrace)?;
        let mut members = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            let member = self.parse_class_member()?;
            members.push(member);
        }
        self.expect(&TokenKind::RBrace)?;

        Ok(TraitDecl {
            attributes,
            doc,
            name,
            members,
            span,
        })
    }

    fn parse_class(
        &mut self,
        attributes: Vec<Attribute>,
        doc: Option<PhpDoc>,
    ) -> Result<ClassDecl, TranspileError> {
        let span = self.expect(&TokenKind::Class)?;
        let name = self.expect_ident()?;
        let parent = if self.match_kind(&TokenKind::Extends) {
            Some(self.expect_ident()?)
        } else {
            None
        };
        let mut implements = Vec::new();
        if self.match_kind(&TokenKind::Implements) {
            loop {
                implements.push(self.expect_ident()?);
                if !self.match_kind(&TokenKind::Comma) {
                    break;
                }
            }
        }

        self.expect(&TokenKind::LBrace)?;
        let mut members = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            let member = self.parse_class_member()?;
            members.push(member);
        }
        self.expect(&TokenKind::RBrace)?;

        Ok(ClassDecl {
            attributes,
            doc,
            name,
            parent,
            implements,
            members,
            span,
        })
    }

    fn parse_attributes(&mut self) -> Result<Vec<Attribute>, TranspileError> {
        let mut attrs = Vec::new();
        while self.check(&TokenKind::AttrStart) {
            let span = self.advance().span;
            loop {
                let name = self.expect_ident()?;
                let args = if self.match_kind(&TokenKind::LParen) {
                    self.parse_arg_list()?
                } else {
                    Vec::new()
                };
                attrs.push(Attribute { name, args, span });
                if !self.match_kind(&TokenKind::Comma) {
                    break;
                }
                if self.check(&TokenKind::RBracket) {
                    break;
                }
            }
            self.expect(&TokenKind::RBracket)?;
        }
        Ok(attrs)
    }

    fn parse_class_member(&mut self) -> Result<ClassMember, TranspileError> {
        let doc = self.take_doc_comments();
        let attributes = self.parse_attributes()?;
        // Doc comments can also appear after attributes
        let doc = self.take_doc_comments().or(doc);

        // `use TraitA, TraitB;`
        if self.check(&TokenKind::Use) {
            let span = self.advance().span;
            let mut traits = Vec::new();
            loop {
                traits.push(self.expect_ident()?);
                if !self.match_kind(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::Semi)?;
            return Ok(ClassMember::TraitUse(TraitUseDecl { traits, span }));
        }

        let mut visibility = Visibility::Public;
        let mut set_visibility = None;
        let mut is_static = false;
        let mut is_readonly = false;
        let start_span = self.current_span();

        loop {
            match self.peek_kind() {
                TokenKind::Public => {
                    self.advance();
                    if self.match_set_modifier()? {
                        set_visibility = Some(Visibility::Public);
                    } else {
                        visibility = Visibility::Public;
                    }
                }
                TokenKind::Protected => {
                    self.advance();
                    if self.match_set_modifier()? {
                        set_visibility = Some(Visibility::Protected);
                    } else {
                        visibility = Visibility::Protected;
                    }
                }
                TokenKind::Private => {
                    self.advance();
                    if self.match_set_modifier()? {
                        set_visibility = Some(Visibility::Private);
                    } else {
                        visibility = Visibility::Private;
                    }
                }
                TokenKind::Static => {
                    self.advance();
                    is_static = true;
                }
                TokenKind::Readonly => {
                    self.advance();
                    is_readonly = true;
                }
                TokenKind::Final | TokenKind::Abstract => {
                    self.advance();
                }
                _ => break,
            }
        }

        // Const declaration
        if self.match_kind(&TokenKind::Const) {
            // Optional typed const (PHP 8.3+): `const string NAME = ...;` or `const NAME = ...;`
            let (ty, name) = if self.is_const_typed() {
                let ty = self.parse_type_expr()?;
                let name = self.expect_ident()?;
                (Some(ty), name)
            } else {
                let name = self.expect_ident()?;
                (None, name)
            };
            let value = if self.match_kind(&TokenKind::Assign) {
                Some(self.parse_expr()?)
            } else {
                None
            };
            self.expect(&TokenKind::Semi)?;
            return Ok(ClassMember::Const(ConstDecl {
                attributes,
                doc,
                visibility,
                ty,
                name,
                value,
                span: start_span,
            }));
        }

        // Method declaration
        if self.match_kind(&TokenKind::Function) {
            let name = self.expect_member_name()?;
            self.expect(&TokenKind::LParen)?;
            let params = self.parse_params()?;
            let return_type = if self.match_kind(&TokenKind::Colon) {
                Some(self.parse_type_expr()?)
            } else {
                None
            };
            let body = if self.check(&TokenKind::LBrace) {
                self.parse_block()?
            } else {
                self.expect(&TokenKind::Semi)?;
                Vec::new()
            };
            return Ok(ClassMember::Method(MethodDecl {
                attributes,
                doc,
                visibility,
                is_static,
                name,
                params,
                return_type,
                body,
                span: start_span,
            }));
        }

        // Property declaration
        let ty = if !matches!(self.peek_kind(), TokenKind::Var(_)) {
            Some(self.parse_type_expr()?)
        } else {
            None
        };
        let name = self.expect_var()?;
        let default = if self.match_kind(&TokenKind::Assign) {
            Some(self.parse_expr()?)
        } else {
            None
        };
        let hooks = if self.check(&TokenKind::LBrace) {
            self.parse_property_hooks()?
        } else {
            self.expect(&TokenKind::Semi)?;
            Vec::new()
        };

        Ok(ClassMember::Property(PropertyDecl {
            attributes,
            doc,
            visibility,
            set_visibility,
            is_static,
            is_readonly,
            ty,
            name,
            default,
            hooks,
            span: start_span,
        }))
    }

    fn match_set_modifier(&mut self) -> Result<bool, TranspileError> {
        if self.check(&TokenKind::LParen) {
            if let TokenKind::Ident(s) = self.peek_kind_at(1) {
                if s == "set" && matches!(self.peek_kind_at(2), TokenKind::RParen) {
                    self.advance(); // (
                    self.advance(); // set
                    self.advance(); // )
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    fn is_const_typed(&self) -> bool {
        // If current token is `?` it's definitely a nullable type
        if matches!(self.peek_kind(), TokenKind::Question) {
            return true;
        }
        // Look ahead past first ident: if followed by `=`, `;`, it's untyped (`const FOO = 1;`)
        match self.peek_kind_at(1) {
            TokenKind::Assign | TokenKind::Semi => false,
            _ => true,
        }
    }

    fn parse_property_hooks(&mut self) -> Result<Vec<PropertyHook>, TranspileError> {
        self.expect(&TokenKind::LBrace)?;
        let mut hooks = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            let span = self.current_span();
            let hook_name = self.expect_ident()?;
            let kind = match hook_name.as_str() {
                "get" => PropertyHookKind::Get,
                "set" => PropertyHookKind::Set,
                other => {
                    return Err(TranspileError::parse(
                        format!("Unknown property hook `{other}`, expected `get` or `set`"),
                        span,
                    ));
                }
            };
            let param = if self.match_kind(&TokenKind::LParen) {
                let mut ps = self.parse_params()?;
                ps.pop()
            } else {
                None
            };
            let body = if self.match_kind(&TokenKind::DoubleArrow) {
                let expr = self.parse_expr()?;
                self.expect(&TokenKind::Semi)?;
                PropertyHookBody::Expr(expr)
            } else if self.check(&TokenKind::LBrace) {
                PropertyHookBody::Block(self.parse_block()?)
            } else {
                return Err(TranspileError::parse(
                    "Expected `=>` or `{` in property hook",
                    self.current_span(),
                ));
            };
            hooks.push(PropertyHook {
                kind,
                param,
                body,
                span,
            });
        }
        self.expect(&TokenKind::RBrace)?;
        Ok(hooks)
    }

    fn parse_params(&mut self) -> Result<Vec<Param>, TranspileError> {
        let mut params = Vec::new();
        while !self.check(&TokenKind::RParen) && !self.check(&TokenKind::Eof) {
            let span = self.current_span();
            let attributes = self.parse_attributes()?;
            let mut visibility = None;
            let mut set_visibility = None;
            let mut is_readonly = false;
            loop {
                match self.peek_kind() {
                    TokenKind::Public => {
                        self.advance();
                        if self.match_set_modifier()? {
                            set_visibility = Some(Visibility::Public);
                        } else {
                            visibility = Some(Visibility::Public);
                        }
                    }
                    TokenKind::Protected => {
                        self.advance();
                        if self.match_set_modifier()? {
                            set_visibility = Some(Visibility::Protected);
                        } else {
                            visibility = Some(Visibility::Protected);
                        }
                    }
                    TokenKind::Private => {
                        self.advance();
                        if self.match_set_modifier()? {
                            set_visibility = Some(Visibility::Private);
                        } else {
                            visibility = Some(Visibility::Private);
                        }
                    }
                    TokenKind::Readonly => {
                        self.advance();
                        is_readonly = true;
                    }
                    _ => break,
                }
            }
            if self.check(&TokenKind::BitAnd) {
                return Err(TranspileError::unsupported(
                    "Pass-by-reference (`&$var`) is not supported in PhunGD",
                    self.current_span(),
                ));
            }
            let ty = if !matches!(self.peek_kind(), TokenKind::Var(_)) {
                Some(self.parse_type_expr()?)
            } else {
                None
            };
            if self.check(&TokenKind::BitAnd) {
                return Err(TranspileError::unsupported(
                    "Pass-by-reference (`&$var`) is not supported in PhunGD",
                    self.current_span(),
                ));
            }
            let name = self.expect_var()?;
            let default = if self.match_kind(&TokenKind::Assign) {
                Some(self.parse_expr()?)
            } else {
                None
            };
            params.push(Param {
                attributes,
                visibility,
                set_visibility,
                is_readonly,
                name,
                ty,
                default,
                span,
            });
            if !self.match_kind(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RParen)?;
        Ok(params)
    }

    fn parse_type_expr(&mut self) -> Result<TypeExpr, TranspileError> {
        let first = self.parse_single_type()?;
        if !self.check(&TokenKind::BitOr) {
            return Ok(first);
        }
        let mut union = vec![first];
        while self.match_kind(&TokenKind::BitOr) {
            union.push(self.parse_single_type()?);
        }
        Ok(TypeExpr::Union(union))
    }

    fn parse_single_type(&mut self) -> Result<TypeExpr, TranspileError> {
        if self.match_kind(&TokenKind::Question) {
            let inner = self.parse_single_type()?;
            return Ok(TypeExpr::Nullable(Box::new(inner)));
        }
        let name = match self.peek_kind().clone() {
            TokenKind::Ident(s) => {
                self.advance();
                s
            }
            TokenKind::SelfKw => {
                self.advance();
                "self".to_string()
            }
            TokenKind::Static => {
                self.advance();
                "static".to_string()
            }
            TokenKind::Null => {
                self.advance();
                "null".to_string()
            }
            TokenKind::False => {
                self.advance();
                "false".to_string()
            }
            TokenKind::True => {
                self.advance();
                "true".to_string()
            }
            other => {
                return Err(TranspileError::parse(
                    format!("Expected type name, found {:?}", other),
                    self.current_span(),
                ));
            }
        };
        Ok(TypeExpr::Named(name))
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, TranspileError> {
        self.expect(&TokenKind::LBrace)?;
        let mut stmts = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            stmts.push(self.parse_stmt()?);
        }
        self.expect(&TokenKind::RBrace)?;
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, TranspileError> {
        let doc = self.take_doc_comments();
        let span = self.current_span();

        match self.peek_kind() {
            TokenKind::Try | TokenKind::Catch | TokenKind::Throw => {
                return Err(TranspileError::unsupported(
                    "Exceptions (`try`/`catch`/`throw`) are not supported in PhunGD",
                    span,
                ));
            }
            TokenKind::Yield => {
                return Err(TranspileError::unsupported(
                    "`yield` generators are not supported in PhunGD",
                    span,
                ));
            }
            TokenKind::Eval => {
                return Err(TranspileError::unsupported(
                    "`eval` is not supported in PhunGD",
                    span,
                ));
            }
            TokenKind::Return => {
                self.advance();
                let value = if self.check(&TokenKind::Semi) {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                self.expect(&TokenKind::Semi)?;
                return Ok(Stmt::Return { value, span });
            }
            TokenKind::If => return self.parse_if_stmt(),
            TokenKind::While => return self.parse_while_stmt(),
            TokenKind::For => return self.parse_for_stmt(),
            TokenKind::Foreach => return self.parse_foreach_stmt(),
            TokenKind::Break => {
                self.advance();
                self.expect(&TokenKind::Semi)?;
                return Ok(Stmt::Break(span));
            }
            TokenKind::Continue => {
                self.advance();
                self.expect(&TokenKind::Semi)?;
                return Ok(Stmt::Continue(span));
            }
            _ => {}
        }

        let expr = self.parse_expr()?;
        self.expect(&TokenKind::Semi)?;

        if let Expr::AssignExpr {
            target,
            op,
            value,
            span,
        } = expr
        {
            Ok(Stmt::Assign {
                doc,
                target: *target,
                op,
                value: *value,
                span,
            })
        } else {
            Ok(Stmt::Expr(expr, span))
        }
    }

    fn parse_if_stmt(&mut self) -> Result<Stmt, TranspileError> {
        let span = self.expect(&TokenKind::If)?;
        self.expect(&TokenKind::LParen)?;
        let cond = self.parse_expr()?;
        self.expect(&TokenKind::RParen)?;
        let then_body = self.parse_block()?;

        let mut elseifs = Vec::new();
        let mut else_body = None;

        loop {
            if self.match_kind(&TokenKind::ElseIf) {
                self.expect(&TokenKind::LParen)?;
                let c = self.parse_expr()?;
                self.expect(&TokenKind::RParen)?;
                let b = self.parse_block()?;
                elseifs.push((c, b));
            } else if self.match_kind(&TokenKind::Else) {
                if self.check(&TokenKind::If) {
                    self.advance();
                    self.expect(&TokenKind::LParen)?;
                    let c = self.parse_expr()?;
                    self.expect(&TokenKind::RParen)?;
                    let b = self.parse_block()?;
                    elseifs.push((c, b));
                } else {
                    else_body = Some(self.parse_block()?);
                    break;
                }
            } else {
                break;
            }
        }

        Ok(Stmt::If {
            cond,
            then_body,
            elseifs,
            else_body,
            span,
        })
    }

    fn parse_while_stmt(&mut self) -> Result<Stmt, TranspileError> {
        let span = self.expect(&TokenKind::While)?;
        self.expect(&TokenKind::LParen)?;
        let cond = self.parse_expr()?;
        self.expect(&TokenKind::RParen)?;
        let body = self.parse_block()?;
        Ok(Stmt::While { cond, body, span })
    }

    fn parse_for_stmt(&mut self) -> Result<Stmt, TranspileError> {
        let span = self.expect(&TokenKind::For)?;
        self.expect(&TokenKind::LParen)?;
        let init = if self.check(&TokenKind::Semi) {
            None
        } else {
            let e = self.parse_expr()?;
            let s = match e {
                Expr::AssignExpr {
                    target,
                    op,
                    value,
                    span,
                } => Stmt::Assign {
                    doc: None,
                    target: *target,
                    op,
                    value: *value,
                    span,
                },
                other => {
                    let sp = other.span();
                    Stmt::Expr(other, sp)
                }
            };
            Some(Box::new(s))
        };
        self.expect(&TokenKind::Semi)?;
        let cond = if self.check(&TokenKind::Semi) {
            None
        } else {
            Some(self.parse_expr()?)
        };
        self.expect(&TokenKind::Semi)?;
        let update = if self.check(&TokenKind::RParen) {
            None
        } else {
            Some(self.parse_expr()?)
        };
        self.expect(&TokenKind::RParen)?;
        let body = self.parse_block()?;
        Ok(Stmt::For {
            init,
            cond,
            update,
            body,
            span,
        })
    }

    fn parse_foreach_stmt(&mut self) -> Result<Stmt, TranspileError> {
        let span = self.expect(&TokenKind::Foreach)?;
        self.expect(&TokenKind::LParen)?;
        let iter = self.parse_expr()?;
        self.expect(&TokenKind::As)?;
        let first_var = self.expect_var()?;
        let (key, value) = if self.match_kind(&TokenKind::DoubleArrow) {
            let val_var = self.expect_var()?;
            (Some(first_var), val_var)
        } else {
            (None, first_var)
        };
        self.expect(&TokenKind::RParen)?;
        let body = self.parse_block()?;
        Ok(Stmt::Foreach {
            iter,
            key,
            value,
            body,
            span,
        })
    }

    // =========================================================================
    // Expression Parsing (Precedence Climbing)
    // =========================================================================

    pub fn parse_expr(&mut self) -> Result<Expr, TranspileError> {
        self.parse_assignment()
    }

    fn parse_assignment(&mut self) -> Result<Expr, TranspileError> {
        let left = self.parse_ternary()?;
        let op = match self.peek_kind() {
            TokenKind::Assign => Some(AssignOp::Assign),
            TokenKind::PlusAssign => Some(AssignOp::AddAssign),
            TokenKind::MinusAssign => Some(AssignOp::SubAssign),
            TokenKind::StarAssign => Some(AssignOp::MulAssign),
            TokenKind::SlashAssign => Some(AssignOp::DivAssign),
            TokenKind::PercentAssign => Some(AssignOp::ModAssign),
            TokenKind::DotAssign => Some(AssignOp::ConcatAssign),
            TokenKind::CoalesceAssign => Some(AssignOp::CoalesceAssign),
            _ => None,
        };
        if let Some(op) = op {
            let span = self.advance().span;
            let right = self.parse_assignment()?;
            return Ok(Expr::AssignExpr {
                target: Box::new(left),
                op,
                value: Box::new(right),
                span,
            });
        }
        Ok(left)
    }

    fn parse_ternary(&mut self) -> Result<Expr, TranspileError> {
        let cond = self.parse_coalesce()?;
        if self.check(&TokenKind::Question) {
            // Make sure it's not a standalone placeholder in argument position
            if !matches!(self.peek_kind_at(1), TokenKind::Comma | TokenKind::RParen) {
                let span = self.advance().span;
                let then_expr = self.parse_expr()?;
                self.expect(&TokenKind::Colon)?;
                let else_expr = self.parse_ternary()?;
                return Ok(Expr::Ternary {
                    cond: Box::new(cond),
                    then_expr: Box::new(then_expr),
                    else_expr: Box::new(else_expr),
                    span,
                });
            }
        }
        Ok(cond)
    }

    fn parse_coalesce(&mut self) -> Result<Expr, TranspileError> {
        let left = self.parse_pipe()?;
        if self.check(&TokenKind::Coalesce) {
            let span = self.advance().span;
            let right = self.parse_coalesce()?;
            return Ok(Expr::Coalesce {
                left: Box::new(left),
                right: Box::new(right),
                span,
            });
        }
        Ok(left)
    }

    fn parse_pipe(&mut self) -> Result<Expr, TranspileError> {
        let mut left = self.parse_or()?;
        while self.check(&TokenKind::Pipe) {
            let span = self.advance().span;
            let right = self.parse_or()?;
            left = Expr::Pipe {
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_or(&mut self) -> Result<Expr, TranspileError> {
        let mut left = self.parse_and()?;
        while self.check(&TokenKind::Or) {
            let span = self.advance().span;
            let right = self.parse_and()?;
            left = Expr::Binary {
                op: BinaryOp::Or,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, TranspileError> {
        let mut left = self.parse_bitor()?;
        while self.check(&TokenKind::And) {
            let span = self.advance().span;
            let right = self.parse_bitor()?;
            left = Expr::Binary {
                op: BinaryOp::And,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_bitor(&mut self) -> Result<Expr, TranspileError> {
        let mut left = self.parse_bitxor()?;
        while self.check(&TokenKind::BitOr) {
            let span = self.advance().span;
            let right = self.parse_bitxor()?;
            left = Expr::Binary {
                op: BinaryOp::BitOr,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_bitxor(&mut self) -> Result<Expr, TranspileError> {
        let mut left = self.parse_bitand()?;
        while self.check(&TokenKind::BitXor) {
            let span = self.advance().span;
            let right = self.parse_bitand()?;
            left = Expr::Binary {
                op: BinaryOp::BitXor,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_bitand(&mut self) -> Result<Expr, TranspileError> {
        let mut left = self.parse_equality()?;
        while self.check(&TokenKind::BitAnd) {
            let span = self.advance().span;
            let right = self.parse_equality()?;
            left = Expr::Binary {
                op: BinaryOp::BitAnd,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_equality(&mut self) -> Result<Expr, TranspileError> {
        let mut left = self.parse_comparison()?;
        loop {
            match self.peek_kind() {
                TokenKind::EqStrict => {
                    let span = self.advance().span;
                    let right = self.parse_comparison()?;
                    left = Expr::Binary {
                        op: BinaryOp::Eq,
                        left: Box::new(left),
                        right: Box::new(right),
                        span,
                    };
                }
                TokenKind::NeqStrict => {
                    let span = self.advance().span;
                    let right = self.parse_comparison()?;
                    left = Expr::Binary {
                        op: BinaryOp::Neq,
                        left: Box::new(left),
                        right: Box::new(right),
                        span,
                    };
                }
                TokenKind::EqLoose | TokenKind::NeqLoose => {
                    return Err(TranspileError::unsupported(
                        "Loose comparison (`==` / `!=`) is forbidden in PhunGD; use strict `===` / `!==` instead",
                        self.current_span(),
                    ));
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_comparison(&mut self) -> Result<Expr, TranspileError> {
        let mut left = self.parse_shift()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Lt => BinaryOp::Lt,
                TokenKind::Le => BinaryOp::Le,
                TokenKind::Gt => BinaryOp::Gt,
                TokenKind::Ge => BinaryOp::Ge,
                _ => break,
            };
            let span = self.advance().span;
            let right = self.parse_shift()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_shift(&mut self) -> Result<Expr, TranspileError> {
        let mut left = self.parse_additive()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Shl => BinaryOp::Shl,
                TokenKind::Shr => BinaryOp::Shr,
                _ => break,
            };
            let span = self.advance().span;
            let right = self.parse_additive()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_additive(&mut self) -> Result<Expr, TranspileError> {
        let mut left = self.parse_multiplicative()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Plus => BinaryOp::Add,
                TokenKind::Minus => BinaryOp::Sub,
                TokenKind::Dot => BinaryOp::Concat,
                _ => break,
            };
            let span = self.advance().span;
            let right = self.parse_multiplicative()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_multiplicative(&mut self) -> Result<Expr, TranspileError> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Star => BinaryOp::Mul,
                TokenKind::Slash => BinaryOp::Div,
                TokenKind::Percent => BinaryOp::Mod,
                TokenKind::StarStar => BinaryOp::Pow,
                _ => break,
            };
            let span = self.advance().span;
            let right = self.parse_unary()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, TranspileError> {
        let span = self.current_span();
        match self.peek_kind() {
            TokenKind::Minus => {
                self.advance();
                let expr = self.parse_unary()?;
                return Ok(Expr::Unary {
                    op: UnaryOp::Neg,
                    expr: Box::new(expr),
                    span,
                });
            }
            TokenKind::Plus => {
                self.advance();
                return self.parse_unary();
            }
            TokenKind::Not => {
                self.advance();
                let expr = self.parse_unary()?;
                return Ok(Expr::Unary {
                    op: UnaryOp::Not,
                    expr: Box::new(expr),
                    span,
                });
            }
            TokenKind::BitNot => {
                self.advance();
                let expr = self.parse_unary()?;
                return Ok(Expr::Unary {
                    op: UnaryOp::BitNot,
                    expr: Box::new(expr),
                    span,
                });
            }
            TokenKind::PlusPlus => {
                self.advance();
                let target = self.parse_unary()?;
                return Ok(Expr::PrefixInc {
                    target: Box::new(target),
                    is_dec: false,
                    span,
                });
            }
            TokenKind::MinusMinus => {
                self.advance();
                let target = self.parse_unary()?;
                return Ok(Expr::PrefixInc {
                    target: Box::new(target),
                    is_dec: true,
                    span,
                });
            }
            TokenKind::LParen => {
                if let Some(cast_ty) = self.try_peek_cast() {
                    self.advance(); // (
                    self.advance(); // type ident
                    self.advance(); // )
                    let expr = self.parse_unary()?;
                    return Ok(Expr::Cast {
                        ty: cast_ty,
                        expr: Box::new(expr),
                        span,
                    });
                }
            }
            _ => {}
        }
        self.parse_instanceof()
    }

    fn parse_instanceof(&mut self) -> Result<Expr, TranspileError> {
        let expr = self.parse_postfix()?;
        if self.check(&TokenKind::InstanceOf) {
            let span = self.advance().span;
            let class = self.expect_ident()?;
            return Ok(Expr::InstanceOf {
                expr: Box::new(expr),
                class,
                span,
            });
        }
        Ok(expr)
    }

    fn try_peek_cast(&self) -> Option<String> {
        if !matches!(self.peek_kind(), TokenKind::LParen) {
            return None;
        }
        if !matches!(self.peek_kind_at(2), TokenKind::RParen) {
            return None;
        }
        if let TokenKind::Ident(name) = self.peek_kind_at(1) {
            match name.as_str() {
                "int" | "integer" => Some("int".to_string()),
                "float" | "double" => Some("float".to_string()),
                "bool" | "boolean" => Some("bool".to_string()),
                "string" => Some("string".to_string()),
                _ => None,
            }
        } else {
            None
        }
    }

    fn parse_postfix(&mut self) -> Result<Expr, TranspileError> {
        let mut expr = self.parse_primary()?;
        loop {
            match self.peek_kind() {
                TokenKind::LBracket => {
                    let span = self.advance().span;
                    if self.match_kind(&TokenKind::RBracket) {
                        expr = Expr::ArrayPush {
                            target: Box::new(expr),
                            span,
                        };
                    } else {
                        let index = self.parse_expr()?;
                        self.expect(&TokenKind::RBracket)?;
                        expr = Expr::Index {
                            target: Box::new(expr),
                            index: Box::new(index),
                            span,
                        };
                    }
                }
                TokenKind::Arrow => {
                    let span = self.advance().span;
                    let member = self.expect_member_name()?;
                    if self.match_kind(&TokenKind::LParen) {
                        if self.check(&TokenKind::Ellipsis)
                            && matches!(self.peek_kind_at(1), TokenKind::RParen)
                        {
                            self.advance(); // ...
                            self.advance(); // )
                            expr = Expr::FirstClassCallable {
                                target: Box::new(Expr::PropAccess {
                                    target: Box::new(expr),
                                    prop: member,
                                    span,
                                }),
                                span,
                            };
                        } else {
                            let args = self.parse_arg_list()?;
                            expr = Expr::MethodCall {
                                target: Box::new(expr),
                                method: member,
                                args,
                                span,
                            };
                        }
                    } else {
                        expr = Expr::PropAccess {
                            target: Box::new(expr),
                            prop: member,
                            span,
                        };
                    }
                }
                TokenKind::DoubleColon => {
                    let span = self.advance().span;
                    // Static property access: `self::$prop`, `parent::$prop`, `Foo::$bar`
                    if let TokenKind::Var(var_name) = self.peek_kind().clone() {
                        self.advance();
                        expr = Expr::StaticAccess {
                            class: Box::new(expr),
                            member: var_name,
                            span,
                        };
                    } else {
                        let member = self.expect_member_name()?;
                        if self.match_kind(&TokenKind::LParen) {
                            if self.check(&TokenKind::Ellipsis)
                                && matches!(self.peek_kind_at(1), TokenKind::RParen)
                            {
                                self.advance(); // ...
                                self.advance(); // )
                                expr = Expr::FirstClassCallable {
                                    target: Box::new(Expr::StaticAccess {
                                        class: Box::new(expr),
                                        member,
                                        span,
                                    }),
                                    span,
                                };
                            } else {
                                let args = self.parse_arg_list()?;
                                expr = Expr::StaticCall {
                                    class: Box::new(expr),
                                    method: member,
                                    args,
                                    span,
                                };
                            }
                        } else {
                            expr = Expr::StaticAccess {
                                class: Box::new(expr),
                                member,
                                span,
                            };
                        }
                    }
                }
                TokenKind::LParen => {
                    let span = self.advance().span;
                    if self.check(&TokenKind::Ellipsis)
                        && matches!(self.peek_kind_at(1), TokenKind::RParen)
                    {
                        self.advance();
                        self.advance();
                        expr = Expr::FirstClassCallable {
                            target: Box::new(expr),
                            span,
                        };
                    } else {
                        let args = self.parse_arg_list()?;
                        expr = Expr::Call {
                            callee: Box::new(expr),
                            args,
                            span,
                        };
                    }
                }
                TokenKind::PlusPlus => {
                    let span = self.advance().span;
                    expr = Expr::PostfixInc {
                        target: Box::new(expr),
                        is_dec: false,
                        span,
                    };
                }
                TokenKind::MinusMinus => {
                    let span = self.advance().span;
                    expr = Expr::PostfixInc {
                        target: Box::new(expr),
                        is_dec: true,
                        span,
                    };
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, TranspileError> {
        let span = self.current_span();
        match self.peek_kind().clone() {
            TokenKind::Int(v) => {
                self.advance();
                Ok(Expr::Int(v, span))
            }
            TokenKind::Float(v) => {
                self.advance();
                Ok(Expr::Float(v, span))
            }
            TokenKind::Str(v) => {
                self.advance();
                Ok(Expr::Str(v, span))
            }
            TokenKind::InterpStr(raw_parts) => {
                self.advance();
                let mut parts = Vec::with_capacity(raw_parts.len());
                for p in raw_parts {
                    match p {
                        InterpTokenPart::Lit(s) => parts.push(InterpPart::Lit(s)),
                        InterpTokenPart::Expr(src) => {
                            let sub_tokens = Lexer::new(&src).tokenize().map_err(|e| {
                                TranspileError::parse(
                                    format!("Invalid string interpolation `{src}`: {}", e.message),
                                    span,
                                )
                            })?;
                            let mut sub_parser = Parser::new(sub_tokens);
                            let expr = sub_parser.parse_expr().map_err(|e| {
                                TranspileError::parse(
                                    format!("Invalid string interpolation `{src}`: {}", e.message),
                                    span,
                                )
                            })?;
                            parts.push(InterpPart::Expr(expr));
                        }
                    }
                }
                Ok(Expr::InterpStr { parts, span })
            }
            TokenKind::True => {
                self.advance();
                Ok(Expr::Bool(true, span))
            }
            TokenKind::False => {
                self.advance();
                Ok(Expr::Bool(false, span))
            }
            TokenKind::Null => {
                self.advance();
                Ok(Expr::Null(span))
            }
            TokenKind::Var(name) => {
                self.advance();
                if name == "this" {
                    Ok(Expr::This(span))
                } else {
                    Ok(Expr::Var(name, span))
                }
            }
            TokenKind::SelfKw => {
                self.advance();
                Ok(Expr::SelfRef(span))
            }
            TokenKind::ParentKw => {
                self.advance();
                Ok(Expr::ParentRef(span))
            }
            TokenKind::Ident(name) => {
                self.advance();
                Ok(Expr::Ident(name, span))
            }
            TokenKind::Question => {
                self.advance();
                Ok(Expr::Placeholder(span))
            }
            TokenKind::LParen => {
                self.advance();
                let inner = self.parse_expr()?;
                self.expect(&TokenKind::RParen)?;
                Ok(inner)
            }
            TokenKind::LBracket => self.parse_array_literal(),
            TokenKind::Fn => self.parse_arrow_fn(),
            TokenKind::Function => self.parse_closure(),
            TokenKind::Match => self.parse_match_expr(),
            TokenKind::New => {
                self.advance();
                let class = self.expect_ident()?;
                let args = if self.match_kind(&TokenKind::LParen) {
                    self.parse_arg_list()?
                } else {
                    Vec::new()
                };
                Ok(Expr::New { class, args, span })
            }
            TokenKind::Eval => Err(TranspileError::unsupported(
                "`eval` is not supported in PhunGD",
                span,
            )),
            other => Err(TranspileError::parse(
                format!("Unexpected token in expression: {:?}", other),
                span,
            )),
        }
    }

    fn parse_array_literal(&mut self) -> Result<Expr, TranspileError> {
        let span = self.expect(&TokenKind::LBracket)?;
        let mut items = Vec::new();
        while !self.check(&TokenKind::RBracket) && !self.check(&TokenKind::Eof) {
            let first = self.parse_expr()?;
            if self.match_kind(&TokenKind::DoubleArrow) {
                let val = self.parse_expr()?;
                items.push(ArrayItem {
                    key: Some(first),
                    value: val,
                });
            } else {
                items.push(ArrayItem {
                    key: None,
                    value: first,
                });
            }
            if !self.match_kind(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RBracket)?;
        Ok(Expr::ArrayLit { items, span })
    }

    fn parse_arrow_fn(&mut self) -> Result<Expr, TranspileError> {
        let span = self.expect(&TokenKind::Fn)?;
        self.expect(&TokenKind::LParen)?;
        let params = self.parse_params()?;
        let return_type = if self.match_kind(&TokenKind::Colon) {
            Some(self.parse_type_expr()?)
        } else {
            None
        };
        self.expect(&TokenKind::DoubleArrow)?;
        let body = self.parse_expr()?;
        Ok(Expr::ArrowFn {
            params,
            return_type,
            body: Box::new(body),
            span,
        })
    }

    fn parse_closure(&mut self) -> Result<Expr, TranspileError> {
        let span = self.expect(&TokenKind::Function)?;
        self.expect(&TokenKind::LParen)?;
        let params = self.parse_params()?;
        // Optional `use ($a, $b)` clause — GDScript lambdas capture outer variables automatically
        if self.match_kind(&TokenKind::Use) {
            self.expect(&TokenKind::LParen)?;
            while !self.check(&TokenKind::RParen) && !self.check(&TokenKind::Eof) {
                if self.check(&TokenKind::BitAnd) {
                    return Err(TranspileError::unsupported(
                        "Capture-by-reference (`use (&$var)`) is not supported in PhunGD",
                        self.current_span(),
                    ));
                }
                let _ = self.expect_var()?;
                if !self.match_kind(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::RParen)?;
        }
        let return_type = if self.match_kind(&TokenKind::Colon) {
            Some(self.parse_type_expr()?)
        } else {
            None
        };
        let body = self.parse_block()?;
        Ok(Expr::Closure {
            params,
            return_type,
            body,
            span,
        })
    }

    fn parse_match_expr(&mut self) -> Result<Expr, TranspileError> {
        let span = self.expect(&TokenKind::Match)?;
        self.expect(&TokenKind::LParen)?;
        let subject = self.parse_expr()?;
        self.expect(&TokenKind::RParen)?;
        self.expect(&TokenKind::LBrace)?;

        let mut arms = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            let conds = if self.match_kind(&TokenKind::Default) {
                None
            } else {
                let mut cs = vec![self.parse_expr()?];
                while self.match_kind(&TokenKind::Comma) {
                    if self.check(&TokenKind::DoubleArrow) {
                        break;
                    }
                    cs.push(self.parse_expr()?);
                }
                Some(cs)
            };
            self.expect(&TokenKind::DoubleArrow)?;
            let body = self.parse_expr()?;
            arms.push(MatchArm { conds, body });
            if !self.match_kind(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RBrace)?;
        Ok(Expr::Match {
            subject: Box::new(subject),
            arms,
            span,
        })
    }

    fn parse_arg_list(&mut self) -> Result<Vec<Expr>, TranspileError> {
        let mut args = Vec::new();
        while !self.check(&TokenKind::RParen) && !self.check(&TokenKind::Eof) {
            if self.check(&TokenKind::Question)
                && matches!(self.peek_kind_at(1), TokenKind::Comma | TokenKind::RParen)
            {
                let sp = self.advance().span;
                args.push(Expr::Placeholder(sp));
            } else {
                args.push(self.parse_expr()?);
            }
            if !self.match_kind(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RParen)?;
        Ok(args)
    }

    // =========================================================================
    // Token Utilities
    // =========================================================================

    fn peek(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    fn peek_kind(&self) -> &TokenKind {
        &self.peek().kind
    }

    fn peek_kind_at(&self, offset: usize) -> &TokenKind {
        &self.tokens[(self.pos + offset).min(self.tokens.len() - 1)].kind
    }

    fn current_span(&self) -> Span {
        self.peek().span
    }

    fn advance(&mut self) -> &Token {
        let idx = self.pos.min(self.tokens.len() - 1);
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        &self.tokens[idx]
    }

    fn check(&self, kind: &TokenKind) -> bool {
        self.peek_kind() == kind
    }

    fn match_kind(&mut self, kind: &TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, kind: &TokenKind) -> Result<Span, TranspileError> {
        if self.check(kind) {
            Ok(self.advance().span)
        } else {
            Err(TranspileError::parse(
                format!("Expected {:?}, found {:?}", kind, self.peek_kind()),
                self.current_span(),
            ))
        }
    }

    fn expect_ident(&mut self) -> Result<String, TranspileError> {
        match self.peek_kind().clone() {
            TokenKind::Ident(s) => {
                self.advance();
                Ok(s)
            }
            other => Err(TranspileError::parse(
                format!("Expected identifier, found {:?}", other),
                self.current_span(),
            )),
        }
    }

    /// Member/method names in PHP can be semi-reserved keywords (e.g. `match`, `default`, `eval`, `fn`, `new`, `static`).
    fn expect_member_name(&mut self) -> Result<String, TranspileError> {
        let s = match self.peek_kind().clone() {
            TokenKind::Ident(s) => s,
            TokenKind::Match => "match".to_string(),
            TokenKind::Default => "default".to_string(),
            TokenKind::New => "new".to_string(),
            TokenKind::As => "as".to_string(),
            TokenKind::For => "for".to_string(),
            TokenKind::Foreach => "foreach".to_string(),
            TokenKind::While => "while".to_string(),
            TokenKind::If => "if".to_string(),
            TokenKind::ElseIf => "elseif".to_string(),
            TokenKind::Else => "else".to_string(),
            TokenKind::Return => "return".to_string(),
            TokenKind::Break => "break".to_string(),
            TokenKind::Continue => "continue".to_string(),
            TokenKind::True => "true".to_string(),
            TokenKind::False => "false".to_string(),
            TokenKind::Null => "null".to_string(),
            TokenKind::Const => "const".to_string(),
            TokenKind::Function => "function".to_string(),
            TokenKind::Fn => "fn".to_string(),
            TokenKind::Class => "class".to_string(),
            TokenKind::Trait => "trait".to_string(),
            TokenKind::Interface => "interface".to_string(),
            TokenKind::Implements => "implements".to_string(),
            TokenKind::InstanceOf => "instanceof".to_string(),
            TokenKind::Use => "use".to_string(),
            TokenKind::Enum => "enum".to_string(),
            TokenKind::Case => "case".to_string(),
            TokenKind::Extends => "extends".to_string(),
            TokenKind::Static => "static".to_string(),
            TokenKind::Public => "public".to_string(),
            TokenKind::Protected => "protected".to_string(),
            TokenKind::Private => "private".to_string(),
            TokenKind::Readonly => "readonly".to_string(),
            TokenKind::Final => "final".to_string(),
            TokenKind::Abstract => "abstract".to_string(),
            TokenKind::SelfKw => "self".to_string(),
            TokenKind::ParentKw => "parent".to_string(),
            TokenKind::Try => "try".to_string(),
            TokenKind::Catch => "catch".to_string(),
            TokenKind::Throw => "throw".to_string(),
            TokenKind::Yield => "yield".to_string(),
            TokenKind::Namespace => "namespace".to_string(),
            TokenKind::Eval => "eval".to_string(),
            other => {
                return Err(TranspileError::parse(
                    format!("Expected member name, found {:?}", other),
                    self.current_span(),
                ));
            }
        };
        self.advance();
        Ok(s)
    }

    fn expect_var(&mut self) -> Result<String, TranspileError> {
        match self.peek_kind().clone() {
            TokenKind::Var(s) => {
                self.advance();
                Ok(s)
            }
            other => Err(TranspileError::parse(
                format!("Expected variable `$name`, found {:?}", other),
                self.current_span(),
            )),
        }
    }

    fn take_doc_comments(&mut self) -> Option<PhpDoc> {
        let mut last = None;
        while let TokenKind::DocComment(raw) = self.peek_kind().clone() {
            self.advance();
            last = Some(PhpDoc::parse(&raw));
        }
        last
    }
}
