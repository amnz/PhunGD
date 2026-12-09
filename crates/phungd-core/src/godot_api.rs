//! Godot 4 `extension_api.json` parser, PHP stub generator (`godot_stubs.php`),
//! and compact type cache (`godot_api_types.json`) for automatic local variable type inference.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::ast::TypeExpr;
use crate::json::{JsonValue, escape_json_str, parse_json};

/// Default per-file byte limit for split PHP stubs (~550 KB, safely under Intelephense's 1 MB default).
pub const DEFAULT_STUB_CHUNK_BYTES: usize = 550 * 1024;

/// Static fallback list of Godot 4 built-in value types (`builtin_classes`) that are constructed
/// with `TypeName(...)` rather than `TypeName.new(...)` in GDScript.
pub const DEFAULT_BUILTIN_VALUE_TYPES: &[&str] = &[
    "Vector2",
    "Vector2i",
    "Vector3",
    "Vector3i",
    "Vector4",
    "Vector4i",
    "Rect2",
    "Rect2i",
    "Color",
    "Transform2D",
    "Transform3D",
    "Basis",
    "Quaternion",
    "AABB",
    "Plane",
    "Projection",
    "NodePath",
    "StringName",
    "RID",
    "Callable",
    "Signal",
    "PackedByteArray",
    "PackedInt32Array",
    "PackedInt64Array",
    "PackedFloat32Array",
    "PackedFloat64Array",
    "PackedStringArray",
    "PackedVector2Array",
    "PackedVector3Array",
    "PackedColorArray",
    "PackedVector4Array",
];

/// Returns true if `name` is a standard Godot 4 built-in value type (constructed via `Type(...)`).
pub fn is_default_builtin_value_type(name: &str) -> bool {
    DEFAULT_BUILTIN_VALUE_TYPES.contains(&name)
}

#[derive(Debug, Clone, Default)]
pub struct GodotMethodInfo {
    pub name: String,
    pub is_static: bool,
    pub is_vararg: bool,
    pub is_virtual: bool,
    pub args: Vec<GodotArgInfo>,
    pub return_type: Option<String>, // Raw Godot type name, None for void
}

#[derive(Debug, Clone)]
pub struct GodotArgInfo {
    pub name: String,
    pub ty: String,
    pub has_default: bool,
}

#[derive(Debug, Clone)]
pub struct GodotOperatorInfo {
    pub op: String,
    pub right_type: Option<String>,
    pub return_type: String,
}

#[derive(Debug, Clone)]
pub struct GodotSignalInfo {
    pub name: String,
    pub args: Vec<GodotArgInfo>,
}

#[derive(Debug, Clone, Default)]
pub struct GodotClassInfo {
    pub name: String,
    pub inherits: Option<String>,
    pub is_singleton: bool,
    pub is_builtin: bool,
    pub constructors: Vec<Vec<GodotArgInfo>>,
    pub operators: Vec<GodotOperatorInfo>,
    pub constants: Vec<(String, i64)>,
    pub typed_constants: Vec<(String, String)>, // (name, godot_type) for builtin value constants
    pub props: Vec<(String, String)>,           // (name, godot_type)
    pub signals: Vec<GodotSignalInfo>,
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
    pub builtin_classes: BTreeSet<String>,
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
                    is_virtual: false,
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
                    constructors: Vec::new(),
                    operators: Vec::new(),
                    constants: Vec::new(),
                    typed_constants: Vec::new(),
                    props: Vec::new(),
                    signals: Vec::new(),
                    methods: Vec::new(),
                };
                if let Some(ctors) = bc.get("constructors").and_then(|v| v.as_array()) {
                    for c in ctors {
                        info.constructors.push(parse_args(c.get("arguments")));
                    }
                }
                if let Some(ops) = bc.get("operators").and_then(|v| v.as_array()) {
                    for o in ops {
                        let Some(op_name) = o.get("name").and_then(|v| v.as_str()) else {
                            continue;
                        };
                        if !matches!(op_name, "+" | "-" | "*" | "/" | "%" | "unary-") {
                            continue;
                        }
                        if name == "StringName" && op_name == "%" {
                            continue;
                        }
                        let Some(ret) = o.get("return_type").and_then(|v| v.as_str()) else {
                            continue;
                        };
                        let right_type = o
                            .get("right_type")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string());
                        info.operators.push(GodotOperatorInfo {
                            op: op_name.to_string(),
                            right_type,
                            return_type: ret.to_string(),
                        });
                    }
                }
                let mut seen_consts = HashSet::new();
                if let Some(consts) = bc.get("constants").and_then(|v| v.as_array()) {
                    for c in consts {
                        let Some(cn) = c.get("name").and_then(|v| v.as_str()) else {
                            continue;
                        };
                        if !is_valid_php_ident(cn) || !seen_consts.insert(cn.to_string()) {
                            continue;
                        }
                        if let Some(cv) = c.get("value").and_then(|v| v.as_i64()) {
                            info.constants.push((cn.to_string(), cv));
                        } else if let Some(ct) = c.get("type").and_then(|v| v.as_str()) {
                            info.typed_constants.push((cn.to_string(), ct.to_string()));
                        }
                    }
                }
                if let Some(enums) = bc.get("enums").and_then(|v| v.as_array()) {
                    for en in enums {
                        if let Some(vals) = en.get("values").and_then(|v| v.as_array()) {
                            for v in vals {
                                if let (Some(cn), Some(cv)) = (
                                    v.get("name").and_then(|x| x.as_str()),
                                    v.get("value").and_then(|x| x.as_i64()),
                                ) {
                                    if is_valid_php_ident(cn) && seen_consts.insert(cn.to_string())
                                    {
                                        info.constants.push((cn.to_string(), cv));
                                    }
                                }
                            }
                        }
                    }
                }
                let mut seen_props = HashSet::new();
                if let Some(members) = bc.get("members").and_then(|v| v.as_array()) {
                    for m in members {
                        if let (Some(mn), Some(mt)) = (
                            m.get("name").and_then(|v| v.as_str()),
                            m.get("type").and_then(|v| v.as_str()),
                        ) {
                            if is_valid_php_ident(mn) && seen_props.insert(mn.to_string()) {
                                info.props.push((mn.to_string(), mt.to_string()));
                            }
                        }
                    }
                }
                let mut seen_methods = HashSet::new();
                if let Some(methods) = bc.get("methods").and_then(|v| v.as_array()) {
                    for m in methods {
                        let Some(mn) = m.get("name").and_then(|v| v.as_str()) else {
                            continue;
                        };
                        if !is_valid_php_ident(mn) || !seen_methods.insert(mn.to_string()) {
                            continue;
                        }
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
                            is_virtual: false,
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
                    constructors: Vec::new(),
                    operators: Vec::new(),
                    constants: Vec::new(),
                    typed_constants: Vec::new(),
                    props: Vec::new(),
                    signals: Vec::new(),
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

                let mut seen_signals = HashSet::new();
                if let Some(signals) = cls.get("signals").and_then(|v| v.as_array()) {
                    for s in signals {
                        let Some(sn) = s.get("name").and_then(|v| v.as_str()) else {
                            continue;
                        };
                        if is_valid_php_ident(sn)
                            && !seen_props.contains(sn)
                            && seen_signals.insert(sn.to_string())
                        {
                            let args = parse_args(s.get("arguments"));
                            info.signals.push(GodotSignalInfo {
                                name: sn.to_string(),
                                args,
                            });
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
                        let is_virtual =
                            m.get("is_virtual").and_then(|v| v.as_bool()).unwrap_or(false);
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
                            is_virtual,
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
            builtin_classes: BTreeSet::new(),
            parents: BTreeMap::new(),
            methods: BTreeMap::new(),
            props: BTreeMap::new(),
            utilities: BTreeMap::new(),
        };

        for u in &self.utility_functions {
            match u.return_type.as_deref() {
                None | Some("void") => {
                    idx.utilities.insert(u.name.clone(), "void".to_string());
                }
                Some(rt) => {
                    if let Some(mapped) = normalize_godot_type_for_phungd(rt) {
                        idx.utilities.insert(u.name.clone(), mapped);
                    }
                }
            }
        }

        for cls in &self.classes {
            let cls_name = php_class_name(&cls.name).to_string();
            if cls.is_builtin {
                idx.builtin_classes.insert(cls_name.clone());
            }
            if let Some(ref parent) = cls.inherits {
                idx.parents
                    .insert(cls_name.clone(), php_class_name(parent).to_string());
            }

            let mut m_map = BTreeMap::new();
            for m in &cls.methods {
                match m.return_type.as_deref() {
                    None | Some("void") => {
                        m_map.insert(m.name.clone(), "void".to_string());
                    }
                    Some(rt) => {
                        if let Some(mapped) = normalize_godot_type_for_phungd(rt) {
                            m_map.insert(m.name.clone(), mapped);
                        }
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
            for sig in &cls.signals {
                p_map
                    .entry(sig.name.clone())
                    .or_insert_with(|| "Signal".to_string());
            }
            if !p_map.is_empty() {
                idx.props.insert(cls_name, p_map);
            }
        }

        idx
    }

    /// Generate complete Intelephense / PHPStan stubs as a single PHP string.
    pub fn generate_php_stubs(&self) -> String {
        let mut out = String::with_capacity(2 * 1024 * 1024);
        out.push_str(&self.stub_file_header("all Godot 4 APIs"));
        self.write_globals_and_utilities(&mut out);

        let (parent_map, class_methods_map, class_props_map) = self.build_hierarchy_maps();
        out.push_str("// === Godot Builtin & Engine Classes ===\n");
        for cls in &self.classes {
            self.write_class_stub(&mut out, cls, &parent_map, &class_methods_map, &class_props_map);
        }
        out
    }

    /// Generate Intelephense-friendly split PHP stub files so no single file exceeds
    /// `max_bytes_per_file` (default `DEFAULT_STUB_CHUNK_BYTES`, staying well below
    /// Intelephense's 1 MB `intelephense.files.maxSize` default limit).
    ///
    /// Returns `(filename, content)` pairs such as:
    /// - `godot_stubs_builtins.php`
    /// - `godot_stubs_classes_1.php`, `godot_stubs_classes_2.php`, ...
    pub fn generate_split_php_stubs(&self, max_bytes_per_file: usize) -> Vec<(String, String)> {
        self.generate_split_php_stubs_with_prefix("godot_stubs", max_bytes_per_file)
    }

    pub fn generate_split_php_stubs_with_prefix(
        &self,
        prefix: &str,
        max_bytes_per_file: usize,
    ) -> Vec<(String, String)> {
        let limit = max_bytes_per_file.max(32 * 1024);
        let (parent_map, class_methods_map, class_props_map) = self.build_hierarchy_maps();
        let mut files: Vec<(String, String)> = Vec::new();

        // 1. Builtins file: global constants/enums, utility functions, and builtin value classes
        let mut builtins = String::with_capacity(256 * 1024);
        builtins.push_str(&self.stub_file_header("global constants, utilities, and builtin value types"));
        self.write_globals_and_utilities(&mut builtins);
        builtins.push_str("// === Godot Builtin Value Types ===\n");
        for cls in self.classes.iter().filter(|c| c.is_builtin) {
            self.write_class_stub(
                &mut builtins,
                cls,
                &parent_map,
                &class_methods_map,
                &class_props_map,
            );
        }
        files.push((format!("{prefix}_builtins.php"), builtins));

        // 2. Engine classes split across chunk files under `limit` bytes each
        let mut chunk_idx = 1usize;
        let mut chunk = String::with_capacity(limit);
        chunk.push_str(&self.stub_file_header(&format!("engine classes part {chunk_idx}")));
        chunk.push_str("// === Godot Engine Classes ===\n");
        let mut chunk_has_classes = false;

        for cls in self.classes.iter().filter(|c| !c.is_builtin) {
            let mut cls_buf = String::with_capacity(1024);
            self.write_class_stub(
                &mut cls_buf,
                cls,
                &parent_map,
                &class_methods_map,
                &class_props_map,
            );

            if chunk_has_classes && chunk.len() + cls_buf.len() > limit {
                files.push((format!("{prefix}_classes_{chunk_idx}.php"), chunk));
                chunk_idx += 1;
                chunk = String::with_capacity(limit);
                chunk.push_str(&self.stub_file_header(&format!("engine classes part {chunk_idx}")));
                chunk.push_str("// === Godot Engine Classes ===\n");
            }
            chunk.push_str(&cls_buf);
            chunk_has_classes = true;
        }

        if chunk_has_classes {
            files.push((format!("{prefix}_classes_{chunk_idx}.php"), chunk));
        }

        files
    }

    fn stub_file_header(&self, section: &str) -> String {
        format!(
            "<?php\n\n/**\n * Auto-generated Godot 4 API stubs for PhunGD ({section}; source: {}).\n * Do not edit manually; regenerate with `phungd gen-stubs --from-godot`.\n */\n\n",
            self.godot_version
        )
    }

    fn write_globals_and_utilities(&self, out: &mut String) {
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
            let params = format_php_stub_params(&u.args, u.is_vararg, false);
            let ret = format_php_return_type(u.return_type.as_deref());
            out.push_str(&format!("function {}({params}): {ret} {{}}\n", u.name));
        }
        out.push('\n');
    }

    fn build_hierarchy_maps(
        &self,
    ) -> (
        HashMap<&str, &str>,
        HashMap<&str, HashSet<&str>>,
        HashMap<&str, HashSet<&str>>,
    ) {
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
                cls.props
                    .iter()
                    .map(|(n, _)| n.as_str())
                    .chain(cls.signals.iter().map(|s| s.name.as_str()))
                    .collect(),
            );
        }
        (parent_map, class_methods_map, class_props_map)
    }

    fn write_class_stub(
        &self,
        out: &mut String,
        cls: &GodotClassInfo,
        parent_map: &HashMap<&str, &str>,
        class_methods_map: &HashMap<&str, HashSet<&str>>,
        class_props_map: &HashMap<&str, HashSet<&str>>,
    ) {
        let cname = php_class_name(&cls.name);
        if cls.is_builtin && cls.inherits.as_deref() == Some("GDArray") {
            if let Some(elem) = packed_array_elem_type(&cls.name) {
                out.push_str(&format!("/** @extends GDArray<{elem}> */\n"));
            }
        }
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

        for (cn, ct) in &cls.typed_constants {
            if is_valid_php_ident(cn) {
                if let Some((php_ty, init, use_doc_type)) = format_php_typed_const(ct) {
                    if use_doc_type {
                        // PHP forbids `new ...` in class constant initializers (P1089);
                        // use `/** @var Type */ public const NAME = null;` just like phpstorm-stubs.
                        out.push_str(&format!(
                            "    /** @var {php_ty} */\n    public const {cn} = {init};\n"
                        ));
                    } else {
                        out.push_str(&format!("    public const {php_ty} {cn} = {init};\n"));
                    }
                }
            }
        }

        // Collect ancestor property/method names so child stubs don't trigger PHP LSP mismatch warnings
        let ancestor_props = collect_ancestor_names(&cls.name, parent_map, class_props_map);
        let ancestor_methods = collect_ancestor_names(&cls.name, parent_map, class_methods_map);

        for (pn, pt) in &cls.props {
            if ancestor_props.contains(pn.as_str()) {
                continue;
            }
            let php_ty = format_php_prop_type(pt);
            out.push_str(&format!("    public {php_ty} ${pn};\n"));
        }

        for sig in &cls.signals {
            if ancestor_props.contains(sig.name.as_str()) {
                continue;
            }
            if !sig.args.is_empty() {
                let sig_args: Vec<String> = sig
                    .args
                    .iter()
                    .map(|a| format!("{} ${}", format_php_prop_type(&a.ty), a.name))
                    .collect();
                out.push_str(&format!(
                    "    /** Signal: {}({}) */\n",
                    sig.name,
                    sig_args.join(", ")
                ));
            }
            out.push_str(&format!("    public Signal ${};\n", sig.name));
        }

        if cls.is_builtin && !cls.constructors.is_empty() {
            let ctor_params = format_merged_constructor_params(&cls.constructors);
            out.push_str(&format!("    public function __construct({ctor_params}) {{}}\n"));
        }

        if cls.is_builtin && !cls.operators.is_empty() {
            let existing_methods: HashSet<&str> = cls
                .methods
                .iter()
                .map(|m| m.name.as_str())
                .chain(ancestor_methods.iter().copied())
                .collect();
            write_builtin_operator_stubs(out, cname, &cls.operators, &existing_methods);
        }

        for m in &cls.methods {
            // Skip methods inherited from GDArray on Packed*Array to prevent PHP signature mismatch
            if cls.is_builtin
                && cls.inherits.as_deref() == Some("GDArray")
                && is_gd_array_stub_method(&m.name)
            {
                continue;
            }
            if ancestor_methods.contains(m.name.as_str()) {
                continue;
            }
            let static_kw = if m.is_static { "static " } else { "" };
            let params = format_php_stub_params(&m.args, m.is_vararg, m.is_virtual);
            let ret = format_php_return_type(m.return_type.as_deref());
            out.push_str(&format!(
                "    public {static_kw}function {}({params}): {ret} {{}}\n",
                m.name
            ));
        }

        if is_dynamic_proxy_class(&cls.name) {
            out.push_str("    public function __call(string $name, array $arguments): mixed {}\n");
            out.push_str("    public function __get(string $name): mixed {}\n");
            out.push_str("    public function __set(string $name, mixed $value): void {}\n");
        }

        out.push_str("}\n");
    }
}

/// Godot engine classes that act as dynamic runtime proxies to foreign languages
/// (Android JNI / Web JS), where arbitrary method/property calls are dispatched at runtime.
fn is_dynamic_proxy_class(name: &str) -> bool {
    matches!(name, "JavaClass" | "JavaObject" | "JavaScriptObject")
}

/// Write split PHP stub files into `stubs_dir`, removing any stale `<prefix>.php`
/// or `<prefix>_*.php` files generated by previous runs so Intelephense never sees
/// duplicate or orphaned class definitions.
pub fn write_split_php_stubs(
    stubs_dir: &Path,
    prefix: &str,
    files: &[(String, String)],
) -> Result<Vec<PathBuf>, String> {
    fs::create_dir_all(stubs_dir).map_err(|e| {
        format!(
            "Failed to create stubs directory '{}': {e}",
            stubs_dir.display()
        )
    })?;

    let legacy_single = format!("{prefix}.php");
    let split_prefix = format!("{prefix}_");
    if let Ok(entries) = fs::read_dir(stubs_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(fname) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if fname == legacy_single
                || (fname.starts_with(&split_prefix) && fname.ends_with(".php"))
            {
                let _ = fs::remove_file(&path);
            }
        }
    }

    let mut written = Vec::with_capacity(files.len());
    for (name, content) in files {
        let out_path = stubs_dir.join(name);
        fs::write(&out_path, content)
            .map_err(|e| format!("Failed to write '{}': {e}", out_path.display()))?;
        written.push(out_path);
    }
    Ok(written)
}

impl GodotTypeIndex {
    pub fn to_json(&self) -> String {
        let mut out = String::with_capacity(256 * 1024);
        out.push_str("{\n");
        out.push_str(&format!(
            "  \"godot_version\": {},\n",
            escape_json_str(&self.godot_version)
        ));

        // builtin_classes
        out.push_str("  \"builtin_classes\": [");
        for (i, b) in self.builtin_classes.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&escape_json_str(b));
        }
        out.push_str("],\n");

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
        if let Some(arr) = root.get("builtin_classes").and_then(|v| v.as_array()) {
            for v in arr {
                if let Some(s) = v.as_str() {
                    idx.builtin_classes.insert(s.to_string());
                }
            }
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
        "String" => "string".to_string(),
        "StringName" => "string|StringName".to_string(),
        "NodePath" => "string|NodePath".to_string(),
        "Callable" => "callable".to_string(),
        "Signal" => "mixed".to_string(),
        "Object" => "?GDObject".to_string(),
        other if is_default_builtin_value_type(other) => other.to_string(),
        other if is_valid_php_ident(other) => format!("?{other}"),
        _ => "mixed".to_string(),
    }
}

fn format_php_virtual_param_type(godot_ty: &str) -> String {
    // Virtual methods (`is_virtual: true`, e.g. `_process`, `_input`, `_gui_input`) are meant to
    // be overridden in subclasses. Under PHP's parameter contravariance rules (Intelephense P1038),
    // emitting narrow, un-widened parameter types in the parent stub allows subclasses to write
    // either the natural narrow type (`float $delta`, `InputEvent $event`) OR a widened type
    // (`float|int $delta`, `?InputEvent $event`).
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
        "String" => "string".to_string(),
        "StringName" => "StringName".to_string(),
        "NodePath" => "NodePath".to_string(),
        "Callable" => "callable".to_string(),
        "Signal" => "Signal".to_string(),
        "Object" => "GDObject".to_string(),
        other if is_default_builtin_value_type(other) => other.to_string(),
        other if is_valid_php_ident(other) => other.to_string(),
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
        other if is_default_builtin_value_type(other) => other.to_string(),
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
        other if is_default_builtin_value_type(other) => other.to_string(),
        other if is_valid_php_ident(other) => format!("?{other}"),
        _ => "mixed".to_string(),
    }
}

fn format_php_stub_params(args: &[GodotArgInfo], is_vararg: bool, is_virtual: bool) -> String {
    let mut parts = Vec::new();
    let mut seen = HashSet::new();
    let mut any_default = false;
    for (idx, a) in args.iter().enumerate() {
        let mut pname = sanitize_php_var(&a.name, idx);
        while !seen.insert(pname.clone()) {
            pname.push('_');
        }
        let php_ty = if is_virtual {
            format_php_virtual_param_type(&a.ty)
        } else {
            format_php_param_type(&a.ty)
        };
        if a.has_default || any_default {
            any_default = true;
            let def = if php_ty == "mixed" {
                " = null"
            } else if php_ty.starts_with('?') {
                " = null"
            } else {
                match php_ty.as_str() {
                    "int" => " = 0",
                    "float" | "float|int" => " = 0.0",
                    "bool" => " = false",
                    "string" | "string|StringName" | "string|NodePath" => " = ''",
                    "GDArray|array" | "GDDictionary|array" => " = []",
                    _ => " = null",
                }
            };
            if def == " = null" && !php_ty.starts_with('?') && php_ty != "mixed" {
                if php_ty.contains('|') {
                    parts.push(format!("{php_ty}|null ${pname} = null"));
                } else {
                    parts.push(format!("?{php_ty} ${pname} = null"));
                }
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

fn write_builtin_operator_stubs(
    out: &mut String,
    php_cls_name: &str,
    operators: &[GodotOperatorInfo],
    existing_methods: &HashSet<&str>,
) {
    const OP_METHODS: &[(&str, &str)] = &[
        ("+", "add"),
        ("-", "sub"),
        ("*", "mul"),
        ("/", "div"),
        ("%", "mod"),
        ("unary-", "neg"),
    ];

    for &(op_sym, method_name) in OP_METHODS {
        if existing_methods.contains(method_name) {
            continue;
        }
        if op_sym == "unary-" {
            if let Some(op) = operators.iter().find(|o| o.op == "unary-") {
                let ret = format_php_return_type(Some(&op.return_type));
                out.push_str(&format!("    public function {method_name}(): {ret} {{}}\n"));
            }
            continue;
        }

        let matching: Vec<&GodotOperatorInfo> = operators
            .iter()
            .filter(|o| o.op == op_sym && o.right_type.is_some())
            .collect();
        if matching.is_empty() {
            continue;
        }

        let mut is_mixed_param = false;
        let mut param_atoms: Vec<String> = Vec::new();
        let mut is_mixed_ret = false;
        let mut ret_atoms: Vec<String> = Vec::new();
        let mut pairs: Vec<(String, String)> = Vec::new();

        for o in &matching {
            let rt = o.right_type.as_deref().unwrap();
            match collect_php_ctor_type_atoms(rt) {
                None => is_mixed_param = true,
                Some(list) => {
                    for atom in list {
                        if !param_atoms.contains(&atom) {
                            param_atoms.push(atom);
                        }
                    }
                }
            }
            let php_ret = format_php_return_type(Some(&o.return_type));
            if php_ret == "mixed" {
                is_mixed_ret = true;
            } else {
                for atom in php_ret.split('|') {
                    let clean = atom.trim_start_matches('?').to_string();
                    if !ret_atoms.contains(&clean) {
                        ret_atoms.push(clean);
                    }
                }
            }
            let rhs_exact = match rt {
                "int" => "int".to_string(),
                "float" => "float".to_string(),
                "String" => "string".to_string(),
                other => php_class_name(other).to_string(),
            };
            let ret_exact = php_ret.trim_start_matches('?').to_string();
            if !pairs.iter().any(|(r, _)| r == &rhs_exact) {
                pairs.push((rhs_exact, ret_exact));
            }
        }

        let param_ty = if is_mixed_param || param_atoms.is_empty() {
            "mixed".to_string()
        } else {
            param_atoms.join("|")
        };

        let ret_ty = if is_mixed_ret || ret_atoms.is_empty() {
            "mixed".to_string()
        } else {
            ret_atoms.join("|")
        };

        // When return type varies by `$rhs` (e.g. `Vector2i::mul(float) -> Vector2`, `Transform2D::mul(Vector2) -> Vector2`),
        // emit a PHPStan/Intelephense conditional `@return` tag so callers keep the exact narrowed type.
        if !is_mixed_ret && ret_atoms.len() > 1 {
            let default_ret = if ret_atoms.iter().any(|r| r == php_cls_name) {
                php_cls_name.to_string()
            } else {
                ret_atoms.last().cloned().unwrap_or_else(|| "mixed".to_string())
            };
            let non_default: Vec<&(String, String)> = pairs
                .iter()
                .filter(|(_, ret)| ret != &default_ret)
                .collect();
            if !non_default.is_empty() {
                let mut cond = default_ret;
                for (rhs_t, ret_t) in non_default.into_iter().rev() {
                    cond = format!("($rhs is {rhs_t} ? {ret_t} : {cond})");
                }
                out.push_str(&format!("    /** @return {cond} */\n"));
            }
        }

        out.push_str(&format!(
            "    public function {method_name}({param_ty} $rhs): {ret_ty} {{}}\n"
        ));
    }
}

fn format_php_typed_const(godot_ty: &str) -> Option<(String, String, bool)> {
    match godot_ty {
        "int" => Some(("int".to_string(), "0".to_string(), false)),
        "float" => Some(("float".to_string(), "0.0".to_string(), false)),
        "bool" => Some(("bool".to_string(), "false".to_string(), false)),
        "String" => Some(("string".to_string(), "''".to_string(), false)),
        other if is_valid_php_ident(other) && !is_skipped_builtin_class(other) => {
            let cls = php_class_name(other);
            Some((cls.to_string(), "null".to_string(), true))
        }
        _ => None,
    }
}

/// Merge all Godot builtin constructor overloads into a single PHP 8+ `__construct(...)`
/// signature using union types and optional defaults so every valid Godot overload passes
/// Intelephense / PHPStan without errors.
fn format_merged_constructor_params(ctors: &[Vec<GodotArgInfo>]) -> String {
    let max_arity = ctors.iter().map(|a| a.len()).max().unwrap_or(0);
    if max_arity == 0 {
        return String::new();
    }
    let min_arity = ctors.iter().map(|a| a.len()).min().unwrap_or(0);
    let mut parts = Vec::with_capacity(max_arity);
    let mut seen_names = HashSet::new();

    for pos in 0..max_arity {
        // Choose parameter name from the highest-arity constructor defining `pos`
        // (e.g. `Vector2($x, $y)`, `Color($r, $g, $b, $a)` instead of `$from`).
        let raw_name = ctors
            .iter()
            .filter(|args| args.len() > pos)
            .max_by_key(|args| args.len())
            .map(|args| args[pos].name.as_str())
            .unwrap_or("arg");
        let mut pname = sanitize_php_var(raw_name, pos);
        while !seen_names.insert(pname.clone()) {
            pname.push('_');
        }

        let mut is_mixed = false;
        let mut atoms: Vec<String> = Vec::new();
        let mut optional = pos >= min_arity;

        for args in ctors {
            let Some(arg) = args.get(pos) else {
                continue;
            };
            if arg.has_default {
                optional = true;
            }
            match collect_php_ctor_type_atoms(&arg.ty) {
                None => is_mixed = true,
                Some(list) => {
                    for atom in list {
                        if !atoms.contains(&atom) {
                            atoms.push(atom);
                        }
                    }
                }
            }
        }

        if is_mixed || atoms.is_empty() {
            if optional {
                parts.push(format!("mixed ${pname} = null"));
            } else {
                parts.push(format!("mixed ${pname}"));
            }
        } else if optional {
            if atoms.len() == 1 {
                parts.push(format!("?{} ${pname} = null", atoms[0]));
            } else {
                parts.push(format!("{}|null ${pname} = null", atoms.join("|")));
            }
        } else {
            parts.push(format!("{} ${pname}", atoms.join("|")));
        }
    }

    parts.join(", ")
}

fn collect_php_ctor_type_atoms(godot_ty: &str) -> Option<Vec<String>> {
    if godot_ty.is_empty()
        || godot_ty == "Variant"
        || godot_ty.contains('*')
        || godot_ty.contains(' ')
        || godot_ty.contains(',')
    {
        return None;
    }
    if godot_ty.starts_with("enum::") || godot_ty.starts_with("bitfield::") {
        return Some(vec!["int".to_string()]);
    }
    if godot_ty.starts_with("typedarray::") || godot_ty == "Array" {
        return Some(vec!["GDArray".to_string(), "array".to_string()]);
    }
    if godot_ty.starts_with("typeddictionary::") || godot_ty == "Dictionary" {
        return Some(vec!["GDDictionary".to_string(), "array".to_string()]);
    }
    match godot_ty {
        "int" => Some(vec!["int".to_string()]),
        "float" => Some(vec!["float".to_string(), "int".to_string()]),
        "bool" => Some(vec!["bool".to_string()]),
        "String" => Some(vec!["string".to_string()]),
        "StringName" => Some(vec!["string".to_string(), "StringName".to_string()]),
        "NodePath" => Some(vec!["string".to_string(), "NodePath".to_string()]),
        "Callable" => Some(vec!["callable".to_string()]),
        "Signal" => Some(vec!["Signal".to_string()]),
        "Object" => Some(vec!["GDObject".to_string()]),
        other if is_valid_php_ident(other) => Some(vec![other.to_string()]),
        _ => None,
    }
}

fn packed_array_elem_type(name: &str) -> Option<&'static str> {
    match name {
        "PackedByteArray" | "PackedInt32Array" | "PackedInt64Array" => Some("int"),
        "PackedFloat32Array" | "PackedFloat64Array" => Some("float"),
        "PackedStringArray" => Some("string"),
        "PackedVector2Array" => Some("Vector2"),
        "PackedVector3Array" => Some("Vector3"),
        "PackedVector4Array" => Some("Vector4"),
        "PackedColorArray" => Some("Color"),
        _ => None,
    }
}

fn is_gd_array_stub_method(name: &str) -> bool {
    matches!(
        name,
        "is_empty"
            | "size"
            | "clear"
            | "hash"
            | "assign"
            | "get"
            | "set"
            | "push_back"
            | "push_front"
            | "append"
            | "append_array"
            | "resize"
            | "insert"
            | "remove_at"
            | "fill"
            | "erase"
            | "front"
            | "back"
            | "pick_random"
            | "find"
            | "find_custom"
            | "rfind"
            | "rfind_custom"
            | "pop_front"
            | "pop_back"
            | "pop_at"
            | "has"
            | "sort"
            | "sort_custom"
            | "shuffle"
            | "bsearch"
            | "bsearch_custom"
            | "reverse"
            | "duplicate"
            | "duplicate_deep"
            | "slice"
            | "filter"
            | "map"
            | "any"
            | "all"
            | "reduce"
            | "max"
            | "min"
            | "is_typed"
            | "is_same_typed"
            | "get_typed_builtin"
            | "get_typed_class_name"
            | "get_typed_script"
            | "make_read_only"
            | "is_read_only"
            | "sum"
            | "avg"
            | "count"
            | "each"
            | "pluck"
            | "first"
            | "offsetExists"
            | "offsetGet"
            | "offsetSet"
            | "offsetUnset"
            | "getIterator"
    )
}

fn is_skipped_builtin_class(name: &str) -> bool {
    matches!(
        name,
        "Nil"
            | "bool"
            | "int"
            | "float"
            | "String"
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
