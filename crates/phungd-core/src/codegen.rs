use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::error::{Span, TranspileError};
use crate::symbols::{EnumKind, SignalParamInfo, SignalSig, SymbolTable, parse_signal_attr_params};

pub struct Codegen {
    out: String,
    indent: usize,
    symbols: SymbolTable,
    current_class: Option<String>,
    scopes: Vec<HashMap<String, Option<TypeExpr>>>,
    const_types: HashMap<String, TypeExpr>,
    prop_types: HashMap<String, TypeExpr>,
    method_return_types: HashMap<String, TypeExpr>,
    current_return_type: Option<TypeExpr>,
}

impl Codegen {
    pub fn new() -> Self {
        Self::with_symbols(&SymbolTable::new())
    }

    pub fn with_symbols(symbols: &SymbolTable) -> Self {
        Self {
            out: String::new(),
            indent: 0,
            symbols: symbols.clone(),
            current_class: None,
            scopes: Vec::new(),
            const_types: HashMap::new(),
            prop_types: HashMap::new(),
            method_return_types: HashMap::new(),
            current_return_type: None,
        }
    }

    pub fn generate(mut self, file: &File) -> Result<String, TranspileError> {
        self.symbols.register_file(file);
        match &file.item {
            FileItem::Class(class) => {
                self.current_class = Some(class.name.clone());
                let expanded = self.expand_class_traits(class)?;
                self.validate_implements(&expanded)?;
                self.collect_class_signatures(&expanded);
                self.emit_class(&expanded)?;
            }
            FileItem::Enum(enum_decl) => {
                self.current_class = Some(enum_decl.name.clone());
                self.emit_enum(enum_decl)?;
            }
            FileItem::Interface(_) | FileItem::Trait(_) => {
                // Interfaces and Traits are compile-time constructs erased/inlined with zero runtime cost.
                return Ok(String::new());
            }
        }
        Ok(self.out)
    }

    /// Expand all `use TraitName;` declarations into inline class members (zero-cost mixin).
    fn expand_class_traits(&self, class: &ClassDecl) -> Result<ClassDecl, TranspileError> {
        let has_trait_use = class
            .members
            .iter()
            .any(|m| matches!(m, ClassMember::TraitUse(_)));
        if !has_trait_use {
            return Ok(class.clone());
        }

        // Collect names defined directly on the class so class members override trait members
        let mut own_consts: HashSet<String> = HashSet::new();
        let mut own_props: HashSet<String> = HashSet::new();
        let mut own_methods: HashSet<String> = HashSet::new();

        for m in &class.members {
            match m {
                ClassMember::Const(c) => {
                    own_consts.insert(c.name.clone());
                }
                ClassMember::Property(p) => {
                    own_props.insert(p.name.clone());
                }
                ClassMember::Method(md) => {
                    own_methods.insert(md.name.clone());
                    if md.name == "__construct" {
                        for p in &md.params {
                            if p.visibility.is_some() {
                                own_props.insert(p.name.clone());
                            }
                        }
                    }
                }
                ClassMember::TraitUse(_) => {}
            }
        }

        let mut trait_consts: Vec<ClassMember> = Vec::new();
        let mut trait_props: Vec<ClassMember> = Vec::new();
        let mut trait_signals: Vec<ClassMember> = Vec::new();
        let mut trait_methods: Vec<ClassMember> = Vec::new();

        let mut seen_trait_consts: HashMap<String, String> = HashMap::new();
        let mut seen_trait_props: HashMap<String, String> = HashMap::new();
        let mut seen_trait_methods: HashMap<String, String> = HashMap::new();
        let mut included_traits: HashSet<String> = HashSet::new();

        for m in &class.members {
            if let ClassMember::TraitUse(tu) = m {
                for tname in &tu.traits {
                    let mut stack = Vec::new();
                    self.collect_trait_members(
                        tname,
                        tu.span,
                        &mut stack,
                        &mut included_traits,
                        &own_consts,
                        &own_props,
                        &own_methods,
                        &mut seen_trait_consts,
                        &mut seen_trait_props,
                        &mut seen_trait_methods,
                        &mut trait_consts,
                        &mut trait_props,
                        &mut trait_signals,
                        &mut trait_methods,
                    )?;
                }
            }
        }

        // Assemble final member list cleanly ordered: consts -> properties -> signals -> methods
        let mut final_consts = trait_consts;
        let mut final_props = trait_props;
        let mut final_signals = trait_signals;
        let mut final_methods = trait_methods;

        for m in &class.members {
            match m {
                ClassMember::Const(_) => final_consts.push(m.clone()),
                ClassMember::Property(p) if is_signal_property(p) => final_signals.push(m.clone()),
                ClassMember::Property(_) => final_props.push(m.clone()),
                ClassMember::Method(md) if is_signal_method(md) => final_signals.push(m.clone()),
                ClassMember::Method(_) => final_methods.push(m.clone()),
                ClassMember::TraitUse(_) => {}
            }
        }

        let mut members = Vec::with_capacity(
            final_consts.len() + final_props.len() + final_signals.len() + final_methods.len(),
        );
        members.extend(final_consts);
        members.extend(final_props);
        members.extend(final_signals);
        members.extend(final_methods);

        let mut expanded = class.clone();
        expanded.members = members;
        Ok(expanded)
    }

    #[allow(clippy::too_many_arguments)]
    fn collect_trait_members(
        &self,
        trait_name: &str,
        use_span: Span,
        stack: &mut Vec<String>,
        included_traits: &mut HashSet<String>,
        own_consts: &HashSet<String>,
        own_props: &HashSet<String>,
        own_methods: &HashSet<String>,
        seen_consts: &mut HashMap<String, String>,
        seen_props: &mut HashMap<String, String>,
        seen_methods: &mut HashMap<String, String>,
        out_consts: &mut Vec<ClassMember>,
        out_props: &mut Vec<ClassMember>,
        out_signals: &mut Vec<ClassMember>,
        out_methods: &mut Vec<ClassMember>,
    ) -> Result<(), TranspileError> {
        if stack.iter().any(|s| s == trait_name) {
            return Err(TranspileError::codegen(
                format!("Circular trait dependency detected involving `{trait_name}`"),
                Some(use_span),
            ));
        }
        if !included_traits.insert(trait_name.to_string()) {
            // Diamond trait inclusion: already expanded once
            return Ok(());
        }
        let Some(trait_decl) = self.symbols.get_trait(trait_name) else {
            return Err(TranspileError::codegen(
                format!("Trait `{trait_name}` not found"),
                Some(use_span),
            ));
        };

        stack.push(trait_name.to_string());
        for member in &trait_decl.members {
            match member {
                ClassMember::TraitUse(nested) => {
                    for nested_name in &nested.traits {
                        self.collect_trait_members(
                            nested_name,
                            nested.span,
                            stack,
                            included_traits,
                            own_consts,
                            own_props,
                            own_methods,
                            seen_consts,
                            seen_props,
                            seen_methods,
                            out_consts,
                            out_props,
                            out_signals,
                            out_methods,
                        )?;
                    }
                }
                ClassMember::Const(c) => {
                    if own_consts.contains(&c.name) {
                        continue;
                    }
                    if let Some(prev) = seen_consts.get(&c.name) {
                        return Err(TranspileError::codegen(
                            format!(
                                "Trait constant collision: `{}` is defined in both `{prev}` and `{trait_name}`",
                                c.name
                            ),
                            Some(use_span),
                        ));
                    }
                    seen_consts.insert(c.name.clone(), trait_name.to_string());
                    out_consts.push(member.clone());
                }
                ClassMember::Property(p) => {
                    if own_props.contains(&p.name) {
                        continue;
                    }
                    if let Some(prev) = seen_props.get(&p.name) {
                        return Err(TranspileError::codegen(
                            format!(
                                "Trait property collision: `${}` is defined in both `{prev}` and `{trait_name}`",
                                p.name
                            ),
                            Some(use_span),
                        ));
                    }
                    seen_props.insert(p.name.clone(), trait_name.to_string());
                    if is_signal_property(p) {
                        out_signals.push(member.clone());
                    } else {
                        out_props.push(member.clone());
                    }
                }
                ClassMember::Method(m) => {
                    if own_methods.contains(&m.name) {
                        continue;
                    }
                    if let Some(prev) = seen_methods.get(&m.name) {
                        return Err(TranspileError::codegen(
                            format!(
                                "Trait method collision: `{}()` is defined in both `{prev}` and `{trait_name}`; override it in the class to resolve",
                                m.name
                            ),
                            Some(use_span),
                        ));
                    }
                    seen_methods.insert(m.name.clone(), trait_name.to_string());
                    if is_signal_method(m) {
                        out_signals.push(member.clone());
                    } else {
                        out_methods.push(member.clone());
                    }
                }
            }
        }
        stack.pop();
        Ok(())
    }

    fn validate_implements(&self, class: &ClassDecl) -> Result<(), TranspileError> {
        for iface_name in &class.implements {
            if !self.symbols.is_interface(iface_name) {
                continue;
            }
            let required = self.symbols.all_interface_methods(iface_name);
            for req in required {
                let found = class.members.iter().find_map(|m| match m {
                    ClassMember::Method(method) if method.name == req.name => Some(method),
                    _ => None,
                });
                let Some(method) = found else {
                    return Err(TranspileError::codegen(
                        format!(
                            "Class `{}` implements `{}` but does not implement required method `{}()`",
                            class.name, iface_name, req.name
                        ),
                        Some(class.span),
                    ));
                };
                if method.is_static != req.is_static {
                    return Err(TranspileError::codegen(
                        format!(
                            "Method `{}::{}()` static modifier does not match interface `{}`",
                            class.name, req.name, iface_name
                        ),
                        Some(method.span),
                    ));
                }
                let impl_required = method.params.iter().filter(|p| p.default.is_none()).count();
                let impl_total = method.params.len();
                if impl_required > req.required_params || impl_total < req.required_params {
                    return Err(TranspileError::codegen(
                        format!(
                            "Method `{}::{}()` parameter count is incompatible with interface `{}` (expected at least {} parameter(s))",
                            class.name, req.name, iface_name, req.required_params
                        ),
                        Some(method.span),
                    ));
                }
            }
        }
        Ok(())
    }

    fn emit_enum(&mut self, e: &EnumDecl) -> Result<(), TranspileError> {
        for attr in &e.attributes {
            if attr.name == "Tool" {
                self.out.push_str("@tool\n");
            }
        }
        self.out.push_str(&format!("class_name {}\n", e.name));
        self.out.push_str("extends RefCounted\n");

        let case_names: Vec<&str> = e.cases.iter().map(|c| c.name.as_str()).collect();
        let cases_list = case_names.join(", ");

        match e.backing_type {
            None | Some(EnumBackingType::Int) => {
                self.out.push_str("\nenum Type {\n");
                for case in &e.cases {
                    if let Some(val) = &case.value {
                        let rendered = self.render_expr(val, None)?;
                        self.out.push_str(&format!("\t{} = {rendered},\n", case.name));
                    } else {
                        self.out.push_str(&format!("\t{},\n", case.name));
                    }
                }
                self.out.push_str("}\n");

                if !e.cases.is_empty() {
                    self.out.push('\n');
                    for case in &e.cases {
                        self.out
                            .push_str(&format!("const {} := Type.{}\n", case.name, case.name));
                    }
                }

                self.out.push_str(&format!(
                    "\n\nstatic func cases() -> Array[Type]:\n\treturn [{cases_list}]\n"
                ));

                if matches!(e.backing_type, Some(EnumBackingType::Int)) {
                    self.out.push_str(&format!(
                        "\n\nstatic func from(value: int) -> Type:\n\tassert(Type.values().has(value), \"Invalid {} value: %s\" % [value])\n\treturn value as Type\n",
                        e.name
                    ));
                    self.out.push_str(
                        "\n\nstatic func try_from(value: int):\n\treturn value as Type if Type.values().has(value) else null\n",
                    );
                }
            }
            Some(EnumBackingType::String) => {
                if !e.cases.is_empty() {
                    self.out.push('\n');
                    for case in &e.cases {
                        let Some(val) = &case.value else {
                            return Err(TranspileError::codegen(
                                format!(
                                    "String-backed enum case `{}::{}` must have a value",
                                    e.name, case.name
                                ),
                                Some(case.span),
                            ));
                        };
                        let rendered = self.render_expr(val, None)?;
                        self.out
                            .push_str(&format!("const {}: String = {rendered}\n", case.name));
                    }
                }

                if e.cases.is_empty() {
                    self.out.push_str("\nconst _CASE_NAMES: Dictionary = {}\n");
                } else {
                    self.out.push_str("\nconst _CASE_NAMES: Dictionary = {\n");
                    for case in &e.cases {
                        self.out
                            .push_str(&format!("\t{}: \"{}\",\n", case.name, case.name));
                    }
                    self.out.push_str("}\n");
                }

                self.out.push_str(&format!(
                    "\n\nstatic func cases() -> Array[String]:\n\treturn [{cases_list}]\n"
                ));
                self.out.push_str(&format!(
                    "\n\nstatic func from(value: String) -> String:\n\tassert(_CASE_NAMES.has(value), \"Invalid {} value: %s\" % [value])\n\treturn value\n",
                    e.name
                ));
                self.out.push_str(
                    "\n\nstatic func try_from(value: String):\n\treturn value if _CASE_NAMES.has(value) else null\n",
                );
            }
        }

        for m in &e.methods {
            self.out.push_str("\n\n");
            self.emit_method(m)?;
        }

        Ok(())
    }

    fn collect_class_signatures(&mut self, class: &ClassDecl) {
        for member in &class.members {
            match member {
                ClassMember::Const(c) => {
                    let init_expr = c
                        .attributes
                        .iter()
                        .find(|a| a.name == "Init")
                        .and_then(|a| a.args.first())
                        .or(c.value.as_ref());
                    let doc_ty = c.doc.as_ref().and_then(|d| d.find_var(&c.name)).cloned();
                    let explicit_non_array = c
                        .ty
                        .as_ref()
                        .filter(|t| !matches!(t, TypeExpr::Named(n) if n == "array"))
                        .cloned();
                    let ty = doc_ty
                        .or(explicit_non_array)
                        .or_else(|| {
                            init_expr.and_then(|v| {
                                if let Some(elem) = self.infer_iterable_element_type(v) {
                                    Some(TypeExpr::Generic {
                                        name: "GDArray".to_string(),
                                        args: vec![elem],
                                    })
                                } else {
                                    self.infer_expr_type(v)
                                }
                            })
                        })
                        .or_else(|| c.ty.clone());
                    if let Some(t) = ty {
                        self.const_types.insert(c.name.clone(), t);
                    }
                }
                ClassMember::Property(p) => {
                    if is_signal_property(p) {
                        self.prop_types
                            .insert(p.name.clone(), TypeExpr::Named("Signal".to_string()));
                    } else {
                        let ty = resolve_member_type(
                            p.ty.as_ref(),
                            p.doc.as_ref().and_then(|d| d.find_var(&p.name)),
                        );
                        if let Some(t) = ty {
                            self.prop_types.insert(p.name.clone(), t);
                        }
                    }
                }
                ClassMember::Method(m) => {
                    if !is_signal_method(m) {
                        let ret = resolve_member_type(
                            m.return_type.as_ref(),
                            m.doc.as_ref().and_then(|d| d.return_type.as_ref()),
                        );
                        if let Some(t) = ret {
                            self.method_return_types.insert(m.name.clone(), t);
                        }
                    }
                    if m.name == "__construct" {
                        for p in &m.params {
                            if p.visibility.is_some() {
                                let ty = resolve_member_type(
                                    p.ty.as_ref(),
                                    m.doc.as_ref().and_then(|d| d.find_param(&p.name)),
                                );
                                if let Some(t) = ty {
                                    self.prop_types.insert(p.name.clone(), t);
                                }
                            }
                        }
                    }
                }
                ClassMember::TraitUse(_) => {}
            }
        }
    }

    fn emit_class(&mut self, class: &ClassDecl) -> Result<(), TranspileError> {
        // Class-level annotations (@tool, @icon) must appear before class_name
        for attr in &class.attributes {
            match attr.name.as_str() {
                "Tool" => {
                    self.out.push_str("@tool\n");
                }
                "Icon" => {
                    if let Some(arg) = attr.args.first() {
                        let path = self.render_expr(arg, None)?;
                        self.out.push_str(&format!("@icon({path})\n"));
                    }
                }
                _ => {}
            }
        }

        self.out.push_str(&format!("class_name {}\n", class.name));
        if let Some(parent) = &class.parent {
            let gd_parent = map_class_name(parent);
            self.out.push_str(&format!("extends {gd_parent}\n"));
        }

        // Collect constructor-promoted properties to emit as class properties
        let mut promoted_props: Vec<PropertyDecl> = Vec::new();
        for member in &class.members {
            if let ClassMember::Method(m) = member {
                if m.name == "__construct" {
                    for p in &m.params {
                        if let Some(vis) = p.visibility {
                            let ty = resolve_member_type(
                                p.ty.as_ref(),
                                m.doc.as_ref().and_then(|d| d.find_param(&p.name)),
                            );
                            promoted_props.push(PropertyDecl {
                                attributes: p.attributes.clone(),
                                doc: None,
                                visibility: vis,
                                set_visibility: p.set_visibility,
                                is_static: false,
                                is_readonly: p.is_readonly,
                                ty,
                                name: p.name.clone(),
                                default: p.default.clone(),
                                hooks: Vec::new(),
                                span: p.span,
                            });
                        }
                    }
                }
            }
        }

        let mut prev_was_method = false;
        let mut prev_was_const = false;
        let mut prev_was_prop = false;
        let mut emitted_promoted = false;

        for (idx, member) in class.members.iter().enumerate() {
            match member {
                ClassMember::Const(c) => {
                    if idx == 0 || !prev_was_const {
                        self.out.push('\n');
                    }
                    self.emit_const(c)?;
                    prev_was_const = true;
                    prev_was_prop = false;
                    prev_was_method = false;
                }
                ClassMember::Property(p) => {
                    if is_signal_property(p) {
                        if idx == 0 || prev_was_method {
                            self.out.push('\n');
                        }
                        self.emit_signal_property(p)?;
                        prev_was_const = false;
                        prev_was_prop = false;
                        prev_was_method = false;
                    } else {
                        if idx == 0 || !prev_was_prop {
                            self.out.push('\n');
                        }
                        self.emit_property(p)?;
                        prev_was_const = false;
                        prev_was_prop = true;
                        prev_was_method = false;
                    }
                }
                ClassMember::Method(m) => {
                    if !emitted_promoted && !promoted_props.is_empty() {
                        if !prev_was_prop {
                            self.out.push('\n');
                        }
                        for pp in &promoted_props {
                            self.emit_property(pp)?;
                        }
                        emitted_promoted = true;
                    }
                    if is_signal_method(m) {
                        if idx == 0 || prev_was_method {
                            self.out.push('\n');
                        }
                        self.emit_signal(m)?;
                        prev_was_const = false;
                        prev_was_prop = false;
                        prev_was_method = false;
                    } else {
                        self.out.push_str("\n\n");
                        self.emit_method(m)?;
                        prev_was_const = false;
                        prev_was_prop = false;
                        prev_was_method = true;
                    }
                }
                ClassMember::TraitUse(_) => {}
            }
        }

        if !emitted_promoted && !promoted_props.is_empty() {
            if !prev_was_prop {
                self.out.push('\n');
            }
            for pp in &promoted_props {
                self.emit_property(pp)?;
            }
        }

        Ok(())
    }

    fn emit_const(&mut self, c: &ConstDecl) -> Result<(), TranspileError> {
        let init_attr = c.attributes.iter().find(|a| a.name == "Init");
        let resolved_ty = resolve_member_type(
            c.ty.as_ref(),
            c.doc.as_ref().and_then(|d| d.find_var(&c.name)),
        )
        .or_else(|| {
            init_attr
                .and_then(|a| a.args.first())
                .and_then(|v| self.infer_expr_type(v))
        });
        let type_ann = resolved_ty
            .as_ref()
            .and_then(|t| render_gd_type(t, &self.symbols))
            .map(|t| format!(": {t}"))
            .unwrap_or_default();

        // Check for #[Preload('res://...')]
        if let Some(preload_attr) = c.attributes.iter().find(|a| a.name == "Preload") {
            let Some(path_expr) = preload_attr.args.first() else {
                return Err(TranspileError::codegen(
                    "#[Preload] requires a resource path argument",
                    Some(preload_attr.span),
                ));
            };
            let path = self.render_expr(path_expr, None)?;
            self.out
                .push_str(&format!("const {}{type_ann} = preload({path})\n", c.name));
            return Ok(());
        }

        // Check for #[Init(expr)] — allows `new Vector2i(...)` / `new Color(...)` in PHP-valid consts
        if let Some(attr) = init_attr {
            let Some(val_expr) = attr.args.first() else {
                return Err(TranspileError::codegen(
                    "#[Init] requires an initializer expression argument",
                    Some(attr.span),
                ));
            };
            let rendered = self.render_expr_multiline(val_expr, resolved_ty.as_ref(), 0)?;
            self.out
                .push_str(&format!("const {}{type_ann} = {rendered}\n", c.name));
            return Ok(());
        }

        if let Some(val) = &c.value {
            let rendered = self.render_expr_multiline(val, resolved_ty.as_ref(), 0)?;
            self.out
                .push_str(&format!("const {}{type_ann} = {rendered}\n", c.name));
        } else {
            return Err(TranspileError::codegen(
                format!("Constant `{}` must have a value, #[Init], or #[Preload] attribute", c.name),
                Some(c.span),
            ));
        }
        Ok(())
    }

    fn emit_property(&mut self, p: &PropertyDecl) -> Result<(), TranspileError> {
        check_gd_reserved(&p.name, p.span)?;
        let mut onready_expr: Option<String> = None;
        let mut init_attr_expr: Option<&Expr> = None;

        for attr in &p.attributes {
            match attr.name.as_str() {
                "Init" => {
                    let Some(expr) = attr.args.first() else {
                        return Err(TranspileError::codegen(
                            "#[Init] requires an initializer expression argument",
                            Some(attr.span),
                        ));
                    };
                    init_attr_expr = Some(expr);
                }
                "Export" => {
                    self.out.push_str("@export\n");
                }
                "ExportRange" => {
                    self.emit_annotation_with_args("@export_range", &attr.args)?;
                }
                "ExportGroup" => {
                    self.emit_annotation_with_args("@export_group", &attr.args)?;
                }
                "ExportSubgroup" => {
                    self.emit_annotation_with_args("@export_subgroup", &attr.args)?;
                }
                "ExportCategory" => {
                    self.emit_annotation_with_args("@export_category", &attr.args)?;
                }
                "ExportFlags" => {
                    self.emit_annotation_with_args("@export_flags", &attr.args)?;
                }
                "ExportFile" => {
                    self.emit_annotation_with_args("@export_file", &attr.args)?;
                }
                "ExportDir" => {
                    self.out.push_str("@export_dir\n");
                }
                "ExportMultiline" => {
                    self.out.push_str("@export_multiline\n");
                }
                "ExportColorNoAlpha" => {
                    self.out.push_str("@export_color_no_alpha\n");
                }
                "ExportNodePath" => {
                    self.emit_annotation_with_args("@export_node_path", &attr.args)?;
                }
                "OnReady" => {
                    self.out.push_str("@onready ");
                    if let Some(Expr::Str(path, _)) = attr.args.first() {
                        if path.starts_with('%') || path.starts_with('$') {
                            onready_expr = Some(path.clone());
                        } else if !path.is_empty() {
                            onready_expr = Some(format!("${path}"));
                        }
                    } else if let Some(expr) = attr.args.first() {
                        onready_expr = Some(self.render_expr(expr, None)?);
                    }
                }
                _ => {}
            }
        }

        let resolved_ty = resolve_member_type(
            p.ty.as_ref(),
            p.doc.as_ref().and_then(|d| d.find_var(&p.name)),
        );
        let type_ann = resolved_ty
            .as_ref()
            .and_then(|t| render_gd_type(t, &self.symbols))
            .map(|t| format!(": {t}"))
            .unwrap_or_default();

        let static_kw = if p.is_static { "static " } else { "" };
        self.out
            .push_str(&format!("{static_kw}var {}{type_ann}", p.name));

        if let Some(init) = onready_expr {
            self.out.push_str(&format!(" = {init}"));
        } else if let Some(init_expr) = init_attr_expr {
            let rendered = self.render_expr_multiline(init_expr, resolved_ty.as_ref(), 0)?;
            self.out.push_str(&format!(" = {rendered}"));
        } else if let Some(default) = &p.default {
            let rendered = self.render_expr_multiline(default, resolved_ty.as_ref(), 0)?;
            self.out.push_str(&format!(" = {rendered}"));
        }

        if p.hooks.is_empty() {
            self.out.push('\n');
        } else {
            self.out.push_str(":\n");
            self.indent += 1;
            for hook in &p.hooks {
                self.emit_property_hook(hook)?;
            }
            self.indent -= 1;
        }
        Ok(())
    }

    fn emit_property_hook(&mut self, hook: &PropertyHook) -> Result<(), TranspileError> {
        self.push_scope();
        match hook.kind {
            PropertyHookKind::Get => {
                self.write_indent();
                self.out.push_str("get:\n");
            }
            PropertyHookKind::Set => {
                let param_name = hook
                    .param
                    .as_ref()
                    .map(|p| p.name.as_str())
                    .unwrap_or("value");
                let param_ty = hook.param.as_ref().and_then(|p| p.ty.clone());
                self.declare_var(param_name, param_ty);
                self.write_indent();
                self.out.push_str(&format!("set({param_name}):\n"));
            }
        }
        self.indent += 1;
        match &hook.body {
            PropertyHookBody::Expr(expr) => {
                self.write_indent();
                let rendered = self.render_expr(expr, None)?;
                if hook.kind == PropertyHookKind::Get {
                    self.out.push_str(&format!("return {rendered}\n"));
                } else {
                    self.out.push_str(&format!("{rendered}\n"));
                }
            }
            PropertyHookBody::Block(stmts) => {
                self.emit_stmts(stmts)?;
            }
        }
        self.indent -= 1;
        self.pop_scope();
        Ok(())
    }

    fn emit_signal(&mut self, m: &MethodDecl) -> Result<(), TranspileError> {
        check_gd_reserved(&m.name, m.span)?;
        let mut params = Vec::new();
        for p in &m.params {
            check_gd_reserved(&p.name, p.span)?;
            let ty = resolve_member_type(
                p.ty.as_ref(),
                m.doc.as_ref().and_then(|d| d.find_param(&p.name)),
            );
            let ann = ty
                .as_ref()
                .and_then(|t| render_gd_type(t, &self.symbols))
                .map(|t| format!(": {t}"))
                .unwrap_or_default();
            params.push(format!("{}{ann}", p.name));
        }
        if params.is_empty() {
            self.out.push_str(&format!("signal {}\n", m.name));
        } else {
            self.out
                .push_str(&format!("signal {}({})\n", m.name, params.join(", ")));
        }
        Ok(())
    }

    fn emit_signal_property(&mut self, p: &PropertyDecl) -> Result<(), TranspileError> {
        check_gd_reserved(&p.name, p.span)?;
        let sig_attr = p
            .attributes
            .iter()
            .find(|a| a.name == "Signal")
            .expect("emit_signal_property requires #[Signal]");
        let sig_params = parse_signal_attr_params(sig_attr)?;
        let mut params = Vec::new();
        for sp in &sig_params {
            check_gd_reserved(&sp.name, p.span)?;
            let ann = sp
                .ty
                .as_ref()
                .and_then(|t| render_gd_type(t, &self.symbols))
                .map(|t| format!(": {t}"))
                .unwrap_or_default();
            params.push(format!("{}{ann}", sp.name));
        }
        if params.is_empty() {
            self.out.push_str(&format!("signal {}\n", p.name));
        } else {
            self.out
                .push_str(&format!("signal {}({})\n", p.name, params.join(", ")));
        }
        Ok(())
    }

    fn emit_annotation_with_args(
        &mut self,
        name: &str,
        args: &[Expr],
    ) -> Result<(), TranspileError> {
        if args.is_empty() {
            self.out.push_str(&format!("{name}\n"));
        } else {
            let rendered: Result<Vec<String>, _> =
                args.iter().map(|a| self.render_expr(a, None)).collect();
            self.out
                .push_str(&format!("{name}({})\n", rendered?.join(", ")));
        }
        Ok(())
    }

    fn emit_method(&mut self, m: &MethodDecl) -> Result<(), TranspileError> {
        // Method-level annotations (e.g. #[Rpc(...)])
        for attr in &m.attributes {
            if attr.name == "Rpc" {
                self.emit_annotation_with_args("@rpc", &attr.args)?;
            }
        }

        let is_ctor = m.name == "__construct";
        let gd_name = if is_ctor { "_init" } else { m.name.as_str() };

        let mut param_strs = Vec::new();
        let mut promoted_assigns: Vec<String> = Vec::new();
        self.push_scope();
        for p in &m.params {
            check_gd_reserved(&p.name, p.span)?;
            let ty = resolve_member_type(
                p.ty.as_ref(),
                m.doc.as_ref().and_then(|d| d.find_param(&p.name)),
            );
            self.declare_var(&p.name, ty.clone());
            let ann = ty
                .as_ref()
                .and_then(|t| render_gd_type(t, &self.symbols))
                .map(|t| format!(": {t}"))
                .unwrap_or_default();
            let def = if let Some(d) = &p.default {
                format!(" = {}", self.render_expr(d, ty.as_ref())?)
            } else {
                String::new()
            };
            param_strs.push(format!("{}{ann}{def}", p.name));
            if is_ctor && p.visibility.is_some() {
                promoted_assigns.push(p.name.clone());
            }
        }

        let resolved_ret = resolve_member_type(
            m.return_type.as_ref(),
            m.doc.as_ref().and_then(|d| d.return_type.as_ref()),
        );
        let ret_ann = resolved_ret
            .as_ref()
            .and_then(|t| render_gd_type(t, &self.symbols))
            .map(|t| format!(" -> {t}"))
            .unwrap_or_default();

        let static_kw = if m.is_static { "static " } else { "" };
        self.out.push_str(&format!(
            "{static_kw}func {gd_name}({}){ret_ann}:\n",
            param_strs.join(", ")
        ));

        self.current_return_type = resolved_ret;
        self.indent += 1;
        if !promoted_assigns.is_empty() {
            for pname in &promoted_assigns {
                self.write_indent();
                self.out.push_str(&format!("self.{pname} = {pname}\n"));
            }
            if !m.body.is_empty() {
                self.emit_stmts(&m.body)?;
            }
        } else {
            self.emit_stmts(&m.body)?;
        }
        self.indent -= 1;
        self.current_return_type = None;
        self.pop_scope();
        Ok(())
    }

    fn emit_stmts(&mut self, stmts: &[Stmt]) -> Result<(), TranspileError> {
        if stmts.is_empty() {
            self.write_indent();
            self.out.push_str("pass\n");
            return Ok(());
        }
        for stmt in stmts {
            self.emit_stmt(stmt)?;
        }
        Ok(())
    }

    fn emit_stmt(&mut self, stmt: &Stmt) -> Result<(), TranspileError> {
        match stmt {
            Stmt::Return { value, .. } => {
                if let Some(Expr::Match { subject, arms, .. }) = value {
                    self.emit_return_match(subject, arms)?;
                    return Ok(());
                }
                self.write_indent();
                if let Some(v) = value {
                    let expected = self.current_return_type.clone();
                    let rendered = self.render_expr(v, expected.as_ref())?;
                    self.out.push_str(&format!("return {rendered}\n"));
                } else {
                    self.out.push_str("return\n");
                }
            }
            Stmt::Assign {
                doc,
                target,
                op,
                value,
                ..
            } => {
                self.emit_assign_stmt(doc.as_ref(), target, *op, value)?;
            }
            Stmt::Expr(expr, _) => {
                // Special case: `$arr->each($fn);` as statement -> native `for` loop
                if let Expr::MethodCall {
                    target,
                    method,
                    args,
                    ..
                } = expr
                {
                    if method == "each" && args.len() == 1 {
                        let t = self.render_expr(target, None)?;
                        let f = self.render_expr(&args[0], None)?;
                        let f_call = if matches!(args[0], Expr::ArrowFn { .. } | Expr::Closure { .. }) {
                            format!("({f}).call(__item)")
                        } else {
                            format!("{f}.call(__item)")
                        };
                        self.write_indent();
                        self.out.push_str(&format!("for __item in {t}:\n"));
                        self.indent += 1;
                        self.write_indent();
                        self.out.push_str(&format!("{f_call}\n"));
                        self.indent -= 1;
                        return Ok(());
                    }
                }
                if let Expr::PostfixInc { target, is_dec, .. } | Expr::PrefixInc { target, is_dec, .. } = expr {
                    let t = self.render_expr(target, None)?;
                    let op = if *is_dec { "-=" } else { "+=" };
                    self.write_indent();
                    self.out.push_str(&format!("{t} {op} 1\n"));
                    return Ok(());
                }
                self.write_indent();
                let rendered = self.render_expr(expr, None)?;
                self.out.push_str(&format!("{rendered}\n"));
            }
            Stmt::If {
                cond,
                then_body,
                elseifs,
                else_body,
                ..
            } => {
                self.write_indent();
                let c = self.render_expr(cond, None)?;
                self.out.push_str(&format!("if {c}:\n"));
                self.indent += 1;
                self.push_scope();
                self.emit_stmts(then_body)?;
                self.pop_scope();
                self.indent -= 1;

                for (ec, eb) in elseifs {
                    self.write_indent();
                    let ec_str = self.render_expr(ec, None)?;
                    self.out.push_str(&format!("elif {ec_str}:\n"));
                    self.indent += 1;
                    self.push_scope();
                    self.emit_stmts(eb)?;
                    self.pop_scope();
                    self.indent -= 1;
                }

                if let Some(eb) = else_body {
                    self.write_indent();
                    self.out.push_str("else:\n");
                    self.indent += 1;
                    self.push_scope();
                    self.emit_stmts(eb)?;
                    self.pop_scope();
                    self.indent -= 1;
                }
            }
            Stmt::While { cond, body, .. } => {
                self.write_indent();
                let c = self.render_expr(cond, None)?;
                self.out.push_str(&format!("while {c}:\n"));
                self.indent += 1;
                self.push_scope();
                self.emit_stmts(body)?;
                self.pop_scope();
                self.indent -= 1;
            }
            Stmt::For {
                init,
                cond,
                update,
                body,
                ..
            } => {
                self.emit_for_stmt(init.as_deref(), cond.as_ref(), update.as_ref(), body)?;
            }
            Stmt::Foreach {
                iter,
                key,
                value,
                body,
                span,
            } => {
                check_gd_reserved(value, *span)?;
                if let Some(k) = key {
                    check_gd_reserved(k, *span)?;
                }
                let iter_str = self.render_expr(iter, None)?;
                self.push_scope();
                if let Some(k) = key {
                    self.declare_var(k, None);
                    self.declare_var(value, None);
                    // Avoid evaluating complex iter expression twice
                    if is_simple_var_or_prop(iter) {
                        self.write_indent();
                        self.out.push_str(&format!("for {k} in {iter_str}:\n"));
                        self.indent += 1;
                        self.write_indent();
                        self.out.push_str(&format!("var {value} = {iter_str}[{k}]\n"));
                    } else {
                        self.write_indent();
                        self.out.push_str(&format!("var __iter = {iter_str}\n"));
                        self.write_indent();
                        self.out.push_str(&format!("for {k} in __iter:\n"));
                        self.indent += 1;
                        self.write_indent();
                        self.out.push_str(&format!("var {value} = __iter[{k}]\n"));
                    }
                    self.emit_stmts(body)?;
                    self.indent -= 1;
                } else {
                    let elem_ty = self.infer_iterable_element_type(iter);
                    let elem_ann = elem_ty
                        .as_ref()
                        .and_then(|t| render_gd_type(t, &self.symbols))
                        .map(|t| format!(": {t}"))
                        .unwrap_or_default();
                    self.declare_var(value, elem_ty);
                    self.write_indent();
                    self.out
                        .push_str(&format!("for {value}{elem_ann} in {iter_str}:\n"));
                    self.indent += 1;
                    self.emit_stmts(body)?;
                    self.indent -= 1;
                }
                self.pop_scope();
            }
            Stmt::Break(_) => {
                self.write_indent();
                self.out.push_str("break\n");
            }
            Stmt::Continue(_) => {
                self.write_indent();
                self.out.push_str("continue\n");
            }
        }
        Ok(())
    }

    fn emit_assign_stmt(
        &mut self,
        doc: Option<&crate::phpdoc::PhpDoc>,
        target: &Expr,
        op: AssignOp,
        value: &Expr,
    ) -> Result<(), TranspileError> {
        // `$arr[] = $val;` -> `arr.append(val)`
        if op == AssignOp::Assign {
            if let Expr::ArrayPush { target: arr_expr, .. } = target {
                let arr_s = self.render_expr(arr_expr, None)?;
                let val_s = self.render_expr(value, None)?;
                self.write_indent();
                self.out.push_str(&format!("{arr_s}.append({val_s})\n"));
                return Ok(());
            }
        }

        // Visibility check on writing to another class's property (private / protected / private(set) / readonly)
        if let Expr::PropAccess {
            target: obj,
            prop,
            span,
        } = target
        {
            self.check_prop_access_visibility(obj, prop, true, *span)?;
        } else if let Expr::StaticAccess {
            class,
            member,
            span,
        } = target
        {
            if let Expr::Ident(cls_name, _) = class.as_ref() {
                self.check_class_member_visibility(cls_name, member, true, *span)?;
            }
        }

        if op == AssignOp::Assign {
            if let Expr::Var(var_name, var_span) = target {
                if !self.is_var_declared(var_name) {
                    check_gd_reserved(var_name, *var_span)?;
                    let doc_ty = doc.and_then(|d| d.find_var(var_name)).cloned();
                    // Explicit `@var mixed` opts into Variant; otherwise prefer `@var`, falling back to static inference.
                    let effective_ty = match doc_ty {
                        Some(TypeExpr::Named(ref n)) if n == "mixed" => None,
                        Some(ty) => Some(ty),
                        None => self
                            .infer_expr_type(value)
                            .filter(|t| !matches!(t, TypeExpr::Named(n) if n == "void")),
                    };
                    let type_ann = effective_ty
                        .as_ref()
                        .and_then(|t| render_local_var_type(t, value, &self.symbols))
                        .map(|t| format!(": {t}"))
                        .unwrap_or_default();
                    let val_str = self.render_expr(value, effective_ty.as_ref())?;
                    self.declare_var(var_name, effective_ty);
                    self.write_indent();
                    self.out
                        .push_str(&format!("var {var_name}{type_ann} = {val_str}\n"));
                    return Ok(());
                }
            }
        }

        if op == AssignOp::CoalesceAssign {
            let t = self.render_expr(target, None)?;
            let v = self.render_expr(value, None)?;
            self.write_indent();
            self.out.push_str(&format!("if {t} == null:\n"));
            self.indent += 1;
            self.write_indent();
            self.out.push_str(&format!("{t} = {v}\n"));
            self.indent -= 1;
            return Ok(());
        }

        let t = self.render_expr(target, None)?;
        let v = self.render_expr(value, None)?;
        let op_str = match op {
            AssignOp::Assign => "=",
            AssignOp::AddAssign => "+=",
            AssignOp::SubAssign => "-=",
            AssignOp::MulAssign => "*=",
            AssignOp::DivAssign => "/=",
            AssignOp::ModAssign => "%=",
            AssignOp::ConcatAssign => "+=",
            AssignOp::CoalesceAssign => unreachable!(),
        };
        self.write_indent();
        self.out.push_str(&format!("{t} {op_str} {v}\n"));
        Ok(())
    }

    fn emit_return_match(&mut self, subject: &Expr, arms: &[MatchArm]) -> Result<(), TranspileError> {
        let expected = self.current_return_type.clone();
        let has_default = arms.iter().any(|a| a.conds.is_none());
        if matches!(subject, Expr::Bool(true, _)) {
            // `match (true)` -> if / elif / else chain
            for (idx, arm) in arms.iter().enumerate() {
                self.write_indent();
                match &arm.conds {
                    Some(conds) => {
                        let cond_strs: Result<Vec<String>, _> = conds
                            .iter()
                            .map(|c| self.render_expr(c, None))
                            .collect();
                        let joined = cond_strs?.join(" or ");
                        let kw = if idx == 0 { "if" } else { "elif" };
                        self.out.push_str(&format!("{kw} {joined}:\n"));
                    }
                    None => {
                        self.out.push_str("else:\n");
                    }
                }
                self.indent += 1;
                self.write_indent();
                let val = self.render_expr(&arm.body, expected.as_ref())?;
                self.out.push_str(&format!("return {val}\n"));
                self.indent -= 1;
            }
            if !has_default {
                self.write_indent();
                self.out.push_str("else:\n");
                self.indent += 1;
                self.write_indent();
                self.out.push_str("push_error(\"Unhandled match case\")\n");
                self.write_indent();
                let fallback = default_value_for_type(expected.as_ref(), &self.symbols);
                self.out.push_str(&format!("return {fallback}\n"));
                self.indent -= 1;
            }
            return Ok(());
        }

        // Value match -> GDScript `match` statement
        let subj_str = self.render_expr(subject, None)?;
        self.write_indent();
        self.out.push_str(&format!("match {subj_str}:\n"));
        self.indent += 1;
        for arm in arms {
            self.write_indent();
            match &arm.conds {
                Some(conds) => {
                    let pats: Result<Vec<String>, _> = conds
                        .iter()
                        .map(|c| self.render_expr(c, None))
                        .collect();
                    self.out.push_str(&format!("{}:\n", pats?.join(", ")));
                }
                None => {
                    self.out.push_str("_:\n");
                }
            }
            self.indent += 1;
            self.write_indent();
            let val = self.render_expr(&arm.body, expected.as_ref())?;
            self.out.push_str(&format!("return {val}\n"));
            self.indent -= 1;
        }
        // GDScript `match` does not perform exhaustiveness analysis on enums; emit a fallback arm
        // so exhaustive PHP `match` expressions compile cleanly in Godot 4.
        if !has_default {
            self.write_indent();
            self.out.push_str("_:\n");
            self.indent += 1;
            self.write_indent();
            self.out.push_str("push_error(\"Unhandled match case\")\n");
            self.write_indent();
            let fallback = default_value_for_type(expected.as_ref(), &self.symbols);
            self.out.push_str(&format!("return {fallback}\n"));
            self.indent -= 1;
        }
        self.indent -= 1;
        Ok(())
    }

    fn emit_for_stmt(
        &mut self,
        init: Option<&Stmt>,
        cond: Option<&Expr>,
        update: Option<&Expr>,
        body: &[Stmt],
    ) -> Result<(), TranspileError> {
        // Detect idiomatic `for ($i = $start; $i < $end; $i++)` -> `for i in range(start, end):`
        if let Some((var_name, start_expr, end_expr, inclusive)) =
            match_range_for(init, cond, update)
        {
            check_gd_reserved(var_name, start_expr.span())?;
            let start_s = self.render_expr(start_expr, None)?;
            let end_s = self.render_expr(end_expr, None)?;
            let range_end = if inclusive {
                format!("({end_s}) + 1")
            } else {
                end_s
            };
            self.write_indent();
            self.out
                .push_str(&format!("for {var_name} in range({start_s}, {range_end}):\n"));
            self.indent += 1;
            self.push_scope();
            self.declare_var(var_name, Some(TypeExpr::Named("int".to_string())));
            self.emit_stmts(body)?;
            self.pop_scope();
            self.indent -= 1;
            return Ok(());
        }

        // General fallback: init; while cond: body; update
        self.push_scope();
        if let Some(init_stmt) = init {
            self.emit_stmt(init_stmt)?;
        }
        let cond_str = match cond {
            Some(c) => self.render_expr(c, None)?,
            None => "true".to_string(),
        };
        self.write_indent();
        self.out.push_str(&format!("while {cond_str}:\n"));
        self.indent += 1;
        self.emit_stmts(body)?;
        if let Some(upd) = update {
            let upd_stmt = Stmt::Expr(upd.clone(), upd.span());
            self.emit_stmt(&upd_stmt)?;
        }
        self.indent -= 1;
        self.pop_scope();
        Ok(())
    }

    // =========================================================================
    // Expression Code Generation
    // =========================================================================

    fn render_expr(
        &self,
        expr: &Expr,
        expected_type: Option<&TypeExpr>,
    ) -> Result<String, TranspileError> {
        self.render_expr_multiline(expr, expected_type, self.indent)
    }

    fn render_expr_multiline(
        &self,
        expr: &Expr,
        expected_type: Option<&TypeExpr>,
        base_indent: usize,
    ) -> Result<String, TranspileError> {
        match expr {
            Expr::Int(v, _) | Expr::Float(v, _) => Ok(v.clone()),
            Expr::Str(s, _) => Ok(escape_gd_string(s)),
            Expr::InterpStr { parts, .. } => {
                let mut fmt = String::new();
                let mut args = Vec::new();
                for part in parts {
                    match part {
                        InterpPart::Lit(s) => {
                            // Escape literal `%` for GDScript's `%` formatting operator
                            fmt.push_str(&s.replace('%', "%%"));
                        }
                        InterpPart::Expr(e) => {
                            fmt.push_str("%s");
                            args.push(self.render_expr(e, None)?);
                        }
                    }
                }
                Ok(format!("{} % [{}]", escape_gd_string(&fmt), args.join(", ")))
            }
            Expr::Bool(b, _) => Ok(if *b { "true" } else { "false" }.to_string()),
            Expr::Null(_) => Ok("null".to_string()),
            Expr::Var(name, _) => Ok(name.clone()),
            Expr::Ident(name, _) => Ok(map_class_name(name).to_string()),
            Expr::This(_) => Ok("self".to_string()),
            Expr::SelfRef(_) => Ok("self".to_string()),
            Expr::ParentRef(_) => Ok("super".to_string()),
            Expr::Placeholder(sp) => Err(TranspileError::codegen(
                "Unexpected standalone placeholder `?` outside call arguments",
                Some(*sp),
            )),
            Expr::ArrayLit { items, .. } => {
                self.render_array_lit(items, expected_type, base_indent)
            }
            Expr::Unary { op, expr, .. } => {
                let effective = self.desugar_builtin_op_expr(expr);
                let check_expr = effective.as_ref().unwrap_or(expr.as_ref());
                let inner = self.render_expr(check_expr, None)?;
                let needs_parens = matches!(
                    check_expr,
                    Expr::Binary { .. }
                        | Expr::Unary { .. }
                        | Expr::Ternary { .. }
                        | Expr::Coalesce { .. }
                        | Expr::InstanceOf { .. }
                );
                let inner = if needs_parens {
                    format!("({inner})")
                } else {
                    inner
                };
                match op {
                    UnaryOp::Neg => Ok(format!("-{inner}")),
                    UnaryOp::Not => Ok(format!("not {inner}")),
                    UnaryOp::BitNot => Ok(format!("~{inner}")),
                }
            }
            Expr::Binary {
                op, left, right, ..
            } => {
                let prec = bin_prec(*op);
                let l = self.render_bin_operand(left, prec, false)?;
                let r = self.render_bin_operand(right, prec, true)?;
                let op_str = match op {
                    BinaryOp::Add => "+",
                    BinaryOp::Sub => "-",
                    BinaryOp::Mul => "*",
                    BinaryOp::Div => "/",
                    BinaryOp::Mod => "%",
                    BinaryOp::Pow => "**",
                    BinaryOp::Concat => "+",
                    BinaryOp::Eq => "==",
                    BinaryOp::Neq => "!=",
                    BinaryOp::Lt => "<",
                    BinaryOp::Le => "<=",
                    BinaryOp::Gt => ">",
                    BinaryOp::Ge => ">=",
                    BinaryOp::And => "and",
                    BinaryOp::Or => "or",
                    BinaryOp::BitAnd => "&",
                    BinaryOp::BitOr => "|",
                    BinaryOp::BitXor => "^",
                    BinaryOp::Shl => "<<",
                    BinaryOp::Shr => ">>",
                };
                Ok(format!("{l} {op_str} {r}"))
            }
            Expr::Cast { ty, expr, .. } => {
                let inner = self.render_expr(expr, None)?;
                let func = match ty.as_str() {
                    "int" => "int",
                    "float" => "float",
                    "bool" => "bool",
                    "string" => "str",
                    other => other,
                };
                Ok(format!("{func}({inner})"))
            }
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
                ..
            } => {
                let c = self.render_expr(cond, None)?;
                let t = self.render_expr(then_expr, expected_type)?;
                let e = self.render_expr(else_expr, expected_type)?;
                Ok(format!("{t} if {c} else {e}"))
            }
            Expr::Coalesce { left, right, .. } => {
                // `$dict[$k] ?? $def` -> `dict.get(k, def)`
                if let Expr::Index { target, index, .. } = left.as_ref() {
                    let t = self.render_expr(target, None)?;
                    let k = self.render_expr(index, None)?;
                    let d = self.render_expr(right, expected_type)?;
                    return Ok(format!("{t}.get({k}, {d})"));
                }
                // `$x ?? $def` -> `x if x != null else def` (or IIFE for complex expr)
                let d = self.render_expr(right, expected_type)?;
                if is_simple_var_or_prop(left) {
                    let l = self.render_expr(left, expected_type)?;
                    Ok(format!("({l} if {l} != null else {d})"))
                } else {
                    let l = self.render_expr(left, expected_type)?;
                    Ok(format!(
                        "(func(__v): return __v if __v != null else {d}).call({l})"
                    ))
                }
            }
            Expr::Pipe { left, right, .. } => self.render_pipe(left, right),
            Expr::Index { target, index, .. } => {
                let t = self.render_postfix_target(target)?;
                let i = self.render_expr(index, None)?;
                Ok(format!("{t}[{i}]"))
            }
            Expr::PropAccess { target, prop, span } => {
                self.check_prop_access_visibility(target, prop, false, *span)?;
                if prop == "value" || prop == "name" {
                    if let Some(target_ty) = self.infer_expr_type(target) {
                        if let Some(enum_name) = unwrap_named_type(&target_ty) {
                            if let Some(enum_kind) = self.symbols.get_enum(enum_name) {
                                if prop == "value" {
                                    return match enum_kind {
                                        EnumKind::Int | EnumKind::String => {
                                            self.render_postfix_target(target)
                                        }
                                        EnumKind::Pure => Err(TranspileError::codegen(
                                            format!(
                                                "Unit enum `{enum_name}` does not have a `->value` property"
                                            ),
                                            Some(*span),
                                        )),
                                    };
                                } else {
                                    let t = self.render_expr(target, None)?;
                                    return match enum_kind {
                                        EnumKind::Pure | EnumKind::Int => {
                                            Ok(format!("str({enum_name}.Type.find_key({t}))"))
                                        }
                                        EnumKind::String => {
                                            Ok(format!("{enum_name}._CASE_NAMES.get({t}, \"\")"))
                                        }
                                    };
                                }
                            }
                        }
                    }
                }
                let t = self.render_postfix_target(target)?;
                Ok(format!("{t}.{prop}"))
            }
            Expr::MethodCall {
                target,
                method,
                args,
                span,
            } => {
                self.check_prop_access_visibility(target, method, false, *span)?;
                // Direct call to a `#[Signal] public function ...` -> `.emit(...)`
                if let Some(sig) = self.lookup_signal_for_target(target, method) {
                    if sig.is_method_decl {
                        let t = self.render_postfix_target(target)?;
                        if has_placeholder(args) {
                            return self.render_pfa(&format!("{t}.{method}.emit"), args, true);
                        }
                        let mut effective_args: Vec<Expr> = args.to_vec();
                        if effective_args.len() < sig.params.len()
                            && sig.params[effective_args.len()..]
                                .iter()
                                .all(|p| p.default.is_some())
                        {
                            for p in &sig.params[effective_args.len()..] {
                                if let Some(def) = &p.default {
                                    effective_args.push(def.clone());
                                }
                            }
                        }
                        self.validate_signal_emit_args(method, &sig.params, &effective_args, *span)?;
                        let rendered_args = self.render_args_at(&effective_args, base_indent)?;
                        return Ok(format!("{t}.{method}.emit({rendered_args})"));
                    }
                }
                // Compile-time argument validation for `$owner->signal->emit(...)`
                if method == "emit" && !has_placeholder(args) {
                    if let Expr::PropAccess {
                        target: owner,
                        prop: sig_name,
                        ..
                    } = target.as_ref()
                    {
                        if let Some(sig) = self.lookup_signal_for_target(owner, sig_name) {
                            self.validate_signal_emit_args(sig_name, &sig.params, args, *span)?;
                        }
                    }
                }
                if !has_placeholder(args) {
                    if let Some(desugared) =
                        self.desugar_builtin_op_call(target, method, args, *span)
                    {
                        return self.render_expr_multiline(&desugared, expected_type, base_indent);
                    }
                }
                self.render_method_call(target, method, args, base_indent)
            }
            Expr::StaticAccess {
                class,
                member,
                span,
            } => {
                let effective_member = self.resolve_enum_static_member(class, member, *span)?;
                match class.as_ref() {
                    Expr::SelfRef(_) => Ok(effective_member.to_string()),
                    Expr::ParentRef(_) => Ok(format!("super.{effective_member}")),
                    other => {
                        if let Expr::Ident(cls_name, _) = other {
                            self.check_class_member_visibility(cls_name, member, false, *span)?;
                        }
                        let c = self.render_expr(other, None)?;
                        Ok(format!("{c}.{effective_member}"))
                    }
                }
            }
            Expr::StaticCall {
                class,
                method,
                args,
                span,
            } => {
                if let Expr::Ident(cls_name, _) = class.as_ref() {
                    self.check_class_member_visibility(cls_name, method, false, *span)?;
                }
                let effective_method = self.resolve_enum_static_member(class, method, *span)?;
                if has_placeholder(args) {
                    let target_prefix = match class.as_ref() {
                        Expr::SelfRef(_) => effective_method.to_string(),
                        Expr::ParentRef(_) => format!("super.{effective_method}"),
                        other => format!("{}.{effective_method}", self.render_expr(other, None)?),
                    };
                    let is_void = self.is_void_static_call(class, method);
                    return self.render_pfa(&target_prefix, args, is_void);
                }
                let rendered_args = self.render_args_at(args, base_indent)?;
                match class.as_ref() {
                    Expr::SelfRef(_) => Ok(format!("{effective_method}({rendered_args})")),
                    Expr::ParentRef(_) => Ok(format!("super.{effective_method}({rendered_args})")),
                    other => {
                        let c = self.render_expr(other, None)?;
                        Ok(format!("{c}.{effective_method}({rendered_args})"))
                    }
                }
            }
            Expr::Call { callee, args, .. } => {
                self.render_call(callee, args, expected_type, base_indent)
            }
            Expr::FirstClassCallable { target, .. } => {
                if let Expr::PropAccess {
                    target: owner,
                    prop: method,
                    ..
                } = target.as_ref()
                {
                    if let Some(sig) = self.lookup_signal_for_target(owner, method) {
                        if sig.is_method_decl {
                            let t = self.render_postfix_target(owner)?;
                            return Ok(format!("{t}.{method}.emit"));
                        }
                    }
                }
                self.render_expr(target, None)
            }
            Expr::ArrowFn {
                params,
                return_type,
                body,
                ..
            } => {
                let mut ps = Vec::new();
                let mut sub = Codegen::with_symbols(&self.symbols);
                sub.current_class = self.current_class.clone();
                sub.const_types = self.const_types.clone();
                sub.prop_types = self.prop_types.clone();
                sub.method_return_types = self.method_return_types.clone();
                sub.scopes = self.scopes.clone();
                sub.indent = base_indent;
                sub.push_scope();
                for p in params {
                    check_gd_reserved(&p.name, p.span)?;
                    sub.declare_var(&p.name, p.ty.clone());
                    let ann = p
                        .ty
                        .as_ref()
                        .and_then(|t| render_gd_type(t, &self.symbols))
                        .map(|t| format!(": {t}"))
                        .unwrap_or_default();
                    let def = if let Some(d) = &p.default {
                        format!(" = {}", self.render_expr(d, p.ty.as_ref())?)
                    } else {
                        String::new()
                    };
                    ps.push(format!("{}{ann}{def}", p.name));
                }
                let is_void = matches!(return_type, Some(TypeExpr::Named(n)) if n == "void")
                    || sub.is_void_expr(body);
                let ret_ann = return_type
                    .as_ref()
                    .and_then(|t| render_gd_type(t, &self.symbols))
                    .map(|t| format!(" -> {t}"))
                    .unwrap_or_default();
                let b = sub.render_expr_multiline(body, return_type.as_ref(), base_indent)?;
                if is_void {
                    Ok(format!("func({}){ret_ann}: {b}", ps.join(", ")))
                } else {
                    Ok(format!("func({}){ret_ann}: return {b}", ps.join(", ")))
                }
            }
            Expr::Closure {
                params,
                return_type,
                body,
                ..
            } => {
                let mut ps = Vec::new();
                let mut sub = Codegen::with_symbols(&self.symbols);
                sub.current_class = self.current_class.clone();
                sub.const_types = self.const_types.clone();
                sub.prop_types = self.prop_types.clone();
                sub.method_return_types = self.method_return_types.clone();
                sub.scopes = self.scopes.clone();
                sub.push_scope();

                for p in params {
                    check_gd_reserved(&p.name, p.span)?;
                    sub.declare_var(&p.name, p.ty.clone());
                    let ann = p
                        .ty
                        .as_ref()
                        .and_then(|t| render_gd_type(t, &self.symbols))
                        .map(|t| format!(": {t}"))
                        .unwrap_or_default();
                    let def = if let Some(d) = &p.default {
                        format!(" = {}", self.render_expr(d, p.ty.as_ref())?)
                    } else {
                        String::new()
                    };
                    ps.push(format!("{}{ann}{def}", p.name));
                }

                let ret_ann = return_type
                    .as_ref()
                    .and_then(|t| render_gd_type(t, &self.symbols))
                    .map(|t| format!(" -> {t}"))
                    .unwrap_or_default();
                sub.current_return_type = return_type.clone();
                sub.indent = base_indent + 1;
                sub.emit_stmts(body)?;
                let body_str = sub.out.trim_end_matches('\n');
                Ok(format!("func({}){ret_ann}:\n{body_str}", ps.join(", ")))
            }
            Expr::Match { subject, arms, .. } => {
                self.render_match_expr(subject, arms, expected_type, base_indent)
            }
            Expr::New { class, args, .. } => {
                if class == "GDDictionary" && args.is_empty() {
                    return Ok("{}".to_string());
                }
                if class == "GDArray" && args.is_empty() {
                    return Ok("[]".to_string());
                }
                let gd_class = map_class_name(class);
                let rendered_args = self.render_args_at(args, base_indent)?;
                if self.symbols.is_builtin_value_type(class)
                    || matches!(class.as_str(), "GDArray" | "GDDictionary" | "GDString")
                {
                    Ok(format!("{gd_class}({rendered_args})"))
                } else {
                    Ok(format!("{gd_class}.new({rendered_args})"))
                }
            }
            Expr::PostfixInc { target, is_dec, .. } | Expr::PrefixInc { target, is_dec, .. } => {
                let t = self.render_expr(target, None)?;
                let op = if *is_dec { "-=" } else { "+=" };
                Ok(format!("{t} {op} 1"))
            }
            Expr::ArrayPush { span, .. } => Err(TranspileError::codegen(
                "`$arr[]` can only be used as the target of an assignment (`$arr[] = $val;`)",
                Some(*span),
            )),
            Expr::AssignExpr {
                target, op, value, ..
            } => {
                let t = self.render_expr(target, None)?;
                let v = self.render_expr(value, None)?;
                let op_str = match op {
                    AssignOp::Assign => "=",
                    AssignOp::AddAssign => "+=",
                    AssignOp::SubAssign => "-=",
                    AssignOp::MulAssign => "*=",
                    AssignOp::DivAssign => "/=",
                    AssignOp::ModAssign => "%=",
                    AssignOp::ConcatAssign => "+=",
                    AssignOp::CoalesceAssign => "=",
                };
                Ok(format!("{t} {op_str} {v}"))
            }
            Expr::InstanceOf { expr, class, .. } => {
                let e = self.render_expr(expr, None)?;
                if self.symbols.is_interface(class) {
                    let methods = self.symbols.all_interface_methods(class);
                    if methods.is_empty() {
                        return Ok(format!("({e} is Object)"));
                    }
                    if is_simple_var_or_prop(expr) {
                        let checks: Vec<String> = methods
                            .iter()
                            .map(|m| format!("{e}.has_method(\"{}\")", m.name))
                            .collect();
                        return Ok(format!("({e} != null and {})", checks.join(" and ")));
                    }
                    let checks: Vec<String> = methods
                        .iter()
                        .map(|m| format!("__o.has_method(\"{}\")", m.name))
                        .collect();
                    return Ok(format!(
                        "(func(__o): return __o != null and {}).call({e})",
                        checks.join(" and ")
                    ));
                }
                let gd_class = map_class_name(class);
                Ok(format!("{e} is {gd_class}"))
            }
        }
    }

    fn render_array_lit(
        &self,
        items: &[ArrayItem],
        expected_type: Option<&TypeExpr>,
        base_indent: usize,
    ) -> Result<String, TranspileError> {
        if items.is_empty() {
            if expected_type.is_some_and(|t| t.is_dictionary_like()) {
                return Ok("{}".to_string());
            }
            return Ok("[]".to_string());
        }

        let is_dict = items.iter().any(|item| item.key.is_some());
        if is_dict {
            let val_expected = expected_type.and_then(|t| t.dict_value_type());
            let multiline = items.len() >= 3
                || items
                    .iter()
                    .any(|it| matches!(it.value, Expr::ArrayLit { ref items, .. } if !items.is_empty()));
            if multiline {
                let inner_indent = "\t".repeat(base_indent + 1);
                let close_indent = "\t".repeat(base_indent);
                let mut parts = Vec::new();
                for item in items {
                    let k = match &item.key {
                        Some(ke) => self.render_expr(ke, None)?,
                        None => "null".to_string(),
                    };
                    let v = self.render_expr_multiline(&item.value, val_expected, base_indent + 1)?;
                    parts.push(format!("{inner_indent}{k}: {v}"));
                }
                Ok(format!("{{\n{}\n{close_indent}}}", parts.join(",\n")))
            } else {
                let mut parts = Vec::new();
                for item in items {
                    let k = match &item.key {
                        Some(ke) => self.render_expr(ke, None)?,
                        None => "null".to_string(),
                    };
                    let v = self.render_expr(&item.value, val_expected)?;
                    parts.push(format!("{k}: {v}"));
                }
                Ok(format!("{{{}}}", parts.join(", ")))
            }
        } else {
            let elem_expected = expected_type.and_then(|t| t.array_element_type());
            let mut parts = Vec::new();
            for item in items {
                parts.push(self.render_expr(&item.value, elem_expected)?);
            }
            Ok(format!("[{}]", parts.join(", ")))
        }
    }

    fn render_call(
        &self,
        callee: &Expr,
        args: &[Expr],
        expected_type: Option<&TypeExpr>,
        base_indent: usize,
    ) -> Result<String, TranspileError> {
        if let Expr::Ident(name, _) = callee {
            // Godot & PhunGD helper functions (zero-cost macros)
            match name.as_str() {
                "await" if args.len() == 1 => {
                    let inner = self.render_expr(&args[0], None)?;
                    return Ok(format!("await {inner}"));
                }
                "node" if args.len() == 1 => {
                    if let Expr::Str(path, _) = &args[0] {
                        return Ok(format!("${path}"));
                    }
                    let inner = self.render_expr(&args[0], None)?;
                    return Ok(format!("get_node({inner})"));
                }
                "unique_node" if args.len() == 1 => {
                    if let Expr::Str(path, _) = &args[0] {
                        return Ok(format!("%{path}"));
                    }
                    let inner = self.render_expr(&args[0], None)?;
                    return Ok(format!("get_node(\"%\" + str({inner}))"));
                }
                "sname" if args.len() == 1 => {
                    if let Expr::Str(s, _) = &args[0] {
                        return Ok(format!("&{}", escape_gd_string(s)));
                    }
                    let inner = self.render_expr(&args[0], None)?;
                    return Ok(format!("StringName({inner})"));
                }
                "npath" if args.len() == 1 => {
                    if let Expr::Str(s, _) = &args[0] {
                        return Ok(format!("^{}", escape_gd_string(s)));
                    }
                    let inner = self.render_expr(&args[0], None)?;
                    return Ok(format!("NodePath({inner})"));
                }
                "preload" if args.len() == 1 => {
                    let inner = self.render_expr(&args[0], None)?;
                    return Ok(format!("preload({inner})"));
                }
                "collect" => {
                    if args.is_empty() {
                        return Ok("[]".to_string());
                    }
                    return self.render_expr(&args[0], expected_type);
                }
                "dict" => {
                    if args.is_empty() {
                        return Ok("{}".to_string());
                    }
                    let dict_ty = TypeExpr::Named("GDDictionary".to_string());
                    let eff_ty = expected_type.unwrap_or(&dict_ty);
                    return self.render_expr(&args[0], Some(eff_ty));
                }
                "str" if args.len() == 1 => {
                    let inner = self.render_expr(&args[0], None)?;
                    let already_string = matches!(
                        self.infer_expr_type(&args[0]),
                        Some(TypeExpr::Named(ref n)) if n == "string" || n == "GDString"
                    );
                    if already_string {
                        if matches!(
                            args[0],
                            Expr::Binary { .. }
                                | Expr::Unary { .. }
                                | Expr::Ternary { .. }
                                | Expr::Coalesce { .. }
                                | Expr::InterpStr { .. }
                        ) {
                            return Ok(format!("({inner})"));
                        }
                        return Ok(inner);
                    }
                    return Ok(format!("str({inner})"));
                }
                // Allowed PHP standard functions with GDScript native equivalents
                "sprintf" if !args.is_empty() => {
                    let fmt = self.render_expr(&args[0], None)?;
                    let rest: Result<Vec<String>, _> =
                        args[1..].iter().map(|a| self.render_expr(a, None)).collect();
                    return Ok(format!("{fmt} % [{}]", rest?.join(", ")));
                }
                "intdiv" if args.len() == 2 => {
                    let a = render_as_int(self, &args[0])?;
                    let b = render_as_int(self, &args[1])?;
                    return Ok(format!("{a} / {b}"));
                }
                // Forbidden PHP global array/string functions
                other if is_forbidden_array_fn(other) => {
                    return Err(TranspileError::unsupported(
                        format!(
                            "`{other}()` is not supported in PhunGD; use GDArray / GDDictionary methods (e.g. `->size()`, `->map()`, `->filter()`) or `collect()` instead"
                        ),
                        callee.span(),
                    ));
                }
                other if is_forbidden_string_fn(other) => {
                    return Err(TranspileError::unsupported(
                        format!(
                            "`{other}()` is not supported in PhunGD; use `str($x)->...` Godot String methods (e.g. `str($s)->begins_with(...)`, `str($s)->split(...)`, `str($s)->strip_edges()`) instead"
                        ),
                        callee.span(),
                    ));
                }
                _ => {}
            }
        }

        let callee_str = self.render_expr(callee, None)?;
        let invoke_prefix = if is_callable_expr(callee) {
            if needs_parens_for_call(callee) {
                format!("({callee_str}).call")
            } else {
                format!("{callee_str}.call")
            }
        } else {
            callee_str
        };

        if has_placeholder(args) {
            let is_void = self.is_void_fn_call(callee);
            return self.render_pfa(&invoke_prefix, args, is_void);
        }

        let rendered_args = self.render_args_at(args, base_indent)?;
        Ok(format!("{invoke_prefix}({rendered_args})"))
    }

    fn desugar_builtin_op_expr(&self, expr: &Expr) -> Option<Expr> {
        let Expr::MethodCall {
            target,
            method,
            args,
            span,
        } = expr
        else {
            return None;
        };
        if has_placeholder(args) {
            return None;
        }
        self.desugar_builtin_op_call(target, method, args, *span)
    }

    fn desugar_builtin_op_call(
        &self,
        target: &Expr,
        method: &str,
        args: &[Expr],
        span: Span,
    ) -> Option<Expr> {
        let target_ty = self.infer_expr_type(target)?;
        let target_cls = unwrap_named_type(&target_ty)?;
        if !self.symbols.is_builtin_value_type(target_cls) {
            return None;
        }
        match (method, args.len()) {
            ("add", 1) => Some(Expr::Binary {
                op: BinaryOp::Add,
                left: Box::new(target.clone()),
                right: Box::new(args[0].clone()),
                span,
            }),
            ("sub", 1) => Some(Expr::Binary {
                op: BinaryOp::Sub,
                left: Box::new(target.clone()),
                right: Box::new(args[0].clone()),
                span,
            }),
            ("mul", 1) => Some(Expr::Binary {
                op: BinaryOp::Mul,
                left: Box::new(target.clone()),
                right: Box::new(args[0].clone()),
                span,
            }),
            ("div", 1) => Some(Expr::Binary {
                op: BinaryOp::Div,
                left: Box::new(target.clone()),
                right: Box::new(args[0].clone()),
                span,
            }),
            ("mod", 1) => Some(Expr::Binary {
                op: BinaryOp::Mod,
                left: Box::new(target.clone()),
                right: Box::new(args[0].clone()),
                span,
            }),
            ("neg", 0) => Some(Expr::Unary {
                op: UnaryOp::Neg,
                expr: Box::new(target.clone()),
                span,
            }),
            _ => None,
        }
    }

    fn render_postfix_target(&self, target: &Expr) -> Result<String, TranspileError> {
        let effective = self.desugar_builtin_op_expr(target);
        let check_target = effective.as_ref().unwrap_or(target);
        let t = self.render_expr(check_target, None)?;
        if matches!(
            check_target,
            Expr::Binary { .. }
                | Expr::Unary { .. }
                | Expr::Ternary { .. }
                | Expr::Coalesce { .. }
                | Expr::AssignExpr { .. }
                | Expr::InstanceOf { .. }
                | Expr::InterpStr { .. }
        ) {
            Ok(format!("({t})"))
        } else {
            Ok(t)
        }
    }

    fn render_method_call(
        &self,
        target: &Expr,
        method: &str,
        args: &[Expr],
        base_indent: usize,
    ) -> Result<String, TranspileError> {
        if has_placeholder(args) {
            // Support PFA on builtin operator methods (e.g. `$cur->add(?)` -> `(func(__p0): return cur + __p0)`)
            if args.len() == 1 && matches!(args[0], Expr::Placeholder(_)) {
                if let Some(target_ty) = self.infer_expr_type(target) {
                    if let Some(target_cls) = unwrap_named_type(&target_ty) {
                        if self.symbols.is_builtin_value_type(target_cls) {
                            if let Some((op_sym, prec)) = match method {
                                "add" => Some(("+", bin_prec(BinaryOp::Add))),
                                "sub" => Some(("-", bin_prec(BinaryOp::Sub))),
                                "mul" => Some(("*", bin_prec(BinaryOp::Mul))),
                                "div" => Some(("/", bin_prec(BinaryOp::Div))),
                                "mod" => Some(("%", bin_prec(BinaryOp::Mod))),
                                _ => None,
                            } {
                                let lhs = self.render_bin_operand(target, prec, false)?;
                                return Ok(format!("(func(__p0): return {lhs} {op_sym} __p0)"));
                            }
                        }
                    }
                }
            }
            let t = self.render_postfix_target(target)?;
            let is_void = self.is_void_method_call(target, method);
            return self.render_pfa(&format!("{t}.{method}"), args, is_void);
        }

        let t = self.render_postfix_target(target)?;

        // Zero-cost Collection helper methods (SPEC.md section 7)
        match method {
            "sum" if args.is_empty() => {
                return Ok(format!(
                    "float({t}.reduce(func(__acc, __x): return __acc + float(__x), 0.0))"
                ));
            }
            "avg" if args.is_empty() => {
                if is_simple_var_or_prop(target) {
                    return Ok(format!(
                        "(-1.0 if {t}.is_empty() else float({t}.reduce(func(__acc, __x): return __acc + float(__x), 0.0)) / float({t}.size()))"
                    ));
                }
                return Ok(format!(
                    "(func(__arr: Array) -> float: return -1.0 if __arr.is_empty() else float(__arr.reduce(func(__acc, __x): return __acc + float(__x), 0.0)) / float(__arr.size())).call({t})"
                ));
            }
            "count" if args.is_empty() => {
                return Ok(format!("{t}.size()"));
            }
            "count" if args.len() == 1 => {
                let pred = self.render_expr(&args[0], None)?;
                return Ok(format!("{t}.filter({pred}).size()"));
            }
            "pluck" if args.len() == 1 => {
                let key = self.render_expr(&args[0], None)?;
                return Ok(format!("{t}.map(func(__x): return __x.get({key}))"));
            }
            "first" if args.len() == 1 || args.len() == 2 => {
                let pred = self.render_expr(&args[0], None)?;
                let def = if args.len() == 2 {
                    self.render_expr(&args[1], None)?
                } else {
                    "null".to_string()
                };
                let b1 = "\t".repeat(base_indent + 1);
                let b2 = "\t".repeat(base_indent + 2);
                let b3 = "\t".repeat(base_indent + 3);
                let close = "\t".repeat(base_indent);
                return Ok(format!(
                    "(func(__arr: Array, __fn: Callable):\n{b1}for __x in __arr:\n{b2}if __fn.call(__x):\n{b3}return __x\n{b1}return {def}\n{close}).call({t}, {pred})"
                ));
            }
            _ => {}
        }

        let rendered_args = self.render_args_at(args, base_indent)?;
        Ok(format!("{t}.{method}({rendered_args})"))
    }

    /// PHP 8.6 Partial Function Application (PFA)
    fn render_pfa(
        &self,
        callee_str: &str,
        args: &[Expr],
        is_void: bool,
    ) -> Result<String, TranspileError> {
        let mut param_names = Vec::new();
        let mut call_args = Vec::new();
        let mut captured_params = Vec::new();
        let mut captured_values = Vec::new();

        for arg in args {
            if matches!(arg, Expr::Placeholder(_)) {
                let p = format!("__p{}", param_names.len());
                param_names.push(p.clone());
                call_args.push(p);
            } else if is_trivial_literal_or_var(arg) {
                call_args.push(self.render_expr(arg, None)?);
            } else {
                // Capture non-trivial eager arguments into temporary bindings to match PHP 8.6 semantics
                let c = format!("__c{}", captured_params.len());
                captured_params.push(c.clone());
                captured_values.push(self.render_expr(arg, None)?);
                call_args.push(c);
            }
        }

        let inner_lambda = if is_void {
            format!(
                "func({}): {callee_str}({})",
                param_names.join(", "),
                call_args.join(", ")
            )
        } else {
            format!(
                "func({}): return {callee_str}({})",
                param_names.join(", "),
                call_args.join(", ")
            )
        };

        if captured_params.is_empty() {
            Ok(format!("({inner_lambda})"))
        } else {
            Ok(format!(
                "(func({}): return ({inner_lambda})).call({})",
                captured_params.join(", "),
                captured_values.join(", ")
            ))
        }
    }

    /// PHP 8.5+ Pipe operator `|>`
    fn render_pipe(&self, left: &Expr, right: &Expr) -> Result<String, TranspileError> {
        // Optimize `$x |> f(?, 10)` -> `f(x, 10)` when right side has a single placeholder
        match right {
            Expr::Call { callee, args, span } if count_placeholders(args) == 1 => {
                let substituted = substitute_placeholder(args, left);
                return self.render_expr(
                    &Expr::Call {
                        callee: callee.clone(),
                        args: substituted,
                        span: *span,
                    },
                    None,
                );
            }
            Expr::MethodCall {
                target,
                method,
                args,
                span,
            } if count_placeholders(args) == 1 => {
                let substituted = substitute_placeholder(args, left);
                return self.render_expr(
                    &Expr::MethodCall {
                        target: target.clone(),
                        method: method.clone(),
                        args: substituted,
                        span: *span,
                    },
                    None,
                );
            }
            Expr::StaticCall {
                class,
                method,
                args,
                span,
            } if count_placeholders(args) == 1 => {
                let substituted = substitute_placeholder(args, left);
                return self.render_expr(
                    &Expr::StaticCall {
                        class: class.clone(),
                        method: method.clone(),
                        args: substituted,
                        span: *span,
                    },
                    None,
                );
            }
            Expr::FirstClassCallable { target, span } => match target.as_ref() {
                Expr::PropAccess { target: obj, prop, .. } => {
                    return self.render_expr(
                        &Expr::MethodCall {
                            target: obj.clone(),
                            method: prop.clone(),
                            args: vec![left.clone()],
                            span: *span,
                        },
                        None,
                    );
                }
                Expr::StaticAccess { class, member, .. } => {
                    return self.render_expr(
                        &Expr::StaticCall {
                            class: class.clone(),
                            method: member.clone(),
                            args: vec![left.clone()],
                            span: *span,
                        },
                        None,
                    );
                }
                other => {
                    return self.render_expr(
                        &Expr::Call {
                            callee: Box::new(other.clone()),
                            args: vec![left.clone()],
                            span: *span,
                        },
                        None,
                    );
                }
            },
            _ => {}
        }

        let l = self.render_expr(left, None)?;
        let r = self.render_expr(right, None)?;
        if is_simple_var_or_prop(right) {
            Ok(format!("{r}.call({l})"))
        } else {
            Ok(format!("({r}).call({l})"))
        }
    }

    fn render_match_expr(
        &self,
        subject: &Expr,
        arms: &[MatchArm],
        expected_type: Option<&TypeExpr>,
        base_indent: usize,
    ) -> Result<String, TranspileError> {
        // Match used inside an expression -> IIFE lambda indented one level deeper than enclosing block
        let mut sub = Codegen::with_symbols(&self.symbols);
        sub.current_class = self.current_class.clone();
        sub.const_types = self.const_types.clone();
        sub.prop_types = self.prop_types.clone();
        sub.method_return_types = self.method_return_types.clone();
        sub.scopes = self.scopes.clone();
        sub.current_return_type = expected_type.cloned();
        sub.indent = base_indent + 1;
        sub.emit_return_match(subject, arms)?;
        let body = sub.out.trim_end_matches('\n');
        let close_indent = "\t".repeat(base_indent);
        Ok(format!("(func():\n{body}\n{close_indent}).call()"))
    }

    fn render_args_at(&self, args: &[Expr], base_indent: usize) -> Result<String, TranspileError> {
        let rendered: Result<Vec<String>, _> = args
            .iter()
            .map(|a| self.render_expr_multiline(a, None, base_indent))
            .collect();
        Ok(rendered?.join(", "))
    }

    fn is_void_expr(&self, expr: &Expr) -> bool {
        if matches!(
            self.infer_expr_type(expr),
            Some(TypeExpr::Named(ref n)) if n == "void"
        ) {
            return true;
        }
        match expr {
            Expr::MethodCall { target, method, .. } => self.is_void_method_call(target, method),
            Expr::StaticCall { class, method, .. } => self.is_void_static_call(class, method),
            Expr::Call { callee, .. } => self.is_void_fn_call(callee),
            _ => false,
        }
    }

    fn is_void_fn_call(&self, callee: &Expr) -> bool {
        if let Expr::Ident(name, _) = callee {
            if matches!(
                name.as_str(),
                "print"
                    | "printerr"
                    | "printraw"
                    | "prints"
                    | "printt"
                    | "print_rich"
                    | "print_debug"
                    | "print_stack"
                    | "push_error"
                    | "push_warning"
                    | "randomize"
                    | "seed"
                    | "assert"
            ) {
                return true;
            }
            if matches!(
                self.symbols.utility_functions.get(name),
                Some(TypeExpr::Named(n)) if n == "void"
            ) {
                return true;
            }
        }
        false
    }

    fn is_void_method_call(&self, target: &Expr, method: &str) -> bool {
        if self
            .lookup_signal_for_target(target, method)
            .is_some_and(|s| s.is_method_decl)
        {
            return true;
        }
        if matches!(
            method,
            "emit"
                | "disconnect"
                | "append"
                | "append_array"
                | "push_back"
                | "push_front"
                | "clear"
                | "fill"
                | "reverse"
                | "shuffle"
                | "sort"
                | "sort_custom"
                | "remove_at"
                | "erase"
                | "assign"
                | "make_read_only"
                | "merge"
                | "queue_redraw"
                | "queue_free"
                | "add_child"
                | "remove_child"
                | "move_child"
                | "hide"
                | "show"
                | "set_process"
                | "set_physics_process"
                | "set_deferred"
                | "call_deferred"
        ) {
            return true;
        }
        if matches!(target, Expr::This(_)) {
            if matches!(
                self.method_return_types.get(method),
                Some(TypeExpr::Named(n)) if n == "void"
            ) {
                return true;
            }
            if let Some(cur) = self.current_class.as_deref() {
                if matches!(
                    self.symbols.lookup_method_return(cur, method),
                    Some(TypeExpr::Named(ref n)) if n == "void"
                ) {
                    return true;
                }
            }
        } else if let Some(target_ty) = self.infer_expr_type(target) {
            if let Some(target_cls) = unwrap_named_type(&target_ty) {
                if matches!(
                    self.symbols.lookup_method_return(target_cls, method),
                    Some(TypeExpr::Named(ref n)) if n == "void"
                ) {
                    return true;
                }
            }
        }
        false
    }

    fn is_void_static_call(&self, class: &Expr, method: &str) -> bool {
        match class {
            Expr::SelfRef(_) => matches!(
                self.method_return_types.get(method),
                Some(TypeExpr::Named(n)) if n == "void"
            ),
            Expr::Ident(cls, _) => matches!(
                self.symbols.lookup_method_return(cls, method),
                Some(TypeExpr::Named(ref n)) if n == "void"
            ),
            _ => false,
        }
    }

    fn render_bin_operand(
        &self,
        expr: &Expr,
        parent_prec: u8,
        is_right: bool,
    ) -> Result<String, TranspileError> {
        if let Some(desugared) = self.desugar_builtin_op_expr(expr) {
            return self.render_bin_operand(&desugared, parent_prec, is_right);
        }
        let s = self.render_expr(expr, None)?;
        let needs_parens = match expr {
            Expr::Binary { op, .. } => {
                let p = bin_prec(*op);
                p < parent_prec || (is_right && p == parent_prec)
            }
            Expr::Ternary { .. } | Expr::AssignExpr { .. } => true,
            _ => false,
        };
        if needs_parens {
            Ok(format!("({s})"))
        } else {
            Ok(s)
        }
    }

    // =========================================================================
    // Static Type Inference (Local Variable Typing)
    // =========================================================================

    fn infer_expr_type(&self, expr: &Expr) -> Option<TypeExpr> {
        match expr {
            Expr::Int(_, _) => Some(TypeExpr::Named("int".to_string())),
            Expr::Float(_, _) => Some(TypeExpr::Named("float".to_string())),
            Expr::Str(_, _) | Expr::InterpStr { .. } => Some(TypeExpr::Named("string".to_string())),
            Expr::Bool(_, _) => Some(TypeExpr::Named("bool".to_string())),
            Expr::Null(_) => None,
            Expr::This(_) => self.current_class.clone().map(TypeExpr::Named),
            Expr::Var(name, _) => self.lookup_var_type(name).cloned(),
            Expr::Ident(name, _) if matches!(name.as_str(), "PI" | "TAU" | "INF" | "NAN") => {
                Some(TypeExpr::Named("float".to_string()))
            }
            Expr::Cast { ty, .. } => Some(TypeExpr::Named(ty.clone())),
            Expr::Unary { op, expr, .. } => match op {
                UnaryOp::Not => Some(TypeExpr::Named("bool".to_string())),
                UnaryOp::BitNot => Some(TypeExpr::Named("int".to_string())),
                UnaryOp::Neg => self.infer_expr_type(expr),
            },
            Expr::Binary {
                op, left, right, ..
            } => match op {
                BinaryOp::Eq
                | BinaryOp::Neq
                | BinaryOp::Lt
                | BinaryOp::Le
                | BinaryOp::Gt
                | BinaryOp::Ge
                | BinaryOp::And
                | BinaryOp::Or => Some(TypeExpr::Named("bool".to_string())),
                BinaryOp::Concat => Some(TypeExpr::Named("string".to_string())),
                BinaryOp::BitAnd
                | BinaryOp::BitOr
                | BinaryOp::BitXor
                | BinaryOp::Shl
                | BinaryOp::Shr => Some(TypeExpr::Named("int".to_string())),
                BinaryOp::Mod => {
                    if let Some(lt) = self.infer_expr_type(left) {
                        if let Some(a) = unwrap_named_type(&lt) {
                            if matches!(a, "Vector2i" | "Vector3i" | "Vector4i") {
                                return Some(TypeExpr::Named(a.to_string()));
                            }
                        }
                    }
                    Some(TypeExpr::Named("int".to_string()))
                }
                BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Pow => {
                    let lt = self.infer_expr_type(left)?;
                    let rt = self.infer_expr_type(right)?;
                    let a = unwrap_named_type(&lt)?;
                    let b = unwrap_named_type(&rt)?;
                    if a == "int" && b == "int" {
                        Some(TypeExpr::Named("int".to_string()))
                    } else if (a == "float" || b == "float")
                        && (a == "int" || a == "float")
                        && (b == "int" || b == "float")
                    {
                        Some(TypeExpr::Named("float".to_string()))
                    } else if *op == BinaryOp::Add && a == "string" && b == "string" {
                        Some(TypeExpr::Named("string".to_string()))
                    } else {
                        infer_builtin_binary_type(*op, a, b, &self.symbols)
                            .map(|n| TypeExpr::Named(n.to_string()))
                    }
                }
            },
            Expr::Ternary {
                then_expr,
                else_expr,
                ..
            } => {
                let tt = self.infer_expr_type(then_expr)?;
                let et = self.infer_expr_type(else_expr)?;
                if tt == et {
                    Some(tt)
                } else if matches!(
                    (&tt, &et),
                    (TypeExpr::Named(a), TypeExpr::Named(b))
                        if (a == "float" && b == "int") || (a == "int" && b == "float")
                ) {
                    Some(TypeExpr::Named("float".to_string()))
                } else {
                    None
                }
            }
            Expr::Coalesce { left, right, .. } => {
                let lt = self.infer_expr_type(left)?;
                let rt = self.infer_expr_type(right)?;
                if unwrap_named_type(&lt).is_some()
                    && unwrap_named_type(&lt) == unwrap_named_type(&rt)
                {
                    Some(rt)
                } else {
                    None
                }
            }
            Expr::Call { callee, args, .. } => {
                if has_placeholder(args) {
                    return Some(TypeExpr::Named("Callable".to_string()));
                }
                if let Expr::Ident(name, _) = callee.as_ref() {
                    match name.as_str() {
                        "sprintf" | "str" | "char" => Some(TypeExpr::Named("string".to_string())),
                        "intdiv" | "typeof" | "len" => Some(TypeExpr::Named("int".to_string())),
                        "is_instance_of" | "type_exists" => {
                            Some(TypeExpr::Named("bool".to_string()))
                        }
                        "Color8" => Some(TypeExpr::Named("Color".to_string())),
                        "dict" | "inst_to_dict" => {
                            Some(TypeExpr::Named("GDDictionary".to_string()))
                        }
                        "collect" | "get_stack" => Some(TypeExpr::Named("GDArray".to_string())),
                        "sname" => Some(TypeExpr::Named("StringName".to_string())),
                        "npath" => Some(TypeExpr::Named("NodePath".to_string())),
                        other if self.symbols.is_builtin_value_type(other) => {
                            Some(TypeExpr::Named(other.to_string()))
                        }
                        other => self.symbols.utility_functions.get(other).cloned(),
                    }
                } else {
                    None
                }
            }
            Expr::MethodCall {
                target,
                method,
                args,
                span,
            } => {
                if has_placeholder(args) {
                    return Some(TypeExpr::Named("Callable".to_string()));
                }
                if let Some(desugared) = self.desugar_builtin_op_call(target, method, args, *span) {
                    return self.infer_expr_type(&desugared);
                }
                let target_ty = self.infer_expr_type(target);
                if matches!(target.as_ref(), Expr::This(_)) {
                    if let Some(ret) = self.method_return_types.get(method) {
                        return Some(ret.clone());
                    }
                    if let Some(cur) = self.current_class.as_deref() {
                        if let Some(ret) = self.symbols.lookup_method_return(cur, method) {
                            return Some(ret);
                        }
                    }
                } else if let Some(target_cls) = target_ty.as_ref().and_then(unwrap_named_type) {
                    if let Some(ret) = self.symbols.lookup_method_return(target_cls, method) {
                        return Some(ret);
                    }
                }
                let is_string_target = matches!(
                    target_ty,
                    Some(TypeExpr::Named(ref n)) if n == "string" || n == "GDString" || n == "StringName"
                );
                if is_string_target {
                    match method.as_str() {
                        "match" | "matchn" | "is_valid_int" | "is_valid_float"
                        | "is_absolute_path" | "is_relative_path" => {
                            return Some(TypeExpr::Named("bool".to_string()));
                        }
                        _ => {}
                    }
                }
                match method.as_str() {
                    "sum" | "avg" | "to_float" => Some(TypeExpr::Named("float".to_string())),
                    "count" | "size" | "length" | "find" | "find_custom" | "rfind"
                    | "rfind_custom" | "bsearch" | "bsearch_custom" | "resize" | "insert"
                    | "to_int" | "hex_to_int" | "bin_to_int" | "hash" => {
                        Some(TypeExpr::Named("int".to_string()))
                    }
                    "is_empty" | "has" | "has_all" | "any" | "all" | "begins_with"
                    | "ends_with" | "contains" | "containsn" | "is_typed" | "is_read_only"
                    | "is_same_typed" => Some(TypeExpr::Named("bool".to_string())),
                    "split" | "rsplit" => Some(TypeExpr::Named("PackedStringArray".to_string())),
                    "strip_edges" | "strip_escapes" | "lstrip" | "rstrip" | "trim_prefix"
                    | "trim_suffix" | "to_lower" | "to_upper" | "capitalize" | "to_camel_case"
                    | "to_pascal_case" | "to_snake_case" | "to_kebab_case" | "replace"
                    | "replacen" | "substr" | "left" | "right" | "pad_zeros" | "pad_decimals"
                    | "lpad" | "rpad" | "join" | "repeat" | "path_join" | "get_extension"
                    | "get_basename" | "get_base_dir" | "get_file" | "simplify_path" | "format"
                    | "get_slice" | "md5_text" | "sha1_text" | "sha256_text" | "uri_encode"
                    | "uri_decode" | "json_escape" | "c_escape" | "xml_escape" | "indent"
                    | "dedent" => Some(TypeExpr::Named("string".to_string())),
                    "merged" => Some(TypeExpr::Named("GDDictionary".to_string())),
                    "duplicate" | "duplicate_deep" => target_ty,
                    "slice" => match target_ty {
                        Some(t) => Some(t),
                        None => Some(TypeExpr::Named("GDArray".to_string())),
                    },
                    "keys" | "values" | "filter" | "map" | "pluck" => {
                        Some(TypeExpr::Named("GDArray".to_string()))
                    }
                    _ => None,
                }
            }
            Expr::StaticCall {
                class,
                method,
                args,
                ..
            } => {
                if has_placeholder(args) {
                    return Some(TypeExpr::Named("Callable".to_string()));
                }
                if let Some(ty) = self.infer_enum_static_method_return(class, method) {
                    return Some(ty);
                }
                match class.as_ref() {
                    Expr::SelfRef(_) => self.method_return_types.get(method).cloned(),
                    Expr::Ident(cls, _) => self.symbols.lookup_method_return(cls, method),
                    _ => None,
                }
            }
            Expr::Index { target, .. } => {
                if matches!(target.as_ref(), Expr::ArrayLit { .. }) {
                    self.infer_iterable_element_type(target)
                } else {
                    self.infer_expr_type(target)
                        .as_ref()
                        .and_then(indexed_element_type)
                }
            }
            Expr::PropAccess { target, prop, .. } => {
                if matches!(target.as_ref(), Expr::This(_)) {
                    self.prop_types.get(prop).cloned().or_else(|| {
                        self.current_class
                            .as_deref()
                            .and_then(|cls| self.symbols.lookup_prop_type(cls, prop))
                    })
                } else if let Some(target_ty) = self.infer_expr_type(target) {
                    if let Some(target_cls) = unwrap_named_type(&target_ty) {
                        if let Some(enum_kind) = self.symbols.get_enum(target_cls) {
                            return match prop.as_str() {
                                "value" => match enum_kind {
                                    EnumKind::Int => Some(TypeExpr::Named("int".to_string())),
                                    EnumKind::String => Some(TypeExpr::Named("string".to_string())),
                                    EnumKind::Pure => None,
                                },
                                "name" => Some(TypeExpr::Named("string".to_string())),
                                _ => None,
                            };
                        }
                        self.symbols.lookup_prop_type(target_cls, prop)
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
            Expr::StaticAccess { class, member, .. } => match class.as_ref() {
                Expr::SelfRef(_) => {
                    if let Some(cur) = self.current_class.as_deref() {
                        if self.symbols.get_enum(cur).is_some() {
                            return Some(TypeExpr::Named(cur.to_string()));
                        }
                    }
                    self.const_types
                        .get(member)
                        .or_else(|| self.prop_types.get(member))
                        .cloned()
                        .or_else(|| {
                            self.current_class.as_deref().and_then(|cls| {
                                self.symbols
                                    .lookup_const_type(cls, member)
                                    .or_else(|| self.symbols.lookup_prop_type(cls, member))
                            })
                        })
                }
                Expr::Ident(cls, _) => {
                    if self.symbols.get_enum(cls).is_some() {
                        Some(TypeExpr::Named(cls.clone()))
                    } else if let Some(t) = self
                        .symbols
                        .lookup_const_type(cls, member)
                        .or_else(|| self.symbols.lookup_prop_type(cls, member))
                    {
                        Some(t)
                    } else if self.symbols.is_builtin_value_type(cls) {
                        if member.starts_with("AXIS_") || member.starts_with("PLANE_") {
                            Some(TypeExpr::Named("int".to_string()))
                        } else {
                            Some(TypeExpr::Named(cls.clone()))
                        }
                    } else {
                        None
                    }
                }
                _ => None,
            },
            Expr::ArrowFn { .. } | Expr::Closure { .. } | Expr::FirstClassCallable { .. } => {
                Some(TypeExpr::Named("Callable".to_string()))
            }
            Expr::Pipe { right, .. } => match right.as_ref() {
                Expr::MethodCall { target, method, .. } => {
                    if matches!(target.as_ref(), Expr::This(_)) {
                        self.method_return_types.get(method).cloned()
                    } else {
                        None
                    }
                }
                Expr::StaticCall { class, method, .. } => {
                    if let Some(ty) = self.infer_enum_static_method_return(class, method) {
                        return Some(ty);
                    }
                    match class.as_ref() {
                        Expr::SelfRef(_) => self.method_return_types.get(method).cloned(),
                        Expr::Ident(cls, _) => self
                            .symbols
                            .class_methods
                            .get(&(cls.clone(), method.clone()))
                            .cloned(),
                        _ => None,
                    }
                }
                Expr::FirstClassCallable { target, .. } => match target.as_ref() {
                    Expr::PropAccess { target: obj, prop, .. }
                        if matches!(obj.as_ref(), Expr::This(_)) =>
                    {
                        self.method_return_types.get(prop).cloned()
                    }
                    Expr::StaticAccess { class, member, .. } => {
                        if let Some(ty) = self.infer_enum_static_method_return(class, member) {
                            return Some(ty);
                        }
                        match class.as_ref() {
                            Expr::SelfRef(_) => self.method_return_types.get(member).cloned(),
                            Expr::Ident(cls, _) => self
                                .symbols
                                .class_methods
                                .get(&(cls.clone(), member.clone()))
                                .cloned(),
                            _ => None,
                        }
                    }
                    _ => None,
                },
                Expr::ArrowFn { return_type, .. } => return_type.clone(),
                _ => None,
            },
            Expr::Match { arms, .. } => {
                let first = self.infer_expr_type(&arms.first()?.body)?;
                if arms
                    .iter()
                    .skip(1)
                    .all(|a| self.infer_expr_type(&a.body).as_ref() == Some(&first))
                {
                    Some(first)
                } else {
                    None
                }
            }
            Expr::ArrayLit { items, .. } if !items.is_empty() => {
                if items.iter().any(|i| i.key.is_some()) {
                    Some(TypeExpr::Named("GDDictionary".to_string()))
                } else {
                    Some(TypeExpr::Named("GDArray".to_string()))
                }
            }
            Expr::New { class, .. } => Some(TypeExpr::Named(class.clone())),
            Expr::InstanceOf { .. } => Some(TypeExpr::Named("bool".to_string())),
            _ => None,
        }
    }

    fn resolve_enum_target<'a>(&'a self, class: &'a Expr) -> Option<(&'a str, EnumKind)> {
        match class {
            Expr::Ident(cls, _) => self.symbols.get_enum(cls).map(|k| (cls.as_str(), k)),
            Expr::SelfRef(_) => self
                .current_class
                .as_deref()
                .and_then(|cls| self.symbols.get_enum(cls).map(|k| (cls, k))),
            _ => None,
        }
    }

    fn resolve_enum_static_member<'a>(
        &self,
        class: &Expr,
        member: &'a str,
        span: Span,
    ) -> Result<&'a str, TranspileError> {
        if let Some((enum_name, enum_kind)) = self.resolve_enum_target(class) {
            if matches!(member, "from" | "tryFrom") {
                if enum_kind == EnumKind::Pure {
                    return Err(TranspileError::codegen(
                        format!(
                            "Unit enum `{enum_name}` does not support `::{member}()` (only backed enums do)"
                        ),
                        Some(span),
                    ));
                }
                if member == "tryFrom" {
                    return Ok("try_from");
                }
            }
        }
        Ok(member)
    }

    fn infer_enum_static_method_return(&self, class: &Expr, method: &str) -> Option<TypeExpr> {
        let (enum_name, enum_kind) = self.resolve_enum_target(class)?;
        match method {
            "from" if enum_kind != EnumKind::Pure => Some(TypeExpr::Named(enum_name.to_string())),
            "tryFrom" if enum_kind != EnumKind::Pure => Some(TypeExpr::Nullable(Box::new(
                TypeExpr::Named(enum_name.to_string()),
            ))),
            "cases" => Some(TypeExpr::Generic {
                name: "GDArray".to_string(),
                args: vec![TypeExpr::Named(enum_name.to_string())],
            }),
            _ => None,
        }
    }

    fn infer_iterable_element_type(&self, iter: &Expr) -> Option<TypeExpr> {
        if let Expr::ArrayLit { items, .. } = iter {
            if !items.is_empty() && items.iter().all(|i| i.key.is_none()) {
                let first = self.infer_expr_type(&items[0].value)?;
                if items
                    .iter()
                    .skip(1)
                    .all(|i| self.infer_expr_type(&i.value).as_ref() == Some(&first))
                {
                    return Some(first);
                }
            }
            return None;
        }
        self.infer_expr_type(iter)
            .as_ref()
            .and_then(indexed_element_type)
    }

    // =========================================================================
    // Signal Lookup & Compile-Time `emit(...)` Validation
    // =========================================================================

    fn lookup_signal_for_target(&self, target: &Expr, signal_name: &str) -> Option<SignalSig> {
        let target_cls = if matches!(target, Expr::This(_)) {
            self.current_class.as_deref()?
        } else {
            let ty = self.infer_expr_type(target)?;
            // Hold owned String? No, we need &str; resolve inline below.
            return unwrap_named_type(&ty)
                .and_then(|cls| self.symbols.lookup_signal(cls, signal_name));
        };
        self.symbols.lookup_signal(target_cls, signal_name)
    }

    fn validate_signal_emit_args(
        &self,
        signal_name: &str,
        expected_params: &[SignalParamInfo],
        args: &[Expr],
        span: Span,
    ) -> Result<(), TranspileError> {
        if args.len() != expected_params.len() {
            return Err(TranspileError::codegen(
                format!(
                    "Signal `{signal_name}` expects {} argument(s), got {}",
                    expected_params.len(),
                    args.len()
                ),
                Some(span),
            ));
        }

        for (idx, (arg_expr, param)) in args.iter().zip(expected_params.iter()).enumerate() {
            let Some(expected_ty) = &param.ty else {
                continue;
            };
            if matches!(expected_ty, TypeExpr::Named(n) if n == "mixed") {
                continue;
            }
            if matches!(arg_expr, Expr::Null(_)) {
                if !allows_null_for_signal_arg(expected_ty, &self.symbols) {
                    return Err(TranspileError::codegen(
                        format!(
                            "Signal `{signal_name}` argument #{} (`${}`) expects `{}`, got `null`",
                            idx + 1,
                            param.name,
                            format_type_expr(expected_ty)
                        ),
                        Some(span),
                    ));
                }
                continue;
            }
            if let Some(actual_ty) = self.infer_expr_type(arg_expr) {
                if !is_signal_arg_compatible(&actual_ty, expected_ty, &self.symbols) {
                    return Err(TranspileError::codegen(
                        format!(
                            "Signal `{signal_name}` argument #{} (`${}`) expects `{}`, got `{}`",
                            idx + 1,
                            param.name,
                            format_type_expr(expected_ty),
                            format_type_expr(&actual_ty)
                        ),
                        Some(span),
                    ));
                }
            }
        }
        Ok(())
    }

    // =========================================================================
    // Visibility Static Checking
    // =========================================================================

    fn check_prop_access_visibility(
        &self,
        target: &Expr,
        member: &str,
        is_write: bool,
        span: crate::error::Span,
    ) -> Result<(), TranspileError> {
        if matches!(target, Expr::This(_)) {
            return Ok(());
        }
        let Some(target_ty) = self.infer_expr_type(target) else {
            return Ok(());
        };
        let Some(target_cls) = unwrap_named_type(&target_ty) else {
            return Ok(());
        };
        self.check_class_member_visibility(target_cls, member, is_write, span)
    }

    fn check_class_member_visibility(
        &self,
        target_cls: &str,
        member: &str,
        is_write: bool,
        span: crate::error::Span,
    ) -> Result<(), TranspileError> {
        let same_class = self.current_class.as_deref() == Some(target_cls);
        if same_class {
            return Ok(());
        }
        let Some(info) = self.symbols.lookup_member_access(target_cls, member) else {
            return Ok(());
        };
        let is_sub = self
            .current_class
            .as_deref()
            .is_some_and(|cur| self.symbols.is_subclass_of(cur, target_cls));

        if is_write {
            if info.is_readonly {
                return Err(TranspileError::codegen(
                    format!("Cannot modify readonly property `{target_cls}::${member}`"),
                    Some(span),
                ));
            }
            let write_vis = info.set_visibility.unwrap_or(info.visibility);
            match write_vis {
                Visibility::Public => Ok(()),
                Visibility::Protected if is_sub => Ok(()),
                Visibility::Protected => Err(TranspileError::codegen(
                    format!("Cannot modify protected property `{target_cls}::${member}`"),
                    Some(span),
                )),
                Visibility::Private => Err(TranspileError::codegen(
                    format!("Cannot modify private(set)/private property `{target_cls}::${member}`"),
                    Some(span),
                )),
            }
        } else {
            match info.visibility {
                Visibility::Public => Ok(()),
                Visibility::Protected if is_sub => Ok(()),
                Visibility::Protected => Err(TranspileError::codegen(
                    format!("Cannot access protected member `{target_cls}::{member}`"),
                    Some(span),
                )),
                Visibility::Private => Err(TranspileError::codegen(
                    format!("Cannot access private member `{target_cls}::{member}`"),
                    Some(span),
                )),
            }
        }
    }

    // =========================================================================
    // Scope & Formatting Utilities
    // =========================================================================

    fn write_indent(&mut self) {
        for _ in 0..self.indent {
            self.out.push('\t');
        }
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn declare_var(&mut self, name: &str, ty: Option<TypeExpr>) {
        if let Some(top) = self.scopes.last_mut() {
            top.insert(name.to_string(), ty);
        }
    }

    fn is_var_declared(&self, name: &str) -> bool {
        self.scopes.iter().rev().any(|s| s.contains_key(name))
    }

    fn lookup_var_type(&self, name: &str) -> Option<&TypeExpr> {
        self.scopes
            .iter()
            .rev()
            .find_map(|s| s.get(name).and_then(|t| t.as_ref()))
    }
}

impl Default for Codegen {
    fn default() -> Self {
        Self::new()
    }
}

// =============================================================================
// Helper Functions
// =============================================================================

fn is_signal_method(m: &MethodDecl) -> bool {
    m.attributes.iter().any(|a| a.name == "Signal")
}

fn is_signal_property(p: &PropertyDecl) -> bool {
    p.attributes.iter().any(|a| a.name == "Signal")
}

fn format_type_expr(ty: &TypeExpr) -> String {
    match ty {
        TypeExpr::Named(n) => n.clone(),
        TypeExpr::Nullable(inner) => format!("?{}", format_type_expr(inner)),
        TypeExpr::Generic { name, args } => {
            let inner: Vec<String> = args.iter().map(format_type_expr).collect();
            format!("{name}<{}>", inner.join(", "))
        }
        TypeExpr::Union(items) => {
            let parts: Vec<String> = items.iter().map(format_type_expr).collect();
            parts.join("|")
        }
    }
}

fn allows_null_for_signal_arg(expected: &TypeExpr, symbols: &SymbolTable) -> bool {
    match expected {
        TypeExpr::Nullable(_) => true,
        TypeExpr::Union(items) => {
            items.iter().any(|t| matches!(t, TypeExpr::Named(n) if n == "null"))
        }
        TypeExpr::Named(n) if n == "mixed" || n == "null" => true,
        TypeExpr::Named(n) if symbols.get_enum(n).is_some() => false,
        other => !is_gd_non_nullable(other, symbols),
    }
}

fn is_known_primitive_or_value(name: &str, symbols: &SymbolTable) -> bool {
    matches!(
        name,
        "int"
            | "float"
            | "bool"
            | "string"
            | "GDString"
            | "StringName"
            | "GDArray"
            | "GDDictionary"
            | "array"
            | "callable"
            | "Callable"
    ) || symbols.is_builtin_value_type(name)
        || symbols.get_enum(name).is_some()
}

fn is_signal_arg_compatible(
    actual: &TypeExpr,
    expected: &TypeExpr,
    symbols: &SymbolTable,
) -> bool {
    // Handle union expected types (e.g. `int|float`, `GDArray|array`)
    if let TypeExpr::Union(items) = expected {
        return items
            .iter()
            .filter(|t| !matches!(t, TypeExpr::Named(n) if n == "null"))
            .any(|item| is_signal_arg_compatible(actual, item, symbols));
    }
    let Some(a) = unwrap_named_type(actual) else {
        return true;
    };
    let Some(e) = unwrap_named_type(expected) else {
        return true;
    };
    if a == "mixed" || e == "mixed" {
        return true;
    }
    if a == e {
        return true;
    }
    // Numeric widening (`int` -> `float`)
    if a == "int" && e == "float" {
        return true;
    }
    // Godot string equivalents
    if matches!(a, "string" | "GDString" | "StringName")
        && matches!(e, "string" | "GDString" | "StringName")
    {
        return true;
    }
    // Callable equivalents
    if matches!(a, "callable" | "Callable") && matches!(e, "callable" | "Callable") {
        return true;
    }
    // Bare PHP array literals (`array`) can represent GDArray / GDDictionary / Packed*Array
    if a == "array"
        && (matches!(e, "GDArray" | "GDDictionary" | "array") || e.starts_with("Packed"))
    {
        return true;
    }
    if e == "array" && matches!(a, "GDArray" | "GDDictionary") {
        return true;
    }
    if e == "GDArray" && a.starts_with("Packed") {
        return true;
    }
    // Object / interface / class inheritance checks
    let a_val = is_known_primitive_or_value(a, symbols);
    let e_val = is_known_primitive_or_value(e, symbols);
    if !a_val && !e_val {
        if matches!(e, "GDObject" | "Object") || symbols.is_interface(e) {
            return true;
        }
        if symbols.is_subclass_of(a, e) {
            return true;
        }
        // Only reject distinct object classes when `a`'s full inheritance chain is known
        // (avoids false positives on Godot engine subclasses when `godot_api_types.json` is absent)
        if !symbols.class_parents.contains_key(a) {
            return true;
        }
        let mut cur = a;
        let mut seen = HashSet::new();
        while let Some(parent) = symbols.class_parents.get(cur) {
            if !seen.insert(cur) {
                break;
            }
            if parent == e {
                return true;
            }
            cur = parent.as_str();
        }
        // If the chain ended at an unknown external engine class (e.g. `Control` when no index is loaded),
        // we cannot prove `cur` does not inherit `e`.
        if !matches!(cur, "Object" | "GDObject" | "RefCounted") {
            return true;
        }
        return false;
    }
    false
}

fn map_class_name(name: &str) -> &str {
    match name {
        "GDObject" => "Object",
        "GDArray" => "Array",
        "GDDictionary" => "Dictionary",
        "GDString" => "String",
        other => other,
    }
}

fn resolve_member_type(php_ty: Option<&TypeExpr>, doc_ty: Option<&TypeExpr>) -> Option<TypeExpr> {
    // Prefer PHPDoc when it provides richer generic information
    match (doc_ty, php_ty) {
        (Some(d), _) => Some(d.clone()),
        (None, Some(p)) => Some(p.clone()),
        (None, None) => None,
    }
}

/// Convert a PhunGD TypeExpr into a GDScript type annotation.
/// Returns `None` for Variant (`mixed`, unrepresentable unions, nullable primitives).
fn render_gd_type(ty: &TypeExpr, symbols: &SymbolTable) -> Option<String> {
    match ty {
        TypeExpr::Named(n) => match n.as_str() {
            "int" => Some("int".to_string()),
            "float" => Some("float".to_string()),
            "bool" => Some("bool".to_string()),
            "void" => Some("void".to_string()),
            "string" | "GDString" => Some("String".to_string()),
            "callable" | "Callable" => Some("Callable".to_string()),
            "GDArray" => Some("Array".to_string()),
            "GDDictionary" => Some("Dictionary".to_string()),
            "GDObject" => Some("Object".to_string()),
            "mixed" | "array" | "null" => None,
            other => {
                if symbols.is_interface(other) {
                    Some("Object".to_string())
                } else {
                    match symbols.get_enum(other) {
                        Some(EnumKind::Pure | EnumKind::Int) => Some(format!("{other}.Type")),
                        Some(EnumKind::String) => Some("String".to_string()),
                        None => Some(other.to_string()),
                    }
                }
            }
        },
        TypeExpr::Generic { name, args } => match name.as_str() {
            "GDArray" => {
                if args.len() == 1 && is_gd_simple_type(&args[0]) {
                    render_gd_type(&args[0], symbols).map(|e| format!("Array[{e}]"))
                } else {
                    Some("Array".to_string())
                }
            }
            "GDDictionary" => {
                if args.len() == 2 && is_gd_simple_type(&args[0]) && is_gd_simple_type(&args[1]) {
                    match (
                        render_gd_type(&args[0], symbols),
                        render_gd_type(&args[1], symbols),
                    ) {
                        (Some(k), Some(v)) => Some(format!("Dictionary[{k}, {v}]")),
                        _ => Some("Dictionary".to_string()),
                    }
                } else {
                    Some("Dictionary".to_string())
                }
            }
            other => Some(map_class_name(other).to_string()),
        },
        TypeExpr::Nullable(inner) => {
            // GDScript primitives and builtin value types cannot hold `null`, so erase type to Variant
            if is_gd_non_nullable(inner, symbols) {
                None
            } else {
                render_gd_type(inner, symbols)
            }
        }
        TypeExpr::Union(items) => {
            // Normalize `GDDictionary|array` -> `Dictionary`, `GDArray|array` -> `Array`, `T|null` -> `Nullable(T)`
            let non_null: Vec<&TypeExpr> = items
                .iter()
                .filter(|t| !matches!(t, TypeExpr::Named(n) if n == "null"))
                .collect();
            let has_null = non_null.len() != items.len();
            if non_null.len() == 1 {
                if has_null && is_gd_non_nullable(non_null[0], symbols) {
                    return None;
                }
                return render_gd_type(non_null[0], symbols);
            }
            let non_array: Vec<&TypeExpr> = non_null
                .iter()
                .copied()
                .filter(|t| !matches!(t, TypeExpr::Named(n) if n == "array"))
                .collect();
            if non_array.len() == 1
                && (non_array[0].is_dictionary_like() || non_array[0].is_array_like())
            {
                return render_gd_type(non_array[0], symbols);
            }
            None
        }
    }
}

/// For local variables initialized from an untyped expression (like `dict.get(...)`),
/// avoid strict typed `Array[T]` / `Dictionary[K, V]` annotations that Godot 4 rejects at runtime
/// when assigned an untyped `Array` / `Dictionary`.
fn render_local_var_type(ty: &TypeExpr, init_expr: &Expr, symbols: &SymbolTable) -> Option<String> {
    let from_untyped_source = matches!(
        init_expr,
        Expr::Coalesce { .. } | Expr::Index { .. } | Expr::Var(_, _)
    );
    if from_untyped_source {
        match ty {
            TypeExpr::Generic { name, .. } if name == "GDArray" => return Some("Array".to_string()),
            TypeExpr::Generic { name, .. } if name == "GDDictionary" => {
                return Some("Dictionary".to_string());
            }
            _ => {}
        }
    }
    render_gd_type(ty, symbols)
}

fn default_value_for_type(ty: Option<&TypeExpr>, symbols: &SymbolTable) -> String {
    let Some(t) = ty else {
        return "null".to_string();
    };
    match t {
        TypeExpr::Named(n) => match n.as_str() {
            "int" => "0".to_string(),
            "float" => "0.0".to_string(),
            "bool" => "false".to_string(),
            "string" | "GDString" => "\"\"".to_string(),
            "GDArray" => "[]".to_string(),
            "GDDictionary" => "{}".to_string(),
            other => match symbols.get_enum(other) {
                Some(EnumKind::Pure | EnumKind::Int) => format!("0 as {other}.Type"),
                Some(EnumKind::String) => "\"\"".to_string(),
                None if symbols.is_builtin_value_type(other) => {
                    format!("{}()", map_class_name(other))
                }
                None => "null".to_string(),
            },
        },
        TypeExpr::Generic { name, .. } => match name.as_str() {
            "GDArray" => "[]".to_string(),
            "GDDictionary" => "{}".to_string(),
            _ => "null".to_string(),
        },
        _ => "null".to_string(),
    }
}

fn is_forbidden_array_fn(name: &str) -> bool {
    name.starts_with("array_") || matches!(name, "count" | "in_array" | "sizeof" | "sort" | "rsort" | "usort")
}

fn is_forbidden_string_fn(name: &str) -> bool {
    name.starts_with("str_")
        || matches!(
            name,
            "strlen"
                | "substr"
                | "strpos"
                | "strrpos"
                | "stripos"
                | "strtolower"
                | "strtoupper"
                | "trim"
                | "ltrim"
                | "rtrim"
                | "explode"
                | "implode"
                | "join"
                | "ucfirst"
                | "lcfirst"
        )
}

fn is_callable_expr(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr::Var(_, _)
            | Expr::ArrowFn { .. }
            | Expr::Closure { .. }
            | Expr::PropAccess { .. }
            | Expr::StaticAccess { .. }
            | Expr::Index { .. }
            | Expr::Call { .. }
            | Expr::MethodCall { .. }
            | Expr::StaticCall { .. }
            | Expr::FirstClassCallable { .. }
            | Expr::Pipe { .. }
    )
}

fn needs_parens_for_call(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr::ArrowFn { .. } | Expr::Closure { .. } | Expr::Pipe { .. }
    )
}

fn check_gd_reserved(name: &str, span: crate::error::Span) -> Result<(), TranspileError> {
    if is_gd_reserved_keyword(name) {
        return Err(TranspileError::codegen(
            format!(
                "Identifier `${name}` conflicts with GDScript reserved keyword `{name}`; please rename it"
            ),
            Some(span),
        ));
    }
    Ok(())
}

fn is_gd_reserved_keyword(name: &str) -> bool {
    matches!(
        name,
        "match"
            | "in"
            | "pass"
            | "is"
            | "as"
            | "not"
            | "and"
            | "or"
            | "func"
            | "var"
            | "const"
            | "signal"
            | "enum"
            | "class"
            | "class_name"
            | "extends"
            | "self"
            | "super"
            | "preload"
            | "await"
            | "yield"
            | "static"
            | "if"
            | "elif"
            | "else"
            | "for"
            | "while"
            | "break"
            | "continue"
            | "return"
            | "true"
            | "false"
            | "null"
            | "PI"
            | "TAU"
            | "INF"
            | "NAN"
            | "assert"
            | "breakpoint"
            | "void"
    )
}

fn unwrap_named_type(ty: &TypeExpr) -> Option<&str> {
    match ty {
        TypeExpr::Named(n) => Some(n.as_str()),
        TypeExpr::Generic { name, .. } => Some(name.as_str()),
        TypeExpr::Nullable(inner) => unwrap_named_type(inner),
        TypeExpr::Union(items) => {
            let non_null: Vec<&TypeExpr> = items
                .iter()
                .filter(|t| !matches!(t, TypeExpr::Named(n) if n == "null"))
                .collect();
            if non_null.len() == 1 {
                unwrap_named_type(non_null[0])
            } else {
                None
            }
        }
    }
}

fn indexed_element_type(ty: &TypeExpr) -> Option<TypeExpr> {
    match ty {
        TypeExpr::Nullable(inner) => indexed_element_type(inner),
        TypeExpr::Union(items) => {
            let non_null: Vec<&TypeExpr> = items
                .iter()
                .filter(|t| !matches!(t, TypeExpr::Named(n) if n == "null"))
                .collect();
            if non_null.len() == 1 {
                indexed_element_type(non_null[0])
            } else {
                None
            }
        }
        TypeExpr::Generic { name, args } => match name.as_str() {
            "GDArray" if args.len() == 1 => Some(args[0].clone()),
            "GDDictionary" if args.len() == 2 => Some(args[1].clone()),
            _ => None,
        },
        TypeExpr::Named(n) => match n.as_str() {
            "PackedVector2Array" => Some(TypeExpr::Named("Vector2".to_string())),
            "PackedVector3Array" => Some(TypeExpr::Named("Vector3".to_string())),
            "PackedVector4Array" => Some(TypeExpr::Named("Vector4".to_string())),
            "PackedColorArray" => Some(TypeExpr::Named("Color".to_string())),
            "PackedStringArray" => Some(TypeExpr::Named("string".to_string())),
            "PackedByteArray" | "PackedInt32Array" | "PackedInt64Array" => {
                Some(TypeExpr::Named("int".to_string()))
            }
            "PackedFloat32Array" | "PackedFloat64Array" => {
                Some(TypeExpr::Named("float".to_string()))
            }
            _ => None,
        },
    }
}

fn infer_builtin_binary_type<'a>(
    op: BinaryOp,
    a: &'a str,
    b: &'a str,
    symbols: &SymbolTable,
) -> Option<&'a str> {
    if a == b && symbols.is_builtin_value_type(a) {
        return Some(a);
    }
    if matches!(op, BinaryOp::Mul | BinaryOp::Div) {
        // Integer vectors scaled by float promote to float vectors in Godot 4
        if b == "float" {
            match a {
                "Vector2i" => return Some("Vector2"),
                "Vector3i" => return Some("Vector3"),
                "Vector4i" => return Some("Vector4"),
                _ => {}
            }
        }
        if op == BinaryOp::Mul && a == "float" {
            match b {
                "Vector2i" => return Some("Vector2"),
                "Vector3i" => return Some("Vector3"),
                "Vector4i" => return Some("Vector4"),
                _ => {}
            }
        }
        // Builtin value type scaled/divided by int or float
        if matches!(b, "int" | "float") && symbols.is_builtin_value_type(a) {
            return Some(a);
        }
        if op == BinaryOp::Mul && matches!(a, "int" | "float") && symbols.is_builtin_value_type(b) {
            return Some(b);
        }
    }
    if op == BinaryOp::Mul {
        match (a, b) {
            ("Transform2D", "Vector2") | ("Vector2", "Transform2D") => return Some("Vector2"),
            ("Transform2D", "Rect2") | ("Rect2", "Transform2D") => return Some("Rect2"),
            ("Transform2D", "PackedVector2Array") | ("PackedVector2Array", "Transform2D") => {
                return Some("PackedVector2Array");
            }
            ("Transform3D" | "Basis" | "Quaternion", "Vector3")
            | ("Vector3", "Transform3D" | "Basis" | "Quaternion") => return Some("Vector3"),
            ("Transform3D", "Plane") | ("Plane", "Transform3D") => return Some("Plane"),
            ("Transform3D", "AABB") | ("AABB", "Transform3D") => return Some("AABB"),
            ("Transform3D", "PackedVector3Array") | ("PackedVector3Array", "Transform3D") => {
                return Some("PackedVector3Array");
            }
            ("Projection", "Vector4") | ("Vector4", "Projection") => return Some("Vector4"),
            _ => {}
        }
    }
    None
}

fn is_gd_simple_type(ty: &TypeExpr) -> bool {
    match ty {
        TypeExpr::Named(n) => !matches!(n.as_str(), "mixed" | "array" | "null" | "callable"),
        _ => false,
    }
}

fn is_gd_non_nullable(ty: &TypeExpr, symbols: &SymbolTable) -> bool {
    matches!(
        ty,
        TypeExpr::Named(n)
            if matches!(n.as_str(), "int" | "float" | "bool" | "string" | "mixed")
                || symbols.is_builtin_value_type(n)
                || symbols.get_enum(n).is_some()
    )
}

fn bin_prec(op: BinaryOp) -> u8 {
    match op {
        BinaryOp::Or => 1,
        BinaryOp::And => 2,
        BinaryOp::BitOr => 3,
        BinaryOp::BitXor => 4,
        BinaryOp::BitAnd => 5,
        BinaryOp::Eq | BinaryOp::Neq => 6,
        BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => 7,
        BinaryOp::Shl | BinaryOp::Shr => 8,
        BinaryOp::Add | BinaryOp::Sub | BinaryOp::Concat => 9,
        BinaryOp::Mul | BinaryOp::Div | BinaryOp::Mod => 10,
        BinaryOp::Pow => 11,
    }
}

fn is_simple_var_or_prop(expr: &Expr) -> bool {
    match expr {
        Expr::Var(_, _) | Expr::Ident(_, _) | Expr::This(_) | Expr::StaticAccess { .. } => true,
        Expr::PropAccess { target, .. } => is_simple_var_or_prop(target),
        _ => false,
    }
}

fn is_trivial_literal_or_var(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr::Int(_, _)
            | Expr::Float(_, _)
            | Expr::Str(_, _)
            | Expr::Bool(_, _)
            | Expr::Null(_)
            | Expr::Var(_, _)
            | Expr::Ident(_, _)
    )
}

fn has_placeholder(args: &[Expr]) -> bool {
    args.iter().any(|a| matches!(a, Expr::Placeholder(_)))
}

fn count_placeholders(args: &[Expr]) -> usize {
    args.iter()
        .filter(|a| matches!(a, Expr::Placeholder(_)))
        .count()
}

fn substitute_placeholder(args: &[Expr], replacement: &Expr) -> Vec<Expr> {
    args.iter()
        .map(|a| {
            if matches!(a, Expr::Placeholder(_)) {
                replacement.clone()
            } else {
                a.clone()
            }
        })
        .collect()
}

fn match_range_for<'a>(
    init: Option<&'a Stmt>,
    cond: Option<&'a Expr>,
    update: Option<&'a Expr>,
) -> Option<(&'a str, &'a Expr, &'a Expr, bool)> {
    let Stmt::Assign {
        target: Expr::Var(init_var, _),
        op: AssignOp::Assign,
        value: start_expr,
        ..
    } = init?
    else {
        return None;
    };

    let Expr::Binary {
        op,
        left,
        right: end_expr,
        ..
    } = cond?
    else {
        return None;
    };

    let inclusive = match op {
        BinaryOp::Lt => false,
        BinaryOp::Le => true,
        _ => return None,
    };

    let Expr::Var(cond_var, _) = left.as_ref() else {
        return None;
    };
    if cond_var != init_var {
        return None;
    }

    let step_matches = match update? {
        Expr::PostfixInc {
            target,
            is_dec: false,
            ..
        }
        | Expr::PrefixInc {
            target,
            is_dec: false,
            ..
        } => matches!(target.as_ref(), Expr::Var(v, _) if v == init_var),
        Expr::AssignExpr {
            target,
            op: AssignOp::AddAssign,
            value,
            ..
        } => {
            matches!(target.as_ref(), Expr::Var(v, _) if v == init_var)
                && matches!(value.as_ref(), Expr::Int(n, _) if n == "1")
        }
        _ => false,
    };

    if step_matches {
        Some((init_var.as_str(), start_expr, end_expr, inclusive))
    } else {
        None
    }
}

fn render_as_int(cg: &Codegen, expr: &Expr) -> Result<String, TranspileError> {
    let s = cg.render_expr(expr, None)?;
    match expr {
        Expr::Int(_, _) => Ok(s),
        Expr::Cast { ty, .. } if ty == "int" => Ok(s),
        _ => Ok(format!("int({s})")),
    }
}

fn escape_gd_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}
