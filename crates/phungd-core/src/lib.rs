pub mod ast;
pub mod codegen;
pub mod error;
pub mod godot_api;
pub mod json;
pub mod lexer;
pub mod parser;
pub mod phpdoc;
pub mod symbols;
pub mod token;

use crate::ast::File;
use crate::codegen::Codegen;
use crate::error::TranspileError;
use crate::lexer::Lexer;
use crate::parser::Parser;
pub use crate::godot_api::{
    DEFAULT_STUB_CHUNK_BYTES, GodotApi, GodotTypeIndex, is_default_builtin_value_type,
    write_split_php_stubs,
};
pub use crate::symbols::{EnumKind, SymbolTable};

/// Parse PhunGD (`.phun`) source code into an AST.
pub fn parse(source: &str) -> Result<File, TranspileError> {
    let tokens = Lexer::new(source).tokenize()?;
    Parser::new(tokens).parse_file()
}

/// Transpile a single PhunGD (`.phun`) source string into Godot 4 GDScript (`.gd`).
pub fn transpile(source: &str) -> Result<String, TranspileError> {
    let ast = parse(source)?;
    Codegen::new().generate(&ast)
}

/// Transpile PhunGD (`.phun`) source code using a project-wide `SymbolTable`
/// so cross-file references (enums, interfaces, traits, Godot API types) resolve cleanly.
///
/// Designed to be shared seamlessly between `phungd-cli` and a future Godot 4 GDExtension crate.
pub fn transpile_with_symbols(
    source: &str,
    symbols: &SymbolTable,
) -> Result<String, TranspileError> {
    let ast = parse(source)?;
    Codegen::with_symbols(symbols).generate(&ast)
}
