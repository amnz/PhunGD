use std::fs;
use std::path::{Path, PathBuf};

use godot::prelude::*;
use phungd_core::{
    DEFAULT_STUB_CHUNK_BYTES, GodotApi, GodotTypeIndex, SymbolTable, write_split_php_stubs,
};

struct PhunGDExtension;

#[gdextension]
unsafe impl ExtensionLibrary for PhunGDExtension {}

/// Godot-accessible bridge to `phungd-core` for the PhunGD EditorPlugin.
///
/// All transpilation logic lives in `phungd-core`; this class only marshals paths,
/// source text, and result dictionaries across the GDExtension boundary.
#[derive(GodotClass)]
#[class(base=RefCounted, init)]
struct PhunGDTranspiler {
    base: Base<RefCounted>,
}

#[godot_api]
impl PhunGDTranspiler {
    /// Transpile a single `.phun` source string directly in memory.
    /// Returns `{ "ok": bool, "gdscript": String, "erased": bool, "error": String }`.
    #[func]
    fn transpile_source(source: GString) -> VarDictionary {
        let mut res = VarDictionary::new();
        let src = source.to_string();
        match phungd_core::transpile(&src) {
            Ok(gd) => {
                let erased = gd.is_empty();
                res.set("ok", true);
                res.set("gdscript", gd);
                res.set("erased", erased);
                res.set("error", "");
            }
            Err(err) => {
                res.set("ok", false);
                res.set("gdscript", "");
                res.set("erased", false);
                res.set("error", err.to_string());
            }
        }
        res
    }

    /// Transpile a single `.phun` file on disk (auto-scanning sibling `.phun` files for symbols).
    /// Pass empty `output_path` to emit alongside the input as `.gd`.
    /// Returns `{ "ok": bool, "output": String, "erased": bool, "error": String }`.
    #[func]
    fn transpile_file(
        input_path: GString,
        output_path: GString,
        api_json_path: GString,
    ) -> VarDictionary {
        let mut res = VarDictionary::new();
        let input = PathBuf::from(input_path.to_string());
        let api_opt = non_empty_path(&api_json_path);

        let result = (|| -> Result<(String, bool), String> {
            let godot_idx = load_godot_index(api_opt.as_deref())?;
            let siblings = collect_sibling_phun_files(&input);
            let symbols = build_symbol_table(&siblings, godot_idx.as_ref());

            let source = fs::read_to_string(&input)
                .map_err(|e| format!("Failed to read '{}': {e}", input.display()))?;
            let gd = phungd_core::transpile_with_symbols(&source, &symbols)
                .map_err(|e| format!("{}: {e}", input.display()))?;

            if gd.is_empty() {
                return Ok((String::new(), true));
            }

            let out = non_empty_path(&output_path)
                .unwrap_or_else(|| input.with_extension("gd"));
            write_output(&out, &gd)?;
            Ok((out.to_string_lossy().into_owned(), false))
        })();

        match result {
            Ok((out, erased)) => {
                res.set("ok", true);
                res.set("output", out);
                res.set("erased", erased);
                res.set("error", "");
            }
            Err(err) => {
                res.set("ok", false);
                res.set("output", "");
                res.set("erased", false);
                res.set("error", err);
            }
        }
        res
    }

    /// Transpile all `.phun` files under `dir_path` (2-pass cross-file symbol resolution).
    /// Pass empty `out_dir_path` to emit `.gd` files next to each `.phun` file.
    /// Returns `{ "ok": bool, "emitted": int, "erased": int, "outputs": Array[String], "errors": Array[String] }`.
    #[func]
    fn transpile_directory(
        dir_path: GString,
        out_dir_path: GString,
        api_json_path: GString,
    ) -> VarDictionary {
        let mut res = VarDictionary::new();
        let dir = PathBuf::from(dir_path.to_string());
        let out_root = non_empty_path(&out_dir_path);
        let api_opt = non_empty_path(&api_json_path);

        let mut outputs: Array<GString> = Array::new();
        let mut errors: Array<GString> = Array::new();
        let mut emitted: i64 = 0;
        let mut erased: i64 = 0;

        let godot_idx = match load_godot_index(api_opt.as_deref()) {
            Ok(v) => v,
            Err(e) => {
                errors.push(&GString::from(&e));
                res.set("ok", false);
                res.set("emitted", 0i64);
                res.set("erased", 0i64);
                res.set("outputs", &outputs);
                res.set("errors", &errors);
                return res;
            }
        };

        let mut files = Vec::new();
        if let Err(e) = collect_phun_files(&dir, &mut files) {
            errors.push(&GString::from(&e));
            res.set("ok", false);
            res.set("emitted", 0i64);
            res.set("erased", 0i64);
            res.set("outputs", &outputs);
            res.set("errors", &errors);
            return res;
        }
        files.sort();

        let symbols = build_symbol_table(&files, godot_idx.as_ref());

        for path in &files {
            match fs::read_to_string(path)
                .map_err(|e| format!("Failed to read '{}': {e}", path.display()))
                .and_then(|src| {
                    phungd_core::transpile_with_symbols(&src, &symbols)
                        .map_err(|e| format!("{}: {e}", path.display()))
                }) {
                Ok(gd) => {
                    if gd.is_empty() {
                        erased += 1;
                        continue;
                    }
                    let out = if let Some(ref root) = out_root {
                        let rel = path.strip_prefix(&dir).unwrap_or(path);
                        root.join(rel).with_extension("gd")
                    } else {
                        path.with_extension("gd")
                    };
                    if let Err(e) = write_output(&out, &gd) {
                        errors.push(&GString::from(&e));
                    } else {
                        outputs.push(&GString::from(&out.to_string_lossy().into_owned()));
                        emitted += 1;
                    }
                }
                Err(e) => {
                    errors.push(&GString::from(&e));
                }
            }
        }

        res.set("ok", errors.is_empty());
        res.set("emitted", emitted);
        res.set("erased", erased);
        res.set("outputs", &outputs);
        res.set("errors", &errors);
        res
    }

    /// Validate all `.phun` files under `dir_path` without writing any `.gd` files.
    /// Returns `{ "ok": bool, "checked": int, "errors": Array[String] }`.
    #[func]
    fn check_directory(dir_path: GString, api_json_path: GString) -> VarDictionary {
        let mut res = VarDictionary::new();
        let dir = PathBuf::from(dir_path.to_string());
        let api_opt = non_empty_path(&api_json_path);
        let mut errors: Array<GString> = Array::new();

        let godot_idx = match load_godot_index(api_opt.as_deref()) {
            Ok(v) => v,
            Err(e) => {
                errors.push(&GString::from(&e));
                res.set("ok", false);
                res.set("checked", 0i64);
                res.set("errors", &errors);
                return res;
            }
        };

        let mut files = Vec::new();
        if let Err(e) = collect_phun_files(&dir, &mut files) {
            errors.push(&GString::from(&e));
            res.set("ok", false);
            res.set("checked", 0i64);
            res.set("errors", &errors);
            return res;
        }
        files.sort();

        let symbols = build_symbol_table(&files, godot_idx.as_ref());
        for path in &files {
            match fs::read_to_string(path) {
                Ok(src) => {
                    if let Err(e) = phungd_core::transpile_with_symbols(&src, &symbols) {
                        errors.push(&GString::from(&format!("{}: {e}", path.display())));
                    }
                }
                Err(e) => {
                    errors.push(&GString::from(&format!(
                        "Failed to read '{}': {e}",
                        path.display()
                    )));
                }
            }
        }

        res.set("ok", errors.is_empty());
        res.set("checked", files.len() as i64);
        res.set("errors", &errors);
        res
    }

    /// Generate split `godot_stubs_*.php` files and `godot_api_types.json` from a dumped `extension_api.json`.
    /// `stubs_out_path` may be either a directory (e.g. `stubs`) or a legacy `.php` file path
    /// (in which case split files are written into its parent directory).
    /// Returns `{ "ok": bool, "classes": int, "files": Array[String], "error": String }`.
    #[func]
    fn generate_stubs(
        ext_api_json_path: GString,
        stubs_out_path: GString,
        api_out_path: GString,
    ) -> VarDictionary {
        let mut res = VarDictionary::new();
        let mut files_arr: Array<GString> = Array::new();
        let result = (|| -> Result<(i64, Vec<PathBuf>), String> {
            let raw = fs::read_to_string(ext_api_json_path.to_string())
                .map_err(|e| format!("Failed to read extension_api.json: {e}"))?;
            let api = GodotApi::from_extension_api_json(&raw)?;
            let out_p = PathBuf::from(stubs_out_path.to_string());
            let (stubs_dir, prefix) = if out_p.extension().and_then(|e| e.to_str()) == Some("php") {
                let dir = out_p
                    .parent()
                    .filter(|d| !d.as_os_str().is_empty())
                    .map(|d| d.to_path_buf())
                    .unwrap_or_else(|| PathBuf::from("."));
                let stem = out_p
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("godot_stubs")
                    .to_string();
                (dir, stem)
            } else {
                (out_p, "godot_stubs".to_string())
            };
            let split = api.generate_split_php_stubs_with_prefix(&prefix, DEFAULT_STUB_CHUNK_BYTES);
            let written = write_split_php_stubs(&stubs_dir, &prefix, &split)?;
            write_output(
                Path::new(&api_out_path.to_string()),
                &api.to_type_index().to_json(),
            )?;
            Ok((api.classes.len() as i64, written))
        })();

        match result {
            Ok((count, written)) => {
                for p in &written {
                    files_arr.push(&GString::from(&p.to_string_lossy().into_owned()));
                }
                res.set("ok", true);
                res.set("classes", count);
                res.set("files", &files_arr);
                res.set("error", "");
            }
            Err(err) => {
                res.set("ok", false);
                res.set("classes", 0i64);
                res.set("files", &files_arr);
                res.set("error", err);
            }
        }
        res
    }
}

fn non_empty_path(s: &GString) -> Option<PathBuf> {
    let raw = s.to_string();
    if raw.trim().is_empty() {
        None
    } else {
        Some(PathBuf::from(raw))
    }
}

fn load_godot_index(path: Option<&Path>) -> Result<Option<GodotTypeIndex>, String> {
    let Some(p) = path else {
        return Ok(None);
    };
    if !p.is_file() {
        return Ok(None);
    }
    let raw = fs::read_to_string(p)
        .map_err(|e| format!("Failed to read Godot API file '{}': {e}", p.display()))?;
    if raw.contains("\"header\"") && raw.contains("\"builtin_classes\"") && raw.contains("\"classes\"")
    {
        Ok(Some(GodotApi::from_extension_api_json(&raw)?.to_type_index()))
    } else {
        Ok(Some(GodotTypeIndex::from_json(&raw)?))
    }
}

fn collect_sibling_phun_files(input: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(parent) = input.parent() {
        if parent.is_dir() {
            let _ = collect_phun_files(parent, &mut out);
        }
    }
    out
}

fn collect_phun_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir)
        .map_err(|e| format!("Failed to read directory '{}': {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("Directory entry error: {e}"))?;
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        // Skip hidden dirs (.godot, .git) and addons/ by default when scanning project root
        if path.is_dir() {
            if name.starts_with('.') || name == "addons" {
                continue;
            }
            collect_phun_files(&path, out)?;
        } else if path.extension().and_then(|e| e.to_str()) == Some("phun") {
            out.push(path);
        }
    }
    Ok(())
}

fn build_symbol_table(files: &[PathBuf], godot_idx: Option<&GodotTypeIndex>) -> SymbolTable {
    let mut symbols = SymbolTable::new();
    if let Some(idx) = godot_idx {
        symbols.load_godot_type_index(idx);
    }
    for path in files {
        if let Ok(src) = fs::read_to_string(path) {
            let _ = symbols.register_source(&src);
        }
    }
    symbols
}

fn write_output(out: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create directory '{}': {e}", parent.display()))?;
        }
    }
    fs::write(out, content).map_err(|e| format!("Failed to write '{}': {e}", out.display()))
}
