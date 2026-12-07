use std::collections::HashMap;

use crate::ast::{ClassMember, EnumBackingType, File, FileItem, TypeExpr};
use crate::error::TranspileError;
use crate::parse;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnumKind {
    Pure,
    Int,
    String,
}

/// Cross-file symbol table holding top-level declarations (enums, classes, method return types).
///
/// Designed to be populated across a project directory (CLI) or cached per-project
/// inside a Godot 4 GDExtension.
#[derive(Debug, Clone, Default)]
pub struct SymbolTable {
    pub enums: HashMap<String, EnumKind>,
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
