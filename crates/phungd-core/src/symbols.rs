use std::collections::{HashMap, HashSet};

use crate::ast::{
    Attribute, ClassMember, EnumBackingType, Expr, File, FileItem, TraitDecl, TypeExpr, Visibility,
};
use crate::error::TranspileError;
use crate::godot_api::{GodotTypeIndex, is_default_builtin_value_type, parse_indexed_type};
use crate::parse;
use crate::phpdoc::parse_type_expr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnumKind {
    Pure,
    Int,
    String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterfaceMethodSig {
    pub name: String,
    pub is_static: bool,
    pub required_params: usize,
    pub total_params: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InterfaceInfo {
    pub extends: Vec<String>,
    pub methods: Vec<InterfaceMethodSig>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SignalParamInfo {
    pub name: String,
    pub ty: Option<TypeExpr>,
    pub default: Option<Expr>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SignalSig {
    pub params: Vec<SignalParamInfo>,
    pub is_method_decl: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemberAccessInfo {
    pub visibility: Visibility,
    pub set_visibility: Option<Visibility>,
    pub is_readonly: bool,
    pub is_property: bool,
}

/// Cross-file symbol table holding top-level declarations (enums, interfaces, traits, classes, visibility).
///
/// Designed to be populated across a project directory (CLI) or cached per-project
/// inside a Godot 4 GDExtension.
#[derive(Debug, Clone, Default)]
pub struct SymbolTable {
    pub enums: HashMap<String, EnumKind>,
    pub interfaces: HashMap<String, InterfaceInfo>,
    pub traits: HashMap<String, TraitDecl>,
    pub class_parents: HashMap<String, String>,
    pub class_traits: HashMap<String, Vec<String>>,
    pub class_methods: HashMap<(String, String), TypeExpr>,
    pub class_props: HashMap<(String, String), TypeExpr>,
    pub class_consts: HashMap<(String, String), TypeExpr>,
    pub class_signals: HashMap<(String, String), SignalSig>,
    pub class_members: HashMap<(String, String), MemberAccessInfo>,
    pub utility_functions: HashMap<String, TypeExpr>,
    pub builtin_classes: HashSet<String>,
}

impl SymbolTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// Populate Godot engine classes, inheritance, properties, methods, and utility function
    /// return types from a `GodotTypeIndex` (generated from `godot --dump-extension-api`).
    pub fn load_godot_type_index(&mut self, index: &GodotTypeIndex) {
        for bc in &index.builtin_classes {
            self.builtin_classes.insert(bc.clone());
        }
        for (child, parent) in &index.parents {
            self.class_parents
                .entry(child.clone())
                .or_insert_with(|| parent.clone());
        }
        for (name, ty) in &index.utilities {
            self.utility_functions
                .entry(name.clone())
                .or_insert_with(|| parse_indexed_type(ty));
        }
        for (cls, pmap) in &index.props {
            for (pn, pt) in pmap {
                self.class_props
                    .entry((cls.clone(), pn.clone()))
                    .or_insert_with(|| parse_indexed_type(pt));
            }
        }
        for (cls, mmap) in &index.methods {
            for (mn, mt) in mmap {
                self.class_methods
                    .entry((cls.clone(), mn.clone()))
                    .or_insert_with(|| parse_indexed_type(mt));
            }
        }
    }

    pub fn register_enum(&mut self, name: impl Into<String>, kind: EnumKind) {
        self.enums.insert(name.into(), kind);
    }

    pub fn get_enum(&self, name: &str) -> Option<EnumKind> {
        self.enums.get(name).copied()
    }

    pub fn is_builtin_value_type(&self, name: &str) -> bool {
        self.builtin_classes.contains(name) || is_default_builtin_value_type(name)
    }

    pub fn is_interface(&self, name: &str) -> bool {
        self.interfaces.contains_key(name)
    }

    pub fn get_trait(&self, name: &str) -> Option<&TraitDecl> {
        self.traits.get(name)
    }

    pub fn is_subclass_of(&self, child: &str, ancestor: &str) -> bool {
        if child == ancestor {
            return true;
        }
        let mut cur = child;
        let mut seen = HashSet::new();
        while let Some(parent) = self.class_parents.get(cur) {
            if !seen.insert(cur) {
                break;
            }
            if parent == ancestor {
                return true;
            }
            cur = parent.as_str();
        }
        false
    }

    pub fn lookup_member_access(&self, class: &str, member: &str) -> Option<MemberAccessInfo> {
        let mut visited = HashSet::new();
        self.lookup_member_access_rec(class, member, &mut visited)
    }

    fn lookup_member_access_rec(
        &self,
        owner: &str,
        member: &str,
        visited: &mut HashSet<String>,
    ) -> Option<MemberAccessInfo> {
        if !visited.insert(owner.to_string()) {
            return None;
        }
        if let Some(info) = self.class_members.get(&(owner.to_string(), member.to_string())) {
            return Some(*info);
        }
        if let Some(used_traits) = self.class_traits.get(owner) {
            for t in used_traits {
                if let Some(info) = self.lookup_member_access_rec(t, member, visited) {
                    return Some(info);
                }
            }
        }
        if let Some(parent) = self.class_parents.get(owner) {
            return self.lookup_member_access_rec(parent, member, visited);
        }
        None
    }

    pub fn lookup_method_return(&self, class: &str, method: &str) -> Option<TypeExpr> {
        let mut visited = HashSet::new();
        self.lookup_method_return_rec(class, method, &mut visited)
    }

    fn lookup_method_return_rec(
        &self,
        owner: &str,
        method: &str,
        visited: &mut HashSet<String>,
    ) -> Option<TypeExpr> {
        if !visited.insert(owner.to_string()) {
            return None;
        }
        if let Some(ty) = self.class_methods.get(&(owner.to_string(), method.to_string())) {
            return Some(ty.clone());
        }
        if let Some(used_traits) = self.class_traits.get(owner) {
            for t in used_traits {
                if let Some(ty) = self.lookup_method_return_rec(t, method, visited) {
                    return Some(ty);
                }
            }
        }
        if let Some(parent) = self.class_parents.get(owner) {
            return self.lookup_method_return_rec(parent, method, visited);
        }
        None
    }

    pub fn lookup_prop_type(&self, class: &str, prop: &str) -> Option<TypeExpr> {
        let mut visited = HashSet::new();
        self.lookup_prop_type_rec(class, prop, &mut visited)
    }

    fn lookup_prop_type_rec(
        &self,
        owner: &str,
        prop: &str,
        visited: &mut HashSet<String>,
    ) -> Option<TypeExpr> {
        if !visited.insert(owner.to_string()) {
            return None;
        }
        if let Some(ty) = self.class_props.get(&(owner.to_string(), prop.to_string())) {
            return Some(ty.clone());
        }
        if let Some(used_traits) = self.class_traits.get(owner) {
            for t in used_traits {
                if let Some(ty) = self.lookup_prop_type_rec(t, prop, visited) {
                    return Some(ty);
                }
            }
        }
        if let Some(parent) = self.class_parents.get(owner) {
            return self.lookup_prop_type_rec(parent, prop, visited);
        }
        None
    }

    pub fn lookup_const_type(&self, class: &str, name: &str) -> Option<TypeExpr> {
        let mut visited = HashSet::new();
        self.lookup_const_type_rec(class, name, &mut visited)
    }

    pub fn lookup_signal(&self, class: &str, name: &str) -> Option<SignalSig> {
        let mut visited = HashSet::new();
        self.lookup_signal_rec(class, name, &mut visited)
    }

    fn lookup_signal_rec(
        &self,
        owner: &str,
        name: &str,
        visited: &mut HashSet<String>,
    ) -> Option<SignalSig> {
        if !visited.insert(owner.to_string()) {
            return None;
        }
        if let Some(sig) = self.class_signals.get(&(owner.to_string(), name.to_string())) {
            return Some(sig.clone());
        }
        if let Some(used_traits) = self.class_traits.get(owner) {
            for t in used_traits {
                if let Some(sig) = self.lookup_signal_rec(t, name, visited) {
                    return Some(sig);
                }
            }
        }
        if let Some(parent) = self.class_parents.get(owner) {
            return self.lookup_signal_rec(parent, name, visited);
        }
        None
    }

    fn lookup_const_type_rec(
        &self,
        owner: &str,
        name: &str,
        visited: &mut HashSet<String>,
    ) -> Option<TypeExpr> {
        if !visited.insert(owner.to_string()) {
            return None;
        }
        if let Some(ty) = self.class_consts.get(&(owner.to_string(), name.to_string())) {
            return Some(ty.clone());
        }
        if let Some(used_traits) = self.class_traits.get(owner) {
            for t in used_traits {
                if let Some(ty) = self.lookup_const_type_rec(t, name, visited) {
                    return Some(ty);
                }
            }
        }
        if let Some(parent) = self.class_parents.get(owner) {
            return self.lookup_const_type_rec(parent, name, visited);
        }
        None
    }

    /// Collect all required methods for an interface, recursively including extended interfaces.
    pub fn all_interface_methods(&self, name: &str) -> Vec<InterfaceMethodSig> {
        let mut visited = HashSet::new();
        let mut methods = Vec::new();
        self.collect_interface_methods(name, &mut visited, &mut methods);
        methods
    }

    fn collect_interface_methods(
        &self,
        name: &str,
        visited: &mut HashSet<String>,
        out: &mut Vec<InterfaceMethodSig>,
    ) {
        if !visited.insert(name.to_string()) {
            return;
        }
        if let Some(info) = self.interfaces.get(name) {
            for parent in &info.extends {
                self.collect_interface_methods(parent, visited, out);
            }
            for m in &info.methods {
                if !out.iter().any(|existing| existing.name == m.name) {
                    out.push(m.clone());
                }
            }
        }
    }

    pub fn register_file(&mut self, file: &File) {
        match &file.item {
            FileItem::Enum(e) => {
                let kind = match e.backing_type {
                    None => EnumKind::Pure,
                    Some(EnumBackingType::Int) => EnumKind::Int,
                    Some(EnumBackingType::String) => EnumKind::String,
                };
                self.enums.insert(e.name.clone(), kind);
                for m in &e.methods {
                    let ret = m
                        .doc
                        .as_ref()
                        .and_then(|d| d.return_type.clone())
                        .or_else(|| m.return_type.clone());
                    if let Some(t) = ret {
                        self.class_methods.insert((e.name.clone(), m.name.clone()), t);
                    }
                    self.class_members.insert(
                        (e.name.clone(), m.name.clone()),
                        MemberAccessInfo {
                            visibility: m.visibility,
                            set_visibility: None,
                            is_readonly: false,
                            is_property: false,
                        },
                    );
                }
            }
            FileItem::Interface(iface) => {
                let mut methods = Vec::new();
                for m in &iface.methods {
                    let required_params = m.params.iter().filter(|p| p.default.is_none()).count();
                    let total_params = m.params.len();
                    methods.push(InterfaceMethodSig {
                        name: m.name.clone(),
                        is_static: m.is_static,
                        required_params,
                        total_params,
                    });
                    let ret = m
                        .doc
                        .as_ref()
                        .and_then(|d| d.return_type.clone())
                        .or_else(|| m.return_type.clone());
                    if let Some(t) = ret {
                        self.class_methods
                            .insert((iface.name.clone(), m.name.clone()), t);
                    }
                }
                self.interfaces.insert(
                    iface.name.clone(),
                    InterfaceInfo {
                        extends: iface.extends.clone(),
                        methods,
                    },
                );
            }
            FileItem::Trait(t) => {
                self.traits.insert(t.name.clone(), t.clone());
                self.register_members(&t.name, &t.members);
            }
            FileItem::Class(c) => {
                if let Some(parent) = &c.parent {
                    self.class_parents.insert(c.name.clone(), parent.clone());
                }
                self.register_members(&c.name, &c.members);
            }
        }
    }

    fn register_members(&mut self, owner_name: &str, members: &[ClassMember]) {
        for member in members {
            match member {
                ClassMember::TraitUse(tu) => {
                    self.class_traits
                        .entry(owner_name.to_string())
                        .or_default()
                        .extend(tu.traits.iter().cloned());
                }
                ClassMember::Const(cn) => {
                    let init_expr = cn
                        .attributes
                        .iter()
                        .find(|a| a.name == "Init")
                        .and_then(|a| a.args.first())
                        .or(cn.value.as_ref());
                    let doc_ty = cn.doc.as_ref().and_then(|d| d.find_var(&cn.name)).cloned();
                    let explicit_non_array = cn
                        .ty
                        .as_ref()
                        .filter(|t| !matches!(t, TypeExpr::Named(n) if n == "array"))
                        .cloned();
                    let ty = doc_ty
                        .or(explicit_non_array)
                        .or_else(|| init_expr.and_then(infer_simple_const_expr_type));
                    if let Some(t) = ty {
                        self.class_consts
                            .insert((owner_name.to_string(), cn.name.clone()), t);
                    }
                    self.class_members.insert(
                        (owner_name.to_string(), cn.name.clone()),
                        MemberAccessInfo {
                            visibility: cn.visibility,
                            set_visibility: None,
                            is_readonly: true,
                            is_property: false,
                        },
                    );
                }
                ClassMember::Property(p) => {
                    if let Some(sig_attr) = p.attributes.iter().find(|a| a.name == "Signal") {
                        self.class_props.insert(
                            (owner_name.to_string(), p.name.clone()),
                            TypeExpr::Named("Signal".to_string()),
                        );
                        if let Ok(params) = parse_signal_attr_params(sig_attr) {
                            self.class_signals.insert(
                                (owner_name.to_string(), p.name.clone()),
                                SignalSig {
                                    params,
                                    is_method_decl: false,
                                },
                            );
                        }
                    } else {
                        let ty = p
                            .doc
                            .as_ref()
                            .and_then(|d| d.find_var(&p.name).cloned())
                            .or_else(|| p.ty.clone());
                        if let Some(t) = ty {
                            self.class_props
                                .insert((owner_name.to_string(), p.name.clone()), t);
                        }
                    }
                    self.class_members.insert(
                        (owner_name.to_string(), p.name.clone()),
                        MemberAccessInfo {
                            visibility: p.visibility,
                            set_visibility: p.set_visibility,
                            is_readonly: p.is_readonly,
                            is_property: true,
                        },
                    );
                }
                ClassMember::Method(m) => {
                    if m.attributes.iter().any(|a| a.name == "Signal") {
                        let params = m
                            .params
                            .iter()
                            .map(|p| {
                                let ty = m
                                    .doc
                                    .as_ref()
                                    .and_then(|d| d.find_param(&p.name).cloned())
                                    .or_else(|| p.ty.clone());
                                SignalParamInfo {
                                    name: p.name.clone(),
                                    ty,
                                    default: p.default.clone(),
                                }
                            })
                            .collect();
                        self.class_signals.insert(
                            (owner_name.to_string(), m.name.clone()),
                            SignalSig {
                                params,
                                is_method_decl: true,
                            },
                        );
                    }
                    let ret = m
                        .doc
                        .as_ref()
                        .and_then(|d| d.return_type.clone())
                        .or_else(|| m.return_type.clone());
                    if let Some(t) = ret {
                        self.class_methods
                            .insert((owner_name.to_string(), m.name.clone()), t);
                    }
                    self.class_members.insert(
                        (owner_name.to_string(), m.name.clone()),
                        MemberAccessInfo {
                            visibility: m.visibility,
                            set_visibility: None,
                            is_readonly: false,
                            is_property: false,
                        },
                    );
                    if m.name == "__construct" {
                        for p in &m.params {
                            if let Some(vis) = p.visibility {
                                if let Some(t) = &p.ty {
                                    self.class_props
                                        .insert((owner_name.to_string(), p.name.clone()), t.clone());
                                }
                                self.class_members.insert(
                                    (owner_name.to_string(), p.name.clone()),
                                    MemberAccessInfo {
                                        visibility: vis,
                                        set_visibility: p.set_visibility,
                                        is_readonly: p.is_readonly,
                                        is_property: true,
                                    },
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn register_source(&mut self, source: &str) -> Result<(), TranspileError> {
        let file = parse(source)?;
        self.register_file(&file);
        Ok(())
    }
}

/// Parse parameter specifications from a `#[Signal(...)]` attribute on a property.
///
/// Supported forms:
/// - `#[Signal]` (no parameters)
/// - `#[Signal('sfx_name: string', 'pitch_jitter: float')]` or `#[Signal('payload')]`
/// - `#[Signal(['sfx_name' => 'string', 'pitch_jitter' => 'float'])]`
pub fn parse_signal_attr_params(attr: &Attribute) -> Result<Vec<SignalParamInfo>, TranspileError> {
    if attr.args.is_empty() {
        return Ok(Vec::new());
    }

    let mut params = Vec::new();
    if attr.args.len() == 1 {
        if let Expr::ArrayLit { items, .. } = &attr.args[0] {
            for item in items {
                match (&item.key, &item.value) {
                    (Some(Expr::Str(name_raw, sp)), Expr::Str(ty_raw, ty_sp)) => {
                        let name = normalize_signal_param_name(name_raw, *sp)?;
                        let ty = parse_signal_param_type(ty_raw, *ty_sp)?;
                        params.push(SignalParamInfo {
                            name,
                            ty,
                            default: None,
                        });
                    }
                    (None, Expr::Str(spec, sp)) => {
                        params.push(parse_signal_param_spec(spec, *sp)?);
                    }
                    _ => {
                        return Err(TranspileError::codegen(
                            "Invalid `#[Signal([...])]` parameter entry; expected `'name' => 'type'` or `'name: type'`",
                            Some(attr.span),
                        ));
                    }
                }
            }
            return Ok(params);
        }
    }

    for arg in &attr.args {
        if let Expr::Str(spec, sp) = arg {
            params.push(parse_signal_param_spec(spec, *sp)?);
        } else {
            return Err(TranspileError::codegen(
                "Invalid `#[Signal(...)]` argument; expected string parameter spec like `'arg: type'` or an array map `['arg' => 'type']`",
                Some(attr.span),
            ));
        }
    }

    Ok(params)
}

fn parse_signal_param_spec(
    spec: &str,
    span: crate::error::Span,
) -> Result<SignalParamInfo, TranspileError> {
    let trimmed = spec.trim();
    if let Some((name_part, ty_part)) = trimmed.split_once(':') {
        let name = normalize_signal_param_name(name_part, span)?;
        let ty = parse_signal_param_type(ty_part, span)?;
        Ok(SignalParamInfo {
            name,
            ty,
            default: None,
        })
    } else {
        let name = normalize_signal_param_name(trimmed, span)?;
        Ok(SignalParamInfo {
            name,
            ty: None,
            default: None,
        })
    }
}

fn normalize_signal_param_name(
    raw: &str,
    span: crate::error::Span,
) -> Result<String, TranspileError> {
    let name = raw.trim().trim_start_matches('$');
    let mut chars = name.chars();
    let valid = match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {
            chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        }
        _ => false,
    };
    if !valid {
        return Err(TranspileError::codegen(
            format!("Invalid `#[Signal]` parameter name `{raw}`"),
            Some(span),
        ));
    }
    Ok(name.to_string())
}

fn parse_signal_param_type(
    raw: &str,
    span: crate::error::Span,
) -> Result<Option<TypeExpr>, TranspileError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "mixed" {
        return Ok(None);
    }
    let Some(ty) = parse_type_expr(trimmed) else {
        return Err(TranspileError::codegen(
            format!("Invalid `#[Signal]` parameter type `{raw}`"),
            Some(span),
        ));
    };
    Ok(Some(ty))
}

fn infer_simple_const_expr_type(expr: &Expr) -> Option<TypeExpr> {
    match expr {
        Expr::Int(_, _) => Some(TypeExpr::Named("int".to_string())),
        Expr::Float(_, _) => Some(TypeExpr::Named("float".to_string())),
        Expr::Str(_, _) => Some(TypeExpr::Named("string".to_string())),
        Expr::Bool(_, _) => Some(TypeExpr::Named("bool".to_string())),
        Expr::New { class, .. } => Some(TypeExpr::Named(class.clone())),
        Expr::Call { callee, .. } => {
            if let Expr::Ident(name, _) = callee.as_ref() {
                if is_default_builtin_value_type(name) {
                    return Some(TypeExpr::Named(name.clone()));
                }
            }
            None
        }
        Expr::ArrayLit { items, .. } if !items.is_empty() && items.iter().all(|i| i.key.is_none()) => {
            let first = infer_simple_const_expr_type(&items[0].value)?;
            if items
                .iter()
                .skip(1)
                .all(|i| infer_simple_const_expr_type(&i.value).as_ref() == Some(&first))
            {
                Some(TypeExpr::Generic {
                    name: "GDArray".to_string(),
                    args: vec![first],
                })
            } else {
                Some(TypeExpr::Named("GDArray".to_string()))
            }
        }
        _ => None,
    }
}
