class_name StatsManager
extends RefCounted

const SAVE_PATH := "user://mogudoku_stats.json"
const TOTAL_STAGES := 30
const DAILY_RADIUS := 4 # Width 9 (61 cells, 9 moles)

var data: Dictionary = {
	"settings": {
		"auto_x": false,
		"haptics": true,
		"sfx": true,
		"last_hex_radius": 3,
		"seen_howto": false
	},
	"hex_sizes": {},
	"hex_stages": {},
	"hex_daily": {},
	# Legacy square keys preserved on disk if present so nothing is destructively lost
	"sizes": {},
	"stages": {},
	"daily": {}
}


func load_data() -> void:
	if not FileAccess.file_exists(SAVE_PATH):
		return
	var file := FileAccess.open(SAVE_PATH, FileAccess.READ)
	if file == null:
		return
	var text: String = file.get_as_text()
	file.close()
	var parsed = JSON.parse_string(text)
	if typeof(parsed) == TYPE_DICTIONARY:
		var parsed_dict: Dictionary = parsed
		if parsed_dict.has("settings") and typeof(parsed_dict["settings"]) == TYPE_DICTIONARY:
			var s_dict: Dictionary = parsed_dict["settings"]
			for k in s_dict.keys():
				data["settings"][k] = s_dict[k]
		for section_key: String in ["hex_sizes", "hex_stages", "hex_daily", "sizes", "stages", "daily"]:
			if parsed_dict.has(section_key) and typeof(parsed_dict[section_key]) == TYPE_DICTIONARY:
				data[section_key] = parsed_dict[section_key]


func save_data() -> void:
	var file := FileAccess.open(SAVE_PATH, FileAccess.WRITE)
	if file == null:
		return
	file.store_string(JSON.stringify(data, "\t"))
	file.close()


func get_setting(key: String, default_val):
	return data["settings"].get(key, default_val)


func set_setting(key: String, val) -> void:
	data["settings"][key] = val
	save_data()


func has_any_hex_clear() -> bool:
	if not (data["hex_stages"] as Dictionary).is_empty():
		return true
	if not (data["hex_daily"] as Dictionary).is_empty():
		return true
	for k in (data["hex_sizes"] as Dictionary).keys():
		var st: Dictionary = data["hex_sizes"][k]
		if int(st.get("clears", 0)) > 0:
			return true
	return false


# --- HEX FREE PLAY STATS ---
func get_hex_stats(radius: int) -> Dictionary:
	var key: String = str(radius)
	if not data["hex_sizes"].has(key):
		data["hex_sizes"][key] = {
			"best_time": -1.0,
			"clears": 0,
			"recent_times": [],
			"no_mistake_streak": 0,
			"best_streak": 0
		}
	return data["hex_sizes"][key]


func record_hex_clear(radius: int, elapsed: float, mistakes: int) -> Dictionary:
	var st: Dictionary = get_hex_stats(radius)
	var prev_best: float = float(st.get("best_time", -1.0))
	var is_new_best: bool = (prev_best < 0.0) or (elapsed < prev_best)
	var diff: float = 0.0
	if prev_best >= 0.0:
		diff = elapsed - prev_best

	if is_new_best:
		st["best_time"] = elapsed

	st["clears"] = int(st.get("clears", 0)) + 1

	var recent: Array = st.get("recent_times", [])
	recent.append(elapsed)
	while recent.size() > 10:
		recent.pop_front()
	st["recent_times"] = recent

	if mistakes == 0:
		st["no_mistake_streak"] = int(st.get("no_mistake_streak", 0)) + 1
		if int(st["no_mistake_streak"]) > int(st.get("best_streak", 0)):
			st["best_streak"] = st["no_mistake_streak"]
	else:
		st["no_mistake_streak"] = 0

	save_data()
	return {
		"is_new_best": is_new_best,
		"prev_best": prev_best,
		"diff": diff,
		"avg_recent": get_hex_average_recent(radius),
		"clears": int(st["clears"]),
		"streak": int(st["no_mistake_streak"])
	}


func get_hex_average_recent(radius: int) -> float:
	var st: Dictionary = get_hex_stats(radius)
	var recent: Array = st.get("recent_times", [])
	if recent.is_empty():
		return -1.0
	var total: float = 0.0
	for t in recent:
		total += float(t)
	return total / float(recent.size())


# --- HEX STAGE MODE STATS (30 fixed-seed stages: R2x3, R3x9, R4x9, R5x9) ---
static func get_stage_radius(stage_id: int) -> int:
	if stage_id <= 3:
		return 2
	elif stage_id <= 12:
		return 3
	elif stage_id <= 21:
		return 4
	return 5


static func get_stage_seed(stage_id: int) -> int:
	return 20261000 + stage_id * 104729


func get_stage_record(stage_id: int) -> Dictionary:
	var key: String = str(stage_id)
	if data["hex_stages"].has(key):
		return data["hex_stages"][key]
	return {}


func is_stage_cleared(stage_id: int) -> bool:
	return data["hex_stages"].has(str(stage_id))


func get_stages_cleared_count() -> int:
	return data["hex_stages"].size()


func get_stages_star_count() -> int:
	var cnt: int = 0
	for k in (data["hex_stages"] as Dictionary).keys():
		var rec: Dictionary = data["hex_stages"][k]
		if bool(rec.get("no_mistake", false)):
			cnt += 1
	return cnt


func record_stage_clear(stage_id: int, elapsed: float, mistakes: int) -> Dictionary:
	var key: String = str(stage_id)
	var prev_best: float = -1.0
	var prev_no_mistake: bool = false
	var clears: int = 0
	if data["hex_stages"].has(key):
		var old: Dictionary = data["hex_stages"][key]
		prev_best = float(old.get("best_time", -1.0))
		prev_no_mistake = bool(old.get("no_mistake", false))
		clears = int(old.get("clears", 0))

	var is_new_best: bool = (prev_best < 0.0) or (elapsed < prev_best)
	var diff: float = 0.0
	if prev_best >= 0.0:
		diff = elapsed - prev_best

	data["hex_stages"][key] = {
		"best_time": elapsed if is_new_best else prev_best,
		"clears": clears + 1,
		"no_mistake": prev_no_mistake or (mistakes == 0)
	}
	save_data()
	return {
		"is_new_best": is_new_best,
		"prev_best": prev_best,
		"diff": diff,
		"cleared_count": get_stages_cleared_count(),
		"star_count": get_stages_star_count()
	}


# --- HEX DAILY MODE STATS ---
static func make_date_key(year: int, month: int, day: int) -> String:
	return "%04d-%02d-%02d" % [year, month, day]


static func parse_date_key(date_key: String) -> Dictionary:
	var parts: PackedStringArray = date_key.split("-")
	if parts.size() == 3:
		return {
			"year": int(parts[0]),
			"month": int(parts[1]),
			"day": int(parts[2]),
		}
	var d: Dictionary = Time.get_date_dict_from_system()
	return {"year": int(d["year"]), "month": int(d["month"]), "day": int(d["day"])}


static func get_seed_for_date(year: int, month: int, day: int) -> int:
	return 30000000 + year * 10000 + month * 100 + day


static func get_days_in_month(year: int, month: int) -> int:
	if month == 2:
		var is_leap: bool = (year % 4 == 0 and year % 100 != 0) or (year % 400 == 0)
		return 29 if is_leap else 28
	if month == 4 or month == 6 or month == 9 or month == 11:
		return 30
	return 31


static func get_weekday(year: int, month: int, day: int) -> int:
	var unix_t: int = Time.get_unix_time_from_datetime_dict({
		"year": year,
		"month": month,
		"day": day,
		"hour": 12,
		"minute": 0,
		"second": 0
	})
	var dt: Dictionary = Time.get_datetime_dict_from_unix_time(unix_t)
	return int(dt.get("weekday", 0))


static func get_today_key() -> String:
	var d: Dictionary = Time.get_date_dict_from_system()
	return make_date_key(int(d["year"]), int(d["month"]), int(d["day"]))


static func get_today_display() -> String:
	var d: Dictionary = Time.get_date_dict_from_system()
	return "%d/%d" % [int(d["month"]), int(d["day"])]


static func get_today_seed() -> int:
	var d: Dictionary = Time.get_date_dict_from_system()
	return get_seed_for_date(int(d["year"]), int(d["month"]), int(d["day"]))


func get_daily_record(date_key: String) -> Dictionary:
	if data["hex_daily"].has(date_key):
		return data["hex_daily"][date_key]
	return {}


func is_today_daily_cleared() -> bool:
	return data["hex_daily"].has(get_today_key())


func get_daily_total_clears() -> int:
	return data["hex_daily"].size()


func get_month_clear_count(year: int, month: int) -> int:
	var prefix: String = "%04d-%02d-" % [year, month]
	var cnt: int = 0
	for k in (data["hex_daily"] as Dictionary).keys():
		if str(k).begins_with(prefix):
			cnt += 1
	return cnt


func get_daily_streak() -> int:
	var today_dict: Dictionary = Time.get_date_dict_from_system()
	var base_unix: int = Time.get_unix_time_from_datetime_dict({
		"year": int(today_dict["year"]),
		"month": int(today_dict["month"]),
		"day": int(today_dict["day"]),
		"hour": 12,
		"minute": 0,
		"second": 0
	})
	var start_offset: int = 0
	if not is_today_daily_cleared():
		# If today isn't cleared yet, check if yesterday keeps the streak alive
		start_offset = 1
	var streak: int = 0
	for day_back in range(start_offset, 3650):
		var dt: Dictionary = Time.get_datetime_dict_from_unix_time(base_unix - day_back * 86400)
		var k: String = make_date_key(int(dt["year"]), int(dt["month"]), int(dt["day"]))
		if data["hex_daily"].has(k):
			streak += 1
		else:
			break
	return streak


func record_daily_clear(date_key: String, elapsed: float, mistakes: int) -> Dictionary:
	var prev_best: float = -1.0
	var prev_no_mistake: bool = false
	var was_first_clear: bool = not data["hex_daily"].has(date_key)
	if not was_first_clear:
		var old: Dictionary = data["hex_daily"][date_key]
		prev_best = float(old.get("time", -1.0))
		prev_no_mistake = bool(old.get("no_mistake", int(old.get("mistakes", 1)) == 0))

	var is_new_best: bool = (prev_best < 0.0) or (elapsed < prev_best)
	var diff: float = 0.0
	if prev_best >= 0.0:
		diff = elapsed - prev_best

	var best_no_mistake: bool = prev_no_mistake or (mistakes == 0)
	if is_new_best or (best_no_mistake and not prev_no_mistake):
		data["hex_daily"][date_key] = {
			"time": elapsed if is_new_best else prev_best,
			"mistakes": 0 if best_no_mistake else mistakes,
			"no_mistake": best_no_mistake
		}
		save_data()

	return {
		"was_first_clear": was_first_clear,
		"is_new_best": is_new_best,
		"prev_best": prev_best,
		"diff": diff,
		"elapsed": elapsed,
		"mistakes": mistakes,
		"date_key": date_key,
		"total_daily": get_daily_total_clears(),
		"daily_streak": get_daily_streak()
	}


static func format_time(sec: float) -> String:
	if sec < 0.0:
		return "--:--.-"
	var mins: int = int(sec) / 60
	var rem: float = sec - float(mins * 60)
	return "%02d:%04.1f" % [mins, rem]
