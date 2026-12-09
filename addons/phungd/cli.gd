extends SceneTree

const PhunGDConfig = preload("res://addons/phungd/config.gd")


func _init() -> void:
	var args := OS.get_cmdline_user_args()
	var cmd := "build"
	var src_override := ""
	var out_override := ""
	var stubs_override := ""
	var force_in_place := false

	var i := 0
	while i < args.size():
		var arg := args[i]
		match arg:
			"-h", "--help", "help":
				_print_usage()
				quit(0)
				return
			"build", "check", "gen-stubs":
				cmd = arg
			"--src", "--source":
				if i + 1 >= args.size():
					push_error("[PhunGD] Missing directory after %s" % arg)
					quit(1)
					return
				i += 1
				src_override = args[i]
			"-o", "--out", "--output":
				if i + 1 >= args.size():
					push_error("[PhunGD] Missing directory after %s" % arg)
					quit(1)
					return
				i += 1
				out_override = args[i]
			"--stubs":
				if i + 1 >= args.size():
					push_error("[PhunGD] Missing directory after %s" % arg)
					quit(1)
					return
				i += 1
				stubs_override = args[i]
			"--in-place":
				force_in_place = true
			_:
				push_error("[PhunGD] Unknown argument: %s" % arg)
				_print_usage()
				quit(1)
				return
		i += 1

	if not ClassDB.class_exists("PhunGDTranspiler"):
		push_error("[PhunGD] GDExtension library (PhunGDTranspiler) is not loaded. Verify addons/phungd/bin/ contains the library for your platform.")
		quit(1)
		return

	match cmd:
		"build":
			var src_dir := PhunGDConfig.source_dir(src_override)
			var out_dir := PhunGDConfig.output_dir(out_override, force_in_place)
			var api_path := PhunGDConfig.api_cache_path(stubs_override)
			var res: Dictionary = PhunGDTranspiler.transpile_directory(src_dir, out_dir, api_path)
			for err in res.get("errors", []):
				push_error("[PhunGD] " + str(err))
			var emitted: int = int(res.get("emitted", 0))
			var erased: int = int(res.get("erased", 0))
			if bool(res.get("ok", false)):
				if out_dir.is_empty():
					print("[PhunGD] Transpiled %d file(s) (%d interface/trait erased) from %s." % [emitted, erased, src_dir])
				else:
					print("[PhunGD] Transpiled %d file(s) (%d interface/trait erased): %s -> %s" % [emitted, erased, src_dir, out_dir])
				quit(0)
			else:
				push_error("[PhunGD] Build finished with %d error(s)." % res.get("errors", []).size())
				quit(1)

		"check":
			var src_dir := PhunGDConfig.source_dir(src_override)
			var api_path := PhunGDConfig.api_cache_path(stubs_override)
			var res: Dictionary = PhunGDTranspiler.check_directory(src_dir, api_path)
			for err in res.get("errors", []):
				push_error("[PhunGD] " + str(err))
			var checked: int = int(res.get("checked", 0))
			if bool(res.get("ok", false)):
				print("[PhunGD] Checked %d file(s): OK" % checked)
				quit(0)
			else:
				push_error("[PhunGD] Check failed with %d error(s)." % res.get("errors", []).size())
				quit(1)

		"gen-stubs":
			var stubs_out := PhunGDConfig.stubs_dir(stubs_override)
			var res: Dictionary = PhunGDConfig.dump_and_generate_stubs(stubs_out)
			if bool(res.get("ok", false)):
				var files: Array = res.get("files", [])
				print("[PhunGD] Generated stubs for %d Godot classes across %d file(s) -> %s" % [int(res.get("classes", 0)), files.size(), stubs_out])
				quit(0)
			else:
				push_error("[PhunGD] Stub generation failed: " + str(res.get("error", "")))
				quit(1)


func _print_usage() -> void:
	print("""PhunGD Headless Runner (via GDExtension)

Usage:
  godot --headless --path . --script res://addons/phungd/cli.gd [-- <command> [options]]

Commands:
  build                 Transpile .phun files to .gd (default)
  check                 Validate .phun files without emitting .gd files
  gen-stubs             Dump extension_api.json and generate PHP stubs + type index

Options:
  --src, --source <dir> Override `phungd/source_dir` ProjectSetting
  -o, --out <dir>       Override `phungd/output_dir` ProjectSetting
  --in-place            Emit .gd files alongside each .phun file (ignore `phungd/output_dir`)
  --stubs <dir>         Override `phungd/stubs_dir` ProjectSetting
  -h, --help            Show this help message
""")
