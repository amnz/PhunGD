use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command};
use std::thread;
use std::time::{Duration, SystemTime};

use phungd_core::{
    DEFAULT_STUB_CHUNK_BYTES, GodotApi, GodotTypeIndex, SymbolTable, write_split_php_stubs,
};

fn main() {
    if let Err(err) = run() {
        eprintln!("error: {err}");
        process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args[0] == "-h" || args[0] == "--help" {
        print_usage();
        return Ok(());
    }

    match args[0].as_str() {
        "check" => run_check(&args[1..]),
        "gen-stubs" => run_gen_stubs(&args[1..]),
        "build" => run_build(&args[1..]),
        _ => run_build(&args),
    }
}

// =============================================================================
// Subcommand: build (default) & --watch
// =============================================================================

struct BuildArgs {
    input: PathBuf,
    output: Option<PathBuf>,
    to_stdout: bool,
    watch: bool,
    api_path: Option<PathBuf>,
}

fn parse_build_args(args: &[String]) -> Result<BuildArgs, String> {
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut to_stdout = false;
    let mut watch = false;
    let mut api_path: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print_usage();
                process::exit(0);
            }
            "-o" | "--out" => {
                i += 1;
                let Some(p) = args.get(i) else {
                    return Err("Missing path after -o / --out".to_string());
                };
                output = Some(PathBuf::from(p));
            }
            "--api" => {
                i += 1;
                let Some(p) = args.get(i) else {
                    return Err("Missing path after --api".to_string());
                };
                api_path = Some(PathBuf::from(p));
            }
            "--stdout" => to_stdout = true,
            "-w" | "--watch" => watch = true,
            arg if arg.starts_with('-') => {
                return Err(format!("Unknown option: {arg}"));
            }
            path => {
                if input.is_some() {
                    return Err(format!("Unexpected extra argument: {path}"));
                }
                input = Some(PathBuf::from(path));
            }
        }
        i += 1;
    }

    let Some(input) = input else {
        return Err("No input file or directory specified".to_string());
    };
    if watch && to_stdout {
        return Err("--watch cannot be combined with --stdout".to_string());
    }

    Ok(BuildArgs {
        input,
        output,
        to_stdout,
        watch,
        api_path,
    })
}

fn run_build(args: &[String]) -> Result<(), String> {
    let cfg = parse_build_args(args)?;
    let godot_index = load_godot_type_index(cfg.api_path.as_deref(), &cfg.input)?;

    if cfg.watch {
        return run_watch_loop(&cfg, godot_index.as_ref());
    }

    execute_build_once(&cfg, godot_index.as_ref())
}

fn execute_build_once(
    cfg: &BuildArgs,
    godot_index: Option<&GodotTypeIndex>,
) -> Result<(), String> {
    if cfg.input.is_dir() {
        if cfg.to_stdout {
            return Err("--stdout cannot be used with a directory input".to_string());
        }
        let mut files = Vec::new();
        collect_phun_files(&cfg.input, &mut files)?;
        files.sort();

        let symbols = build_symbol_table(&files, godot_index);
        let mut emitted = 0;
        let mut erased = 0;
        for path in &files {
            let source = fs::read_to_string(path)
                .map_err(|e| format!("Failed to read '{}': {e}", path.display()))?;
            let gdscript = phungd_core::transpile_with_symbols(&source, &symbols)
                .map_err(|e| format!("{}: {e}", path.display()))?;

            if gdscript.is_empty() {
                println!(
                    "{} -> (erased at compile time, no .gd emitted)",
                    path.display()
                );
                erased += 1;
                continue;
            }

            let out = resolve_dir_output(path, &cfg.input, cfg.output.as_deref());
            write_output(&out, &gdscript)?;
            println!("{} -> {}", path.display(), out.display());
            emitted += 1;
        }
        println!("Transpiled {emitted} file(s) ({erased} interface/trait file(s) erased).");
        return Ok(());
    }

    // Single file mode: scan sibling .phun files to resolve cross-file enums/interfaces/traits
    let sibling_files = collect_sibling_phun_files(&cfg.input);
    let symbols = build_symbol_table(&sibling_files, godot_index);

    let source = fs::read_to_string(&cfg.input)
        .map_err(|e| format!("Failed to read '{}': {e}", cfg.input.display()))?;
    let gdscript = phungd_core::transpile_with_symbols(&source, &symbols)
        .map_err(|e| format!("{}: {e}", cfg.input.display()))?;

    if cfg.to_stdout {
        print!("{gdscript}");
    } else if gdscript.is_empty() {
        println!(
            "{} -> (erased at compile time, no .gd emitted)",
            cfg.input.display()
        );
    } else {
        let out = cfg
            .output
            .clone()
            .unwrap_or_else(|| cfg.input.with_extension("gd"));
        write_output(&out, &gdscript)?;
        println!("{} -> {}", cfg.input.display(), out.display());
    }
    Ok(())
}

type FileStamp = (SystemTime, u64);

fn run_watch_loop(cfg: &BuildArgs, godot_index: Option<&GodotTypeIndex>) -> Result<(), String> {
    println!(
        "[watch] Watching '{}' for .phun changes (Ctrl+C to stop)...",
        cfg.input.display()
    );

    if let Err(err) = execute_build_once(cfg, godot_index) {
        eprintln!("[watch] error: {err}");
    }

    let mut prev_stamps = snapshot_watch_targets(&cfg.input)?;

    loop {
        thread::sleep(Duration::from_millis(250));
        let curr_stamps = match snapshot_watch_targets(&cfg.input) {
            Ok(s) => s,
            Err(err) => {
                eprintln!("[watch] scan error: {err}");
                continue;
            }
        };

        let mut changed: Vec<PathBuf> = Vec::new();
        let mut removed = false;

        for (path, stamp) in &curr_stamps {
            if prev_stamps.get(path) != Some(stamp) {
                changed.push(path.clone());
            }
        }
        for path in prev_stamps.keys() {
            if !curr_stamps.contains_key(path) {
                removed = true;
            }
        }

        if changed.is_empty() && !removed {
            continue;
        }
        prev_stamps = curr_stamps;

        // If any changed file defines an enum/interface/trait (or a file was deleted),
        // rebuild everything so cross-file dependents stay in sync.
        let needs_full_rebuild = removed || changed.iter().any(|p| is_shared_symbol_file(p));

        if needs_full_rebuild || !cfg.input.is_dir() {
            println!("[watch] Rebuilding...");
            if let Err(err) = execute_build_once(cfg, godot_index) {
                eprintln!("[watch] error: {err}");
            }
        } else {
            let mut all_files = Vec::new();
            let _ = collect_phun_files(&cfg.input, &mut all_files);
            let symbols = build_symbol_table(&all_files, godot_index);
            for path in &changed {
                match fs::read_to_string(path)
                    .map_err(|e| format!("Failed to read '{}': {e}", path.display()))
                    .and_then(|src| {
                        phungd_core::transpile_with_symbols(&src, &symbols)
                            .map_err(|e| format!("{}: {e}", path.display()))
                    }) {
                    Ok(gdscript) => {
                        if gdscript.is_empty() {
                            println!("[watch] {} -> (erased)", path.display());
                        } else {
                            let out = resolve_dir_output(path, &cfg.input, cfg.output.as_deref());
                            if let Err(err) = write_output(&out, &gdscript) {
                                eprintln!("[watch] error: {err}");
                            } else {
                                println!("[watch] {} -> {}", path.display(), out.display());
                            }
                        }
                    }
                    Err(err) => {
                        eprintln!("[watch] error: {err}");
                    }
                }
            }
        }
    }
}

fn snapshot_watch_targets(input: &Path) -> Result<HashMap<PathBuf, FileStamp>, String> {
    let mut files = Vec::new();
    if input.is_dir() {
        collect_phun_files(input, &mut files)?;
    } else {
        files = collect_sibling_phun_files(input);
    }
    let mut map = HashMap::new();
    for path in files {
        if let Ok(meta) = fs::metadata(&path) {
            let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            map.insert(path, (mtime, meta.len()));
        }
    }
    Ok(map)
}

fn is_shared_symbol_file(path: &Path) -> bool {
    let Ok(src) = fs::read_to_string(path) else {
        return true;
    };
    match phungd_core::parse(&src) {
        Ok(file) => !matches!(file.item, phungd_core::ast::FileItem::Class(_)),
        Err(_) => false,
    }
}

// =============================================================================
// Subcommand: check (validate without emitting .gd files)
// =============================================================================

fn run_check(args: &[String]) -> Result<(), String> {
    let mut input: Option<PathBuf> = None;
    let mut api_path: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print_usage();
                return Ok(());
            }
            "--api" => {
                i += 1;
                let Some(p) = args.get(i) else {
                    return Err("Missing path after --api".to_string());
                };
                api_path = Some(PathBuf::from(p));
            }
            arg if arg.starts_with('-') => {
                return Err(format!("Unknown option for check: {arg}"));
            }
            path => {
                if input.is_some() {
                    return Err(format!("Unexpected extra argument: {path}"));
                }
                input = Some(PathBuf::from(path));
            }
        }
        i += 1;
    }

    let Some(input) = input else {
        return Err("Usage: phungd check <input.phun | dir> [--api <path>]".to_string());
    };

    let godot_index = load_godot_type_index(api_path.as_deref(), &input)?;

    let files = if input.is_dir() {
        let mut f = Vec::new();
        collect_phun_files(&input, &mut f)?;
        f.sort();
        f
    } else {
        vec![input.clone()]
    };

    let symbol_files = if input.is_dir() {
        files.clone()
    } else {
        collect_sibling_phun_files(&input)
    };
    let symbols = build_symbol_table(&symbol_files, godot_index.as_ref());

    let mut errors: Vec<String> = Vec::new();
    for path in &files {
        match fs::read_to_string(path) {
            Ok(source) => {
                if let Err(err) = phungd_core::transpile_with_symbols(&source, &symbols) {
                    errors.push(format!("{}: {err}", path.display()));
                }
            }
            Err(e) => {
                errors.push(format!("Failed to read '{}': {e}", path.display()));
            }
        }
    }

    if !errors.is_empty() {
        for err in &errors {
            eprintln!("error: {err}");
        }
        return Err(format!(
            "Check failed with {} error(s) across {} file(s).",
            errors.len(),
            files.len()
        ));
    }

    println!("Checked {} file(s): OK", files.len());
    Ok(())
}

// =============================================================================
// Subcommand: gen-stubs (from extension_api.json or live `godot --dump-extension-api`)
// =============================================================================

fn run_gen_stubs(args: &[String]) -> Result<(), String> {
    let mut api_json_input: Option<PathBuf> = None;
    let mut from_godot = false;
    let mut single_file = false;
    let mut godot_bin = "godot".to_string();
    let mut stubs_out: Option<PathBuf> = None;
    let mut api_out = PathBuf::from("stubs/godot_api_types.json");

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print_usage();
                return Ok(());
            }
            "--from-godot" => from_godot = true,
            "--single-file" => single_file = true,
            "--godot" => {
                i += 1;
                let Some(b) = args.get(i) else {
                    return Err("Missing executable name/path after --godot".to_string());
                };
                godot_bin = b.clone();
                from_godot = true;
            }
            "-o" | "--out" => {
                i += 1;
                let Some(p) = args.get(i) else {
                    return Err("Missing path after -o / --out".to_string());
                };
                stubs_out = Some(PathBuf::from(p));
            }
            "--api-out" => {
                i += 1;
                let Some(p) = args.get(i) else {
                    return Err("Missing path after --api-out".to_string());
                };
                api_out = PathBuf::from(p);
            }
            arg if arg.starts_with('-') => {
                return Err(format!("Unknown option for gen-stubs: {arg}"));
            }
            path => {
                if api_json_input.is_some() {
                    return Err(format!("Unexpected extra argument: {path}"));
                }
                api_json_input = Some(PathBuf::from(path));
            }
        }
        i += 1;
    }

    let raw_json = if let Some(path) = api_json_input {
        fs::read_to_string(&path)
            .map_err(|e| format!("Failed to read '{}': {e}", path.display()))?
    } else {
        if !from_godot {
            println!("No extension_api.json specified; invoking `{godot_bin} --headless --dump-extension-api`...");
        }
        dump_extension_api_from_godot(&godot_bin)?
    };

    let api = GodotApi::from_extension_api_json(&raw_json)
        .map_err(|e| format!("Failed to parse extension_api.json: {e}"))?;

    let type_index = api.to_type_index();
    let index_json = type_index.to_json();
    write_output(&api_out, &index_json)?;

    println!(
        "Generated stubs from {} ({} classes, {} utilities, {} global constants):",
        api.godot_version,
        api.classes.len(),
        api.utility_functions.len(),
        api.global_constants.len()
    );

    if single_file {
        let out_path = stubs_out.unwrap_or_else(|| PathBuf::from("stubs/godot_stubs.php"));
        let php_stubs = api.generate_php_stubs();
        write_output(&out_path, &php_stubs)?;
        println!("  PHP stubs  -> {}", out_path.display());
    } else {
        let (stubs_dir, prefix) = resolve_split_stubs_target(stubs_out.as_deref());
        let split_files =
            api.generate_split_php_stubs_with_prefix(&prefix, DEFAULT_STUB_CHUNK_BYTES);
        let written = write_split_php_stubs(&stubs_dir, &prefix, &split_files)?;
        for path in &written {
            let kb = fs::metadata(path).map(|m| m.len() / 1024).unwrap_or(0);
            println!("  PHP stubs  -> {} ({kb} KB)", path.display());
        }
    }

    println!("  Type index -> {}", api_out.display());
    Ok(())
}

fn resolve_split_stubs_target(out: Option<&Path>) -> (PathBuf, String) {
    match out {
        None => (PathBuf::from("stubs"), "godot_stubs".to_string()),
        Some(p) if p.extension().and_then(|e| e.to_str()) == Some("php") => {
            let dir = p
                .parent()
                .filter(|d| !d.as_os_str().is_empty())
                .map(|d| d.to_path_buf())
                .unwrap_or_else(|| PathBuf::from("."));
            let stem = p
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("godot_stubs")
                .to_string();
            (dir, stem)
        }
        Some(dir) => (dir.to_path_buf(), "godot_stubs".to_string()),
    }
}

fn dump_extension_api_from_godot(godot_bin: &str) -> Result<String, String> {
    let tmp_dir = env::temp_dir().join(format!("phungd_extapi_{}", process::id()));
    fs::create_dir_all(&tmp_dir)
        .map_err(|e| format!("Failed to create temp directory '{}': {e}", tmp_dir.display()))?;

    let status = Command::new(godot_bin)
        .args(["--headless", "--dump-extension-api"])
        .current_dir(&tmp_dir)
        .status()
        .map_err(|e| format!("Failed to invoke `{godot_bin}`: {e}"))?;

    if !status.success() {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err(format!(
            "`{godot_bin} --headless --dump-extension-api` exited with status {status}"
        ));
    }

    let dump_path = tmp_dir.join("extension_api.json");
    let content = fs::read_to_string(&dump_path)
        .map_err(|e| format!("Failed to read dumped '{}': {e}", dump_path.display()));
    let _ = fs::remove_dir_all(&tmp_dir);
    content
}

// =============================================================================
// Shared Utilities
// =============================================================================

fn load_godot_type_index(
    explicit_path: Option<&Path>,
    input_path: &Path,
) -> Result<Option<GodotTypeIndex>, String> {
    let candidate = if let Some(p) = explicit_path {
        Some(p.to_path_buf())
    } else {
        find_default_api_index(input_path)
    };

    let Some(path) = candidate else {
        return Ok(None);
    };

    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read Godot API file '{}': {e}", path.display()))?;

    // Support both compact `godot_api_types.json` and full `extension_api.json`
    if raw.contains("\"header\"") && raw.contains("\"builtin_classes\"") && raw.contains("\"classes\"")
    {
        let api = GodotApi::from_extension_api_json(&raw)
            .map_err(|e| format!("Failed to parse '{}': {e}", path.display()))?;
        Ok(Some(api.to_type_index()))
    } else {
        let idx = GodotTypeIndex::from_json(&raw)
            .map_err(|e| format!("Failed to parse '{}': {e}", path.display()))?;
        Ok(Some(idx))
    }
}

fn find_default_api_index(input_path: &Path) -> Option<PathBuf> {
    let cwd_default = PathBuf::from("stubs/godot_api_types.json");
    if cwd_default.is_file() {
        return Some(cwd_default);
    }
    let start_dir = if input_path.is_dir() {
        input_path.to_path_buf()
    } else {
        input_path.parent().map(|p| p.to_path_buf()).unwrap_or_default()
    };
    let mut cur = if start_dir.as_os_str().is_empty() {
        env::current_dir().ok()?
    } else {
        start_dir
    };
    for _ in 0..6 {
        let candidate = cur.join("stubs/godot_api_types.json");
        if candidate.is_file() {
            return Some(candidate);
        }
        if !cur.pop() {
            break;
        }
    }
    None
}

fn collect_sibling_phun_files(input: &Path) -> Vec<PathBuf> {
    let mut sibling_files = Vec::new();
    if let Some(parent) = input.parent() {
        let dir = if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        };
        if dir.is_dir() {
            let _ = collect_phun_files(dir, &mut sibling_files);
        }
    }
    sibling_files
}

fn collect_phun_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir)
        .map_err(|e| format!("Failed to read directory '{}': {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("Directory entry error: {e}"))?;
        let path = entry.path();
        if path.is_dir() {
            collect_phun_files(&path, out)?;
        } else if path.extension().and_then(|e| e.to_str()) == Some("phun") {
            out.push(path);
        }
    }
    Ok(())
}

fn build_symbol_table(files: &[PathBuf], godot_index: Option<&GodotTypeIndex>) -> SymbolTable {
    let mut symbols = SymbolTable::new();
    if let Some(idx) = godot_index {
        symbols.load_godot_type_index(idx);
    }
    for path in files {
        if let Ok(src) = fs::read_to_string(path) {
            let _ = symbols.register_source(&src);
        }
    }
    symbols
}

fn resolve_dir_output(file: &Path, in_root: &Path, out_root: Option<&Path>) -> PathBuf {
    if let Some(root) = out_root {
        let rel = file.strip_prefix(in_root).unwrap_or(file);
        root.join(rel).with_extension("gd")
    } else {
        file.with_extension("gd")
    }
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

fn print_usage() {
    println!(
        "phungd - PhunGD (.phun) to Godot 4 GDScript (.gd) transpiler\n\
         \n\
         USAGE:\n\
           phungd [build] <input.phun | dir> [OPTIONS]\n\
           phungd check <input.phun | dir> [--api <path>]\n\
           phungd gen-stubs [<extension_api.json> | --from-godot] [OPTIONS]\n\
         \n\
         BUILD OPTIONS:\n\
           -o, --out <path>       Output file path (or output directory for dir input)\n\
           --stdout               Print transpiled GDScript to stdout\n\
           -w, --watch            Watch .phun files and automatically re-transpile on change\n\
           --api <path>           Path to godot_api_types.json or extension_api.json\n\
                                  (auto-detected from stubs/godot_api_types.json if present)\n\
         \n\
         GEN-STUBS OPTIONS:\n\
           --from-godot           Invoke `godot --headless --dump-extension-api` automatically\n\
           --godot <bin>          Path to Godot executable (implies --from-godot)\n\
           -o, --out <dir|path>   Output stubs directory (default: stubs/, split < 550 KB/file)\n\
           --single-file          Emit a single monolithic PHP stubs file instead of splitting\n\
           --api-out <path>       Output compact type cache (default: stubs/godot_api_types.json)\n\
         \n\
         GENERAL:\n\
           -h, --help             Show this help message"
    );
}
