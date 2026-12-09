@tool
extends RefCounted

const SETTING_SOURCE_DIR := "phungd/source_dir"
const SETTING_OUTPUT_DIR := "phungd/output_dir"
const SETTING_STUBS_DIR := "phungd/stubs_dir"

const DEFAULT_SOURCE_DIR := "res://"
const DEFAULT_OUTPUT_DIR := ""
const DEFAULT_STUBS_DIR := "res://stubs"


static func ensure_project_settings() -> void:
	_register_dir_setting(SETTING_SOURCE_DIR, DEFAULT_SOURCE_DIR)
	_register_dir_setting(SETTING_OUTPUT_DIR, DEFAULT_OUTPUT_DIR)
	_register_dir_setting(SETTING_STUBS_DIR, DEFAULT_STUBS_DIR)


static func _register_dir_setting(key: String, default_value: String) -> void:
	if not ProjectSettings.has_setting(key):
		ProjectSettings.set_setting(key, default_value)
	ProjectSettings.set_initial_value(key, default_value)
	ProjectSettings.add_property_info({
		"name": key,
		"type": TYPE_STRING,
		"hint": PROPERTY_HINT_DIR,
		"hint_string": "",
	})


static func project_root() -> String:
	return ProjectSettings.globalize_path("res://")


static func resolve_dir(raw_path: String, allow_empty: bool = false) -> String:
	var trimmed := raw_path.strip_edges()
	if trimmed.is_empty():
		return "" if allow_empty else project_root()
	if trimmed.begins_with("res://") or trimmed.begins_with("user://"):
		return ProjectSettings.globalize_path(trimmed)
	if trimmed.is_absolute_path():
		return trimmed
	return project_root().path_join(trimmed).simplify_path()


static func raw_source_dir(override_path: String = "") -> String:
	if not override_path.strip_edges().is_empty():
		return override_path.strip_edges()
	return str(ProjectSettings.get_setting(SETTING_SOURCE_DIR, DEFAULT_SOURCE_DIR)).strip_edges()


static func raw_output_dir(override_path: String = "", force_in_place: bool = false) -> String:
	if force_in_place:
		return ""
	if not override_path.strip_edges().is_empty():
		return override_path.strip_edges()
	return str(ProjectSettings.get_setting(SETTING_OUTPUT_DIR, DEFAULT_OUTPUT_DIR)).strip_edges()


static func raw_stubs_dir(override_path: String = "") -> String:
	if not override_path.strip_edges().is_empty():
		return override_path.strip_edges()
	return str(ProjectSettings.get_setting(SETTING_STUBS_DIR, DEFAULT_STUBS_DIR)).strip_edges()


static func source_dir(override_path: String = "") -> String:
	return resolve_dir(raw_source_dir(override_path), false)


static func output_dir(override_path: String = "", force_in_place: bool = false) -> String:
	return resolve_dir(raw_output_dir(override_path, force_in_place), true)


static func stubs_dir(override_path: String = "") -> String:
	return resolve_dir(raw_stubs_dir(override_path), false)


static func api_cache_path(stubs_override: String = "") -> String:
	var p := stubs_dir(stubs_override).path_join("godot_api_types.json")
	if FileAccess.file_exists(p):
		return p
	return ""


static func dump_and_generate_stubs(stubs_out: String) -> Dictionary:
	var godot_exe := OS.get_executable_path()
	var output: Array = []
	var exit_code := OS.execute(godot_exe, ["--headless", "--dump-extension-api"], output, true)
	var dump_path := project_root().path_join("extension_api.json")
	if not FileAccess.file_exists(dump_path):
		dump_path = "extension_api.json"
	if exit_code != 0 or not FileAccess.file_exists(dump_path):
		return {
			"ok": false,
			"classes": 0,
			"files": [],
			"error": "Failed to dump extension_api.json (exit=%d). You can also run `phungd gen-stubs --from-godot` via CLI." % exit_code,
		}

	var api_out := stubs_out.path_join("godot_api_types.json")
	var res: Dictionary = PhunGDTranspiler.generate_stubs(dump_path, stubs_out, api_out)
	if dump_path.is_absolute_path():
		DirAccess.remove_absolute(dump_path)
	else:
		var cwd := DirAccess.open(".")
		if cwd != null:
			cwd.remove(dump_path)
	return res
