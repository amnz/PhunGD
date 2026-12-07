use std::collections::{HashMap, HashSet};

use crate::ast::{ClassMember, EnumBackingType, File, FileItem, TypeExpr};
use crate::error::TranspileError;
use crate::parse;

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

/// Cross-file symbol table holding top-level declarations (enums, interfaces, classes).
///
/// Designed to be populated across a project directory (CLI) or cached per-project
/// inside a Godot 4 GDExtension.
#[derive(Debug, Clone, Default)]
pub struct SymbolTable {
    pub enums: HashMap<String, EnumKind>,
    pub interfaces: HashMap<String, InterfaceInfo>,
    pub class_methods: HashMap<(String, String), TypeExpr>,
}

impl SymbolTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_enum(&mut self, name: impl Into<String>, kind: EnumKind) {
        self.enums.insert(name.into(), kind);
    }

    pub fn get_enum(&self, name: &str) -> Option<EnumKind> {
        self.enums.get(name).copied()
    }

    pub fn is_interface(&self, name: &str) -> bool {
        self.interfaces.contains_key(name)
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
            FileItem::Class(c) => {
                for member in &c.members {
                    if let ClassMember::Method(m) = member {
                        let ret = m
                            .doc
                            .as_ref()
                            .and_then(|d| d.return_type.clone())
                            .or_else(|| m.return_type.clone());
                        if let Some(t) = ret {
                            self.class_methods.insert((c.name.clone(), m.name.clone()), t);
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
