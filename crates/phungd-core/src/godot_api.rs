//! Godot 4 `extension_api.json` parser, PHP stub generator (`godot_stubs.php`),
//! and compact type cache (`godot_api_types.json`) for automatic local variable type inference.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::ast::TypeExpr;
use crate::json::{JsonValue, escape_json_str, parse_json};

#[derive(Debug, Clone, Default)]
pub struct GodotMethodInfo {
    pub name: String,
    pub is_static: bool,
    pub is_vararg: bool,
    pub args: Vec<GodotArgInfo>,
    pub return_type: Option<String>, // Raw Godot type name, None for void
}

#[derive(Debug, Clone)]
pub struct GodotArgInfo {
    pub name: String,
    pub ty: String,
    pub has_default: bool,
}

#[derive(Debug, Clone, Default)]
pub struct GodotClassInfo {
    pub name: String,
    pub inherits: Option<String>,
    pub is_singleton: bool,
    pub is_builtin: bool,
    pub constants: Vec<(String, i64)>,
    pub props: Vec<(String, String)>, // (name, godot_type)
    pub methods: Vec<GodotMethodInfo>,
}

/// Full metadata parsed from `extension_api.json` (used both for PHP stub generation
/// and for exporting compact type info to `SymbolTable`).
#[derive(Debug, Clone, Default)]
pub struct GodotApi {
    pub godot_version: String,
    pub global_constants: Vec<(String, i64)>,
    pub utility_functions: Vec<GodotMethodInfo>,
    pub classes: Vec<GodotClassInfo>,
}

/// Lightweight type-only index loaded at transpile time (`godot_api_types.json`).
#[derive(Debug, Clone, Default)]
pub struct GodotTypeIndex {
    pub godot_version: String,
    pub parents: BTreeMap<String, String>,
    pub methods: BTreeMap<String, BTreeMap<String, String>>,
    pub props: BTreeMap<String, BTreeMap<String, String>>,
    pub utilities: BTreeMap<String, String>,
}

impl GodotApi {
    /// Parse Godot's `extension_api.json` (produced by `godot --headless --dump-extension-api`).
    pub fn from_extension_api_json(json_str: &str) -> Result<Self, String> {
        let root = parse_json(json_str)?;
        let mut api = GodotApi::default();

        if let Some(header) = root.get("header") {
            api.godot_version = header
                .get("version_full_name")
                .and_then(|v| v.as_str())
                .unwrap_or("Godot 4")
                .to_string();
        }

        // Singletons map (e.g. Time, Input, Engine, OS -> static methods in PHP stubs)
        let mut singletons: HashSet<String> = HashSet::new();
        if let Some(arr) = root.get("singletons").and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(ty) = item.get("type").and_then(|v| v.as_str()) {
                    singletons.insert(ty.to_string());
                }
                if let Some(name) = item.get("name").and_then(|v| v.as_str()) {
                    singletons.insert(name.to_string());
                }
            }
        }

        // Global constants & global enums
        let mut seen_global_consts: HashSet<String> = HashSet::new();
        if let Some(arr) = root.get("global_constants").and_then(|v| v.as_array()) {
            for c in arr {
                if let (Some(name), Some(val)) = (
                    c.get("name").and_then(|v| v.as_str()),
                    c.get("value").and_then(|v| v.as_i64()),
                ) {
                    if seen_global_consts.insert(name.to_string()) {
                        api.global_constants.push((name.to_string(), val));
                    }
                }
            }
        }
        if let Some(enums) = root.get("global_enums").and_then(|v| v.as_array()) {
            for en in enums {
                if let Some(values) = en.get("values").and_then(|v| v.as_array()) {
                    for val_obj in values {
                        if let (Some(name), Some(val)) = (
                            val_obj.get("name").and_then(|v| v.as_str()),
                            val_obj.get("value").and_then(|v| v.as_i64()),
                        ) {
                            if seen_global_consts.insert(name.to_string()) {
                                api.global_constants.push((name.to_string(), val));
                            }
                        }
                    }
                }
            }
        }

        // Utility functions (typeof, lerpf, clampf, maxf, print_rich, ...)
        if let Some(arr) = root.get("utility_functions").and_then(|v| v.as_array()) {
            for u in arr {
                let Some(name) = u.get("name").and_then(|v| v.as_str()) else {
                    continue;
                };
                let return_type = u
                    .get("return_type")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                let is_vararg = u.get("is_vararg").and_then(|v| v.as_bool()).unwrap_or(false);
                let args = parse_args(u.get("arguments"));
                api.utility_functions.push(GodotMethodInfo {
                    name: name.to_string(),
                    is_static: false,
                    is_vararg,
                    args,
                    return_type,
                });
            }
        }

        // Builtin classes (Vector2, Color, Rect2, PackedStringArray, ...)
        if let Some(arr) = root.get("builtin_classes").and_then(|v| v.as_array()) {
            for bc in arr {
                let Some(name) = bc.get("name").and_then(|v| v.as_str()) else {
                    continue;
                };
                if is_skipped_builtin_class(name) {
                    continue;
                }
                let mut info = GodotClassInfo {
                    name: name.to_string(),
                    inherits: if name.starts_with("Packed") && name.ends_with("Array") {
                        Some("GDArray".to_string())
                    } else {
                        None
                    },
                    is_singleton: false,
                    is_builtin: true,
                    constants: Vec::new(),
                    props: Vec::new(),
                    methods: Vec::new(),
                };
                if let Some(members) = bc.get("members").and_then(|v| v.as_array()) {
                    for m in members {
                        if let (Some(mn), Some(mt)) = (
                            m.get("name").and_then(|v| v.as_str()),
                            m.get("type").and_then(|v| v.as_str()),
                        ) {
                            info.props.push((mn.to_string(), mt.to_string()));
                        }
                    }
                }
                if let Some(methods) = bc.get("methods").and_then(|v| v.as_array()) {
                    for m in methods {
                        let Some(mn) = m.get("name").and_then(|v| v.as_str()) else {
                            continue;
                        };
                        let is_static = m.get("is_static").and_then(|v| v.as_bool()).unwrap_or(false);
                        let is_vararg = m.get("is_vararg").and_then(|v| v.as_bool()).unwrap_or(false);
                        let return_type = m
                            .get("return_type")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string());
                        let args = parse_args(m.get("arguments"));
                        info.methods.push(GodotMethodInfo {
                            name: mn.to_string(),
                            is_static,
                            is_vararg,
                            args,
                            return_type,
                        });
                    }
                }
                api.classes.push(info);
            }
        }

        // Engine classes (Object, RefCounted, Node, FileAccess, Time, JSON, ...)
        if let Some(arr) = root.get("classes").and_then(|v| v.as_array()) {
            for cls in arr {
                let Some(name) = cls.get("name").and_then(|v| v.as_str()) else {
                    continue;
                };
                let inherits = cls
                    .get("inherits")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                let is_singleton = singletons.contains(name);

                let mut info = GodotClassInfo {
                    name: name.to_string(),
                    inherits,
                    is_singleton,
                    is_builtin: false,
                    constants: Vec::new(),
                    props: Vec::new(),
                    methods: Vec::new(),
                };

                let mut seen_consts = HashSet::new();
                if let Some(consts) = cls.get("constants").and_then(|v| v.as_array()) {
                    for c in consts {
                        if let (Some(cn), Some(cv)) = (
                            c.get("name").and_then(|v| v.as_str()),
                            c.get("value").and_then(|v| v.as_i64()),
                        ) {
                            if seen_consts.insert(cn.to_string()) {
                                info.constants.push((cn.to_string(), cv));
                            }
                        }
                    }
                }
                if let Some(enums) = cls.get("enums").and_then(|v| v.as_array()) {
                    for en in enums {
                        if let Some(vals) = en.get("values").and_then(|v| v.as_array()) {
                            for v in vals {
                                if let (Some(cn), Some(cv)) = (
                                    v.get("name").and_then(|x| x.as_str()),
                                    v.get("value").and_then(|x| x.as_i64()),
                                ) {
                                    if seen_consts.insert(cn.to_string()) {
                                        info.constants.push((cn.to_string(), cv));
                                    }
                                }
                            }
                        }
                    }
                }

                let mut seen_props = HashSet::new();
                if let Some(props) = cls.get("properties").and_then(|v| v.as_array()) {
                    for p in props {
                        if let (Some(pn), Some(pt)) = (
                            p.get("name").and_then(|v| v.as_str()),
                            p.get("type").and_then(|v| v.as_str()),
                        ) {
                            if is_valid_php_ident(pn) && seen_props.insert(pn.to_string()) {
                                info.props.push((pn.to_string(), pt.to_string()));
                            }
                        }
                    }
                }

                let mut seen_methods = HashSet::new();
                if let Some(methods) = cls.get("methods").and_then(|v| v.as_array()) {
                    for m in methods {
                        let Some(mn) = m.get("name").and_then(|v| v.as_str()) else {
                            continue;
                        };
                        if !is_valid_php_ident(mn) || !seen_methods.insert(mn.to_string()) {
                            continue;
                        }
                        let is_static =
                            m.get("is_static").and_then(|v| v.as_bool()).unwrap_or(false)
                                || is_singleton;
                        let is_vararg = m.get("is_vararg").and_then(|v| v.as_bool()).unwrap_or(false);
                        let return_type = m
                            .get("return_value")
                            .and_then(|rv| rv.get("type"))
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string());
                        let args = parse_args(m.get("arguments"));
                        info.methods.push(GodotMethodInfo {
                            name: mn.to_string(),
                            is_static,
                            is_vararg,
                            args,
                            return_type,
                        });
                    }
                }

                api.classes.push(info);
            }
        }

        Ok(api)
    }

    /// Build a compact `GodotTypeIndex` suitable for fast loading during transpilation.
    pub fn to_type_index(&self) -> GodotTypeIndex {
        let mut idx = GodotTypeIndex {
            godot_version: self.godot_version.clone(),
            parents: BTreeMap::new(),
            methods: BTreeMap::new(),
            props: BTreeMap::new(),
            utilities: BTreeMap::new(),
        };

        for u in &self.utility_functions {
            if let Some(ref rt) = u.return_type {
                if let Some(mapped) = normalize_godot_type_for_phungd(rt) {
                    idx.utilities.insert(u.name.clone(), mapped);
                }
            }
        }

        for cls in &self.classes {
            let cls_name = php_class_name(&cls.name).to_string();
            if let Some(ref parent) = cls.inherits {
                idx.parents
                    .insert(cls_name.clone(), php_class_name(parent).to_string());
            }

            let mut m_map = BTreeMap::new();
            for m in &cls.methods {
                if let Some(ref rt) = m.return_type {
                    if let Some(mapped) = normalize_godot_type_for_phungd(rt) {
                        m_map.insert(m.name.clone(), mapped);
                    }
                }
            }
            if !m_map.is_empty() {
                idx.methods.insert(cls_name.clone(), m_map);
            }

            let mut p_map = BTreeMap::new();
            for (pn, pt) in &cls.props {
                if let Some(mapped) = normalize_godot_type_for_phungd(pt) {
                    p_map.insert(pn.clone(), mapped);
                }
            }
            if !p_map.is_empty() {
                idx.props.insert(cls_name, p_map);
            }
        }

        idx
    }

    /// Generate complete Intelephense / PHPStan stubs (`stubs/godot_stubs.php`).
    pub fn generate_php_stubs(&self) -> String {
        let mut out = String::with_capacity(2 * 1024 * 1024);
        out.push_str("<?php\n\n");
        out.push_str(&format!(
            "/**\n * Auto-generated Godot 4 API stubs for PhunGD (source: {}).\n * Do not edit manually; regenerate with `phungd gen-stubs --from-godot`.\n */\n\n",
            self.godot_version
        ));

        // 1. Global constants & enums
        out.push_str("// === Global Constants & Enums ===\n");
        for (name, val) in &self.global_constants {
            if is_valid_php_ident(name) && !is_php_builtin_const(name) {
                out.push_str(&format!("const {name} = {val};\n"));
            }
        }
        out.push('\n');

        // 2. Utility functions (skipping PHP built-ins / reserved keywords like `print`, `abs`, `str`)
        out.push_str("// === Godot Utility Functions ===\n");
        for u in &self.utility_functions {
            if !is_valid_php_ident(&u.name) || is_php_builtin_or_reserved_fn(&u.name) {
                continue;
            }
            let params = format_php_stub_params(&u.args, u.is_vararg);
            let ret = format_php_return_type(u.return_type.as_deref());
            out.push_str(&format!("function {}({params}): {ret} {{}}\n", u.name));
        }
        out.push('\n');

        // Build parent lookup to avoid incompatible PHP method/property redeclarations across inheritance
        let mut parent_map: HashMap<&str, &str> = HashMap::new();
        let mut class_methods_map: HashMap<&str, HashSet<&str>> = HashMap::new();
        let mut class_props_map: HashMap<&str, HashSet<&str>> = HashMap::new();
        for cls in &self.classes {
            if let Some(ref p) = cls.inherits {
                parent_map.insert(cls.name.as_str(), p.as_str());
            }
            class_methods_map.insert(
                cls.name.as_str(),
                cls.methods.iter().map(|m| m.name.as_str()).collect(),
            );
            class_props_map.insert(
                cls.name.as_str(),
                cls.props.iter().map(|(n, _)| n.as_str()).collect(),
            );
        }

        // 3. Builtin & Engine classes
        out.push_str("// === Godot Builtin & Engine Classes ===\n");
        for cls in &self.classes {
            let cname = php_class_name(&cls.name);
            if let Some(ref parent) = cls.inherits {
                let pname = php_class_name(parent);
                out.push_str(&format!("class {cname} extends {pname} {{\n"));
            } else {
                out.push_str(&format!("class {cname} {{\n"));
            }

            for (cn, cv) in &cls.constants {
                if is_valid_php_ident(cn) {
                    out.push_str(&format!("    public const int {cn} = {cv};\n"));
                }
            }

            // Collect ancestor property/method names so child stubs don't trigger PHP LSP mismatch warnings
            let ancestor_props = collect_ancestor_names(&cls.name, &parent_map, &class_props_map);
            let ancestor_methods = collect_ancestor_names(&cls.name, &parent_map, &class_methods_map);

            for (pn, pt) in &cls.props {
                if ancestor_props.contains(pn.as_str()) {
                    continue;
                }
                let php_ty = format_php_prop_type(pt);
                out.push_str(&format!("    public {php_ty} ${pn};\n"));
            }

            for m in &cls.methods {
                // Skip methods inherited from GDArray on Packed*Array or conflicting parent signatures
                if cls.is_builtin
                    && cls.inherits.as_deref() == Some("GDArray")
                    && matches!(
                        m.name.as_str(),
                        "is_empty" | "size" | "append" | "has" | "pop_front" | "pop_back"
                    )
                {
                    continue;
                }
                if ancestor_methods.contains(m.name.as_str()) {
                    continue;
                }
                let static_kw = if m.is_static { "static " } else { "" };
                let params = format_php_stub_params(&m.args, m.is_vararg);
                let ret = format_php_return_type(m.return_type.as_deref());
                out.push_str(&format!(
                    "    public {static_kw}function {}({params}): {ret} {{}}\n",
                    m.name
                ));
            }

            out.push_str("}\n");
        }

        out
    }
}

impl GodotTypeIndex {
    pub fn to_json(&self) -> String {
        let mut out = String::with_capacity(256 * 1024);
        out.push_str("{\n");
        out.push_str(&format!(
            "  \"godot_version\": {},\n",
            escape_json_str(&self.godot_version)
        ));

        // parents
        out.push_str("  \"parents\": {");
        for (i, (k, v)) in self.parents.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!("{}:{}", escape_json_str(k), escape_json_str(v)));
        }
        out.push_str("},\n");

        // utilities
        out.push_str("  \"utilities\": {");
        for (i, (k, v)) in self.utilities.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!("{}:{}", escape_json_str(k), escape_json_str(v)));
        }
        out.push_str("},\n");

        // props
        out.push_str("  \"props\": {");
        for (i, (cls, pmap)) in self.props.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!("{}:{{", escape_json_str(cls)));
            for (j, (pn, pt)) in pmap.iter().enumerate() {
                if j > 0 {
                    out.push(',');
                }
                out.push_str(&format!("{}:{}", escape_json_str(pn), escape_json_str(pt)));
            }
            out.push('}');
        }
        out.push_str("},\n");

        // methods
        out.push_str("  \"methods\": {");
        for (i, (cls, mmap)) in self.methods.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!("{}:{{", escape_json_str(cls)));
            for (j, (mn, mt)) in mmap.iter().enumerate() {
                if j > 0 {
                    out.push(',');
                }
                out.push_str(&format!("{}:{}", escape_json_str(mn), escape_json_str(mt)));
            }
            out.push('}');
        }
        out.push_str("}\n}\n");
        out
    }

    pub fn from_json(json_str: &str) -> Result<Self, String> {
        let root = parse_json(json_str)?;
        let mut idx = GodotTypeIndex::default();

        if let Some(v) = root.get("godot_version").and_then(|v| v.as_str()) {
            idx.godot_version = v.to_string();
        }
        if let Some(obj) = root.get("parents").and_then(|v| v.as_object()) {
            for (k, v) in obj {
                if let Some(s) = v.as_str() {
                    idx.parents.insert(k.clone(), s.to_string());
                }
            }
        }
        if let Some(obj) = root.get("utilities").and_then(|v| v.as_object()) {
            for (k, v) in obj {
                if let Some(s) = v.as_str() {
                    idx.utilities.insert(k.clone(), s.to_string());
                }
            }
        }
        if let Some(obj) = root.get("props").and_then(|v| v.as_object()) {
            for (cls, inner) in obj {
                if let Some(pairs) = inner.as_object() {
                    let mut pmap = BTreeMap::new();
                    for (pn, pt) in pairs {
                        if let Some(s) = pt.as_str() {
                            pmap.insert(pn.clone(), s.to_string());
                        }
                    }
                    idx.props.insert(cls.clone(), pmap);
                }
            }
        }
        if let Some(obj) = root.get("methods").and_then(|v| v.as_object()) {
            for (cls, inner) in obj {
                if let Some(pairs) = inner.as_object() {
                    let mut mmap = BTreeMap::new();
                    for (mn, mt) in pairs {
                        if let Some(s) = mt.as_str() {
                            mmap.insert(mn.clone(), s.to_string());
                        }
                    }
                    idx.methods.insert(cls.clone(), mmap);
                }
            }
        }

        Ok(idx)
    }
}

/// Convert a normalized type string from `GodotTypeIndex` into a PhunGD `TypeExpr`.
pub fn parse_indexed_type(s: &str) -> TypeExpr {
    TypeExpr::Named(s.to_string())
}

// =============================================================================
// Internal Mapping Helpers
// =============================================================================

fn parse_args(val: Option<&JsonValue>) -> Vec<GodotArgInfo> {
    let mut out = Vec::new();
    let Some(arr) = val.and_then(|v| v.as_array()) else {
        return out;
    };
    for a in arr {
        let name = a
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("arg")
            .to_string();
        let ty = a
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("Variant")
            .to_string();
        let has_default = a.get("default_value").is_some();
        out.push(GodotArgInfo {
            name,
            ty,
            has_default,
        });
    }
    out
}

fn php_class_name(godot_name: &str) -> &str {
    match godot_name {
        "Object" => "GDObject",
        "Array" => "GDArray",
        "Dictionary" => "GDDictionary",
        "String" => "GDString",
        other => other,
    }
}

/// Map a Godot `extension_api.json` type string to a PhunGD internal type name
/// (`None` if Variant/dynamic or unrepresentable).
fn normalize_godot_type_for_phungd(godot_ty: &str) -> Option<String> {
    if godot_ty.is_empty() || godot_ty == "Variant" || godot_ty == "Nil" || godot_ty == "void" {
        return None;
    }
    if godot_ty.starts_with("enum::") || godot_ty.starts_with("bitfield::") {
        return Some("int".to_string());
    }
    if godot_ty.starts_with("typedarray::") {
        return Some("GDArray".to_string());
    }
    if godot_ty.starts_with("typeddictionary::") {
        return Some("GDDictionary".to_string());
    }
    // C pointer types in GDExtension low-level APIs
    if godot_ty.contains('*') || godot_ty.contains(' ') {
        return None;
    }
    // Union / comma-separated Godot meta types (e.g. "Node,Resource")
    if godot_ty.contains(',') {
        return None;
    }
    let mapped = match godot_ty {
        "int" => "int",
        "float" => "float",
        "bool" => "bool",
        "String" => "string",
        "StringName" => "StringName",
        "NodePath" => "NodePath",
        "Array" => "GDArray",
        "Dictionary" => "GDDictionary",
        "Callable" => "Callable",
        "Object" => "GDObject",
        other => other,
    };
    Some(mapped.to_string())
}

fn format_php_param_type(godot_ty: &str) -> String {
    if godot_ty == "Variant" || godot_ty.contains('*') || godot_ty.contains(' ') || godot_ty.contains(',') {
        return "mixed".to_string();
    }
    if godot_ty.starts_with("enum::") || godot_ty.starts_with("bitfield::") {
        return "int".to_string();
    }
    if godot_ty.starts_with("typedarray::") || godot_ty == "Array" {
        return "GDArray|array".to_string();
    }
    if godot_ty.starts_with("typeddictionary::") || godot_ty == "Dictionary" {
        return "GDDictionary|array".to_string();
    }
    match godot_ty {
        "int" => "int".to_string(),
        "float" => "float|int".to_string(),
        "bool" => "bool".to_string(),
        "String" | "StringName" | "NodePath" => "string".to_string(),
        "Callable" => "callable".to_string(),
        "Signal" => "mixed".to_string(),
        "Object" => "?GDObject".to_string(),
        other if is_valid_php_ident(other) => format!("?{other}"),
        _ => "mixed".to_string(),
    }
}

fn format_php_prop_type(godot_ty: &str) -> String {
    if godot_ty == "Variant" || godot_ty.contains('*') || godot_ty.contains(' ') || godot_ty.contains(',') {
        return "mixed".to_string();
    }
    if godot_ty.starts_with("enum::") || godot_ty.starts_with("bitfield::") {
        return "int".to_string();
    }
    if godot_ty.starts_with("typedarray::") || godot_ty == "Array" {
        return "GDArray".to_string();
    }
    if godot_ty.starts_with("typeddictionary::") || godot_ty == "Dictionary" {
        return "GDDictionary".to_string();
    }
    match godot_ty {
        "int" => "int".to_string(),
        "float" => "float".to_string(),
        "bool" => "bool".to_string(),
        "String" | "StringName" | "NodePath" => "string".to_string(),
        "Callable" => "mixed".to_string(),
        "Signal" => "mixed".to_string(),
        "Object" => "?GDObject".to_string(),
        other if is_valid_php_ident(other) => format!("?{other}"),
        _ => "mixed".to_string(),
    }
}

fn format_php_return_type(godot_ty: Option<&str>) -> String {
    let Some(ty) = godot_ty else {
        return "void".to_string();
    };
    if ty == "Variant" || ty.contains('*') || ty.contains(' ') || ty.contains(',') {
        return "mixed".to_string();
    }
    if ty.starts_with("enum::") || ty.starts_with("bitfield::") {
        return "int".to_string();
    }
    if ty.starts_with("typedarray::") || ty == "Array" {
        return "GDArray".to_string();
    }
    if ty.starts_with("typeddictionary::") || ty == "Dictionary" {
        return "GDDictionary".to_string();
    }
    match ty {
        "void" => "void".to_string(),
        "int" => "int".to_string(),
        "float" => "float".to_string(),
        "bool" => "bool".to_string(),
        "String" | "StringName" | "NodePath" => "string".to_string(),
        "Callable" => "callable".to_string(),
        "Signal" => "mixed".to_string(),
        "Object" => "?GDObject".to_string(),
        other if is_valid_php_ident(other) => format!("?{other}"),
        _ => "mixed".to_string(),
    }
}

fn format_php_stub_params(args: &[GodotArgInfo], is_vararg: bool) -> String {
    let mut parts = Vec::new();
    let mut seen = HashSet::new();
    let mut any_default = false;
    for (idx, a) in args.iter().enumerate() {
        let mut pname = sanitize_php_var(&a.name, idx);
        while !seen.insert(pname.clone()) {
            pname.push('_');
        }
        let php_ty = format_php_param_type(&a.ty);
        if a.has_default || any_default {
            any_default = true;
            let def = if php_ty == "mixed" {
                " = null"
            } else if php_ty.starts_with('?') {
                " = null"
            } else {
                match php_ty.as_str() {
                    "int" => " = 0",
                    "float|int" => " = 0.0",
                    "bool" => " = false",
                    "string" => " = ''",
                    "GDArray|array" | "GDDictionary|array" => " = []",
                    _ => " = null",
                }
            };
            if def == " = null" && !php_ty.starts_with('?') && php_ty != "mixed" {
                parts.push(format!("?{php_ty} ${pname} = null"));
            } else {
                parts.push(format!("{php_ty} ${pname}{def}"));
            }
        } else {
            parts.push(format!("{php_ty} ${pname}"));
        }
    }
    if is_vararg {
        parts.push("mixed ...$varargs".to_string());
    }
    parts.join(", ")
}

fn sanitize_php_var(name: &str, idx: usize) -> String {
    if name == "this" {
        return format!("arg_{idx}");
    }
    let clean: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect();
    if clean.is_empty() || clean.as_bytes()[0].is_ascii_digit() {
        format!("arg_{idx}")
    } else {
        clean
    }
}

fn collect_ancestor_names<'a>(
    cls_name: &'a str,
    parent_map: &HashMap<&'a str, &'a str>,
    member_map: &HashMap<&'a str, HashSet<&'a str>>,
) -> HashSet<&'a str> {
    let mut out = HashSet::new();
    let mut cur = cls_name;
    let mut visited = HashSet::new();
    while let Some(&parent) = parent_map.get(cur) {
        if !visited.insert(parent) {
            break;
        }
        if let Some(members) = member_map.get(parent) {
            out.extend(members.iter().copied());
        }
        cur = parent;
    }
    out
}

fn is_valid_php_ident(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    if !(bytes[0].is_ascii_alphabetic() || bytes[0] == b'_') {
        return false;
    }
    bytes.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_')
}

fn is_skipped_builtin_class(name: &str) -> bool {
    matches!(
        name,
        "Nil"
            | "bool"
            | "int"
            | "float"
            | "String"
            | "StringName"
            | "NodePath"
            | "Callable"
            | "Signal"
            | "Dictionary"
            | "Array"
    )
}

fn is_php_builtin_const(name: &str) -> bool {
    matches!(name, "INF" | "NAN" | "TRUE" | "FALSE" | "NULL")
}

fn is_php_builtin_or_reserved_fn(name: &str) -> bool {
    matches!(
        name,
        // PHP language constructs & keywords
        "print"
            | "echo"
            | "isset"
            | "empty"
            | "unset"
            | "eval"
            | "die"
            | "exit"
            | "list"
            | "array"
            // PhunGD custom helpers
            | "str"
            | "collect"
            | "dict"
            | "await"
            | "node"
            | "unique_node"
            | "sname"
            | "npath"
            | "preload"
            // PHP standard math / built-in functions (already provided by Intelephense core stubs)
            | "sin"
            | "cos"
            | "tan"
            | "sinh"
            | "cosh"
            | "tanh"
            | "asin"
            | "acos"
            | "atan"
            | "atan2"
            | "asinh"
            | "acosh"
            | "atanh"
            | "sqrt"
            | "fmod"
            | "floor"
            | "ceil"
            | "round"
            | "abs"
            | "pow"
            | "log"
            | "exp"
            | "is_nan"
            | "is_infinite"
            | "is_finite"
            | "max"
            | "min"
            | "hash"
            | "range"
    )
}
