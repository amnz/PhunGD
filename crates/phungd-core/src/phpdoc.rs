use crate::ast::TypeExpr;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PhpDoc {
    pub var_types: Vec<(Option<String>, TypeExpr)>,
    pub param_types: Vec<(String, TypeExpr)>,
    pub return_type: Option<TypeExpr>,
}

impl PhpDoc {
    pub fn parse(raw: &str) -> Self {
        let mut doc = Self::default();
        for line in raw.lines() {
            let trimmed = line.trim().trim_start_matches('*').trim();
            if let Some(rest) = trimmed.strip_prefix("@var") {
                if rest.is_empty() || rest.starts_with(char::is_whitespace) {
                    let rest = rest.trim();
                    let mut p = TypeParser::new(rest);
                    if let Some(ty) = p.parse_type() {
                        p.skip_ws();
                        let var_name = p.parse_var_name();
                        doc.var_types.push((var_name, ty));
                    }
                }
            } else if let Some(rest) = trimmed.strip_prefix("@param") {
                if rest.is_empty() || rest.starts_with(char::is_whitespace) {
                    let rest = rest.trim();
                    let mut p = TypeParser::new(rest);
                    if let Some(ty) = p.parse_type() {
                        p.skip_ws();
                        if let Some(var_name) = p.parse_var_name() {
                            doc.param_types.push((var_name, ty));
                        }
                    }
                }
            } else if let Some(rest) = trimmed.strip_prefix("@return") {
                if rest.is_empty() || rest.starts_with(char::is_whitespace) {
                    let rest = rest.trim();
                    let mut p = TypeParser::new(rest);
                    if let Some(ty) = p.parse_type() {
                        doc.return_type = Some(ty);
                    }
                }
            }
        }
        doc
    }

    pub fn find_var(&self, name: &str) -> Option<&TypeExpr> {
        self.var_types
            .iter()
            .find(|(n, _)| n.as_deref() == Some(name))
            .or_else(|| self.var_types.iter().find(|(n, _)| n.is_none()))
            .map(|(_, ty)| ty)
    }

    pub fn find_param(&self, name: &str) -> Option<&TypeExpr> {
        self.param_types
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, ty)| ty)
    }
}

/// Parse a standalone type expression string (e.g. `string`, `?CellState`, `GDArray<int>`).
pub fn parse_type_expr(raw: &str) -> Option<TypeExpr> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut p = TypeParser::new(trimmed);
    let ty = p.parse_type()?;
    p.skip_ws();
    if p.pos == p.src.len() {
        Some(ty)
    } else {
        None
    }
}

struct TypeParser<'a> {
    src: &'a [u8],
    pos: usize,
}

impl<'a> TypeParser<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            src: s.as_bytes(),
            pos: 0,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if b.is_ascii_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_type(&mut self) -> Option<TypeExpr> {
        self.skip_ws();
        let first = self.parse_single_type()?;
        let mut union = vec![first];
        loop {
            let save = self.pos;
            self.skip_ws();
            if self.peek() == Some(b'|') {
                self.pos += 1;
                if let Some(next) = self.parse_single_type() {
                    union.push(next);
                } else {
                    self.pos = save;
                    break;
                }
            } else {
                self.pos = save;
                break;
            }
        }
        if union.len() == 1 {
            Some(union.pop().unwrap())
        } else {
            Some(TypeExpr::Union(union))
        }
    }

    fn parse_single_type(&mut self) -> Option<TypeExpr> {
        self.skip_ws();
        if self.peek() == Some(b'?') {
            self.pos += 1;
            let inner = self.parse_single_type()?;
            return Some(TypeExpr::Nullable(Box::new(inner)));
        }
        let name = self.parse_ident()?;
        self.skip_ws();
        if self.peek() == Some(b'<') {
            self.pos += 1;
            let mut args = Vec::new();
            loop {
                self.skip_ws();
                if self.peek() == Some(b'>') {
                    self.pos += 1;
                    break;
                }
                let arg = self.parse_type()?;
                args.push(arg);
                self.skip_ws();
                if self.peek() == Some(b',') {
                    self.pos += 1;
                } else if self.peek() == Some(b'>') {
                    self.pos += 1;
                    break;
                } else {
                    break;
                }
            }
            Some(TypeExpr::Generic { name, args })
        } else {
            Some(TypeExpr::Named(name))
        }
    }

    fn parse_ident(&mut self) -> Option<String> {
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b.is_ascii_alphanumeric() || b == b'_' || b == b'-' {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            None
        } else {
            Some(std::str::from_utf8(&self.src[start..self.pos]).unwrap().to_string())
        }
    }

    fn parse_var_name(&mut self) -> Option<String> {
        if self.peek() != Some(b'$') {
            return None;
        }
        self.pos += 1;
        self.parse_ident()
    }
}
