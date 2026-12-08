@tool
extends EditorPlugin

const MENU_REBUILD := "PhunGD: Rebuild All (.phun -> .gd)"
const MENU_CHECK := "PhunGD: Check All (.phun)"
const MENU_GEN_STUBS := "PhunGD: Generate Godot Stubs"
const POLL_INTERVAL_SEC := 0.8

var _timer: Timer = null
var _file_mtimes: Dictionary = {}


func _enter_tree() -> void:
	add_tool_menu_item(MENU_REBUILD, _on_rebuild_all)
	add_tool_menu_item(MENU_CHECK, _on_check_all)
	add_tool_menu_item(MENU_GEN_STUBS, _on_generate_stubs)

	_file_mtimes = _scan_phun_mtimes(_project_root())

	_timer = Timer.new()
	_timer.wait_time = POLL_INTERVAL_SEC
	_timer.autostart = true
	_timer.timeout.connect(_on_poll_timeout)
	add_child(_timer)

	print("[PhunGD] Editor plugin enabled.")


func _exit_tree() -> void:
	remove_tool_menu_item(MENU_REBUILD)
	remove_tool_menu_item(MENU_CHECK)
	remove_tool_menu_item(MENU_GEN_STUBS)
	if _timer != null:
		_timer.queue_free()
		_timer = null


func _project_root() -> String:
	return ProjectSettings.globalize_path("res://")


func _api_cache_path() -> String:
	var p := ProjectSettings.globalize_path("res://stubs/godot_api_types.json")
	if FileAccess.file_exists(p):
		return p
	return ""


func _on_poll_timeout() -> void:
	var root := _project_root()
	var current := _scan_phun_mtimes(root)
	var changed := false

	if current.size() != _file_mtimes.size():
		changed = true
	else:
		for path in current.keys():
			if not _file_mtimes.has(path) or _file_mtimes[path] != current[path]:
				changed = true
				break

	if changed:
		_file_mtimes = current
		_on_rebuild_all()


func _on_rebuild_all() -> void:
	if not ClassDB.class_exists("PhunGDTranspiler"):
		push_error("[PhunGD] GDExtension library (PhunGDTranspiler) is not loaded.")
		return

	var res: Dictionary = PhunGDTranspiler.transpile_directory(
		_project_root(),
		"",
		_api_cache_path()
	)
	var errors: Array = res.get("errors", [])
	for err in errors:
		push_error("[PhunGD] " + str(err))

	var emitted: int = int(res.get("emitted", 0))
	var erased: int = int(res.get("erased", 0))
	if bool(res.get("ok", false)):
		print("[PhunGD] Transpiled %d file(s) (%d interface/trait erased)." % [emitted, erased])
	else:
		push_error("[PhunGD] Build finished with %d error(s)." % errors.size())

	var fs := EditorInterface.get_resource_filesystem()
	if fs != null:
		fs.scan()


func _on_check_all() -> void:
	if not ClassDB.class_exists("PhunGDTranspiler"):
		push_error("[PhunGD] GDExtension library (PhunGDTranspiler) is not loaded.")
		return

	var res: Dictionary = PhunGDTranspiler.check_directory(_project_root(), _api_cache_path())
	var errors: Array = res.get("errors", [])
	for err in errors:
		push_error("[PhunGD] " + str(err))

	var checked: int = int(res.get("checked", 0))
	if bool(res.get("ok", false)):
		print("[PhunGD] Checked %d file(s): OK" % checked)
	else:
		push_error("[PhunGD] Check failed with %d error(s)." % errors.size())


func _on_generate_stubs() -> void:
	if not ClassDB.class_exists("PhunGDTranspiler"):
		push_error("[PhunGD] GDExtension library (PhunGDTranspiler) is not loaded.")
		return

	var tmp_dir := OS.get_user_data_dir().path_join("phungd_extapi_tmp")
	DirAccess.make_dir_recursive_absolute(tmp_dir)
	var godot_exe := OS.get_executable_path()
	var output: Array = []
	# Dump extension_api.json using the running Godot editor binary
	var exit_code := OS.execute(godot_exe, ["--headless", "--dump-extension-api"], output, true)
	# Godot writes extension_api.json in CWD; check both CWD and project root
	var dump_path := _project_root().path_join("extension_api.json")
	if not FileAccess.file_exists(dump_path):
		dump_path = "extension_api.json"
	if exit_code != 0 or not FileAccess.file_exists(dump_path):
		push_error("[PhunGD] Failed to dump extension_api.json (exit=%d). You can also run `phungd gen-stubs --from-godot` via CLI." % exit_code)
		return

	var stubs_out := ProjectSettings.globalize_path("res://stubs")
	var api_out := ProjectSettings.globalize_path("res://stubs/godot_api_types.json")
	var res: Dictionary = PhunGDTranspiler.generate_stubs(dump_path, stubs_out, api_out)
	DirAccess.remove_absolute(dump_path)

	if bool(res.get("ok", false)):
		var files: Array = res.get("files", [])
		print("[PhunGD] Generated stubs for %d Godot classes across %d file(s) -> res://stubs/" % [int(res.get("classes", 0)), files.size()])
	else:
		push_error("[PhunGD] Stub generation failed: " + str(res.get("error", "")))


func _scan_phun_mtimes(dir_path: String) -> Dictionary:
	var result: Dictionary = {}
	_scan_dir_recursive(dir_path, result)
	return result


func _scan_dir_recursive(dir_path: String, out: Dictionary) -> void:
	var dir := DirAccess.open(dir_path)
	if dir == null:
		return
	dir.list_dir_begin()
	var entry := dir.get_next()
	while entry != "":
		if not entry.begins_with(".") and entry != "addons":
			var full := dir_path.path_join(entry)
			if dir.current_is_dir():
				_scan_dir_recursive(full, out)
			elif entry.ends_with(".phun"):
				out[full] = FileAccess.get_modified_time(full)
		entry = dir.get_next()
	dir.list_dir_end()
