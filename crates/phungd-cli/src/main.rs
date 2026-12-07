use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

use phungd_core::SymbolTable;

fn main() {
    if let Err(err) = run() {
        eprintln!("error: {err}");
        process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        print_usage();
        return Ok(());
    }

    let mut input_path: Option<PathBuf> = None;
    let mut output_path: Option<PathBuf> = None;
    let mut to_stdout = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--out" => {
                i += 1;
                let Some(p) = args.get(i) else {
                    return Err("Missing path after -o / --out".to_string());
                };
                output_path = Some(PathBuf::from(p));
            }
            "--stdout" => {
                to_stdout = true;
            }
            arg if arg.starts_with('-') => {
                return Err(format!("Unknown option: {arg}"));
            }
            path => {
                if input_path.is_some() {
                    return Err(format!("Unexpected extra argument: {path}"));
                }
                input_path = Some(PathBuf::from(path));
            }
        }
        i += 1;
    }

    let Some(input) = input_path else {
        return Err("No input file or directory specified".to_string());
    };

    if input.is_dir() {
        if to_stdout {
            return Err("--stdout cannot be used with a directory input".to_string());
        }
        let mut files = Vec::new();
        collect_phun_files(&input, &mut files)?;

        let symbols = build_symbol_table(&files);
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

            let out = if let Some(root) = output_path.as_deref() {
                let rel = path.strip_prefix(&input).unwrap_or(path);
                root.join(rel).with_extension("gd")
            } else {
                path.with_extension("gd")
            };

            write_output(&out, &gdscript)?;
            println!("{} -> {}", path.display(), out.display());
            emitted += 1;
        }
        println!("Transpiled {emitted} file(s) ({erased} interface/trait file(s) erased).");
        return Ok(());
    }

    // Single file mode: scan sibling .phun files to resolve cross-file enums/interfaces/traits/symbols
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
    let symbols = build_symbol_table(&sibling_files);

    let source = fs::read_to_string(&input)
        .map_err(|e| format!("Failed to read '{}': {e}", input.display()))?;
    let gdscript = phungd_core::transpile_with_symbols(&source, &symbols)
        .map_err(|e| format!("{}: {e}", input.display()))?;

    if to_stdout {
        print!("{gdscript}");
    } else if gdscript.is_empty() {
        println!(
            "{} -> (erased at compile time, no .gd emitted)",
            input.display()
        );
    } else {
        let out = output_path.unwrap_or_else(|| input.with_extension("gd"));
        write_output(&out, &gdscript)?;
        println!("{} -> {}", input.display(), out.display());
    }

    Ok(())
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

fn build_symbol_table(files: &[PathBuf]) -> SymbolTable {
    let mut symbols = SymbolTable::new();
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

fn print_usage() {
    println!(
        "phungd - PhunGD (.phun) to Godot 4 GDScript (.gd) transpiler\n\
         \n\
         USAGE:\n\
           phungd <input.phun | dir> [OPTIONS]\n\
         \n\
         OPTIONS:\n\
           -o, --out <path>   Output file path (or output directory for dir input)\n\
           --stdout           Print transpiled GDScript to stdout\n\
           -h, --help         Show this help message"
    );
}
