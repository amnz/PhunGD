class_name DamageCalculator
extends RefCounted

const MAX_DAMAGE: float = 9999.0

@export
var default_element: DamageElement.Type = DamageElement.Physical


func get_element_label(elem: DamageElement.Type) -> String:
	match elem:
		DamageElement.Physical:
			return "物理"
		DamageElement.Fire:
			return "炎"
		DamageElement.Ice:
			return "氷"
		DamageElement.Lightning:
			return "雷"
		DamageElement.Poison:
			return "毒"
		_:
			return "不明"


func get_crit_multiplier(elem: DamageElement.Type) -> float:
	match elem:
		DamageElement.Lightning, DamageElement.Ice:
			return 1.75
		DamageElement.Poison:
			return 1.0
		_:
			return 1.5


func get_bonus_flat(elem: DamageElement.Type) -> float:
	match elem:
		DamageElement.Fire:
			return 15.0
		DamageElement.Lightning:
			return 10.0
		DamageElement.Poison:
			return 5.0
		_:
			return 0.0


func apply_element_mod(
	dmg: float,
	elem: DamageElement.Type,
	weakness: DamageElement.Type,
	resist: DamageElement.Type,
) -> float:
	if elem == weakness:
		return dmg * 1.5
	elif elem == resist:
		return dmg * 0.5
	else:
		return dmg


static func clamp_damage(dmg: float, min_val: float, max_val: float) -> float:
	if dmg < min_val:
		return min_val
	if dmg > max_val:
		return max_val
	return dmg


func calculate_hit(
	base_damage: float,
	elem: DamageElement.Type,
	weakness: DamageElement.Type,
	resist: DamageElement.Type,
	defense: float,
	is_crit: bool,
) -> float:
	var dmg: float = apply_element_mod(base_damage, elem, weakness, resist)
	if is_crit:
		dmg *= get_crit_multiplier(elem)
	dmg = maxf(0.0, dmg - defense * 0.5)
	return clamp_damage(dmg, 1.0, MAX_DAMAGE)


func batch_apply_buff(raw_damages: Array, elem: DamageElement.Type, buff_rate: float) -> Array:
	var bonus: float = get_bonus_flat(elem)
	var result: Array = []
	for dmg in raw_damages:
		result.append(float(dmg) * buff_rate + bonus)
	return result


func make_combo_scorer(base_bonus: float) -> Callable:
	return func(dmg: float, hits: int) -> float:
		return dmg * (1.0 + float(hits) * 0.1) + base_bonus
