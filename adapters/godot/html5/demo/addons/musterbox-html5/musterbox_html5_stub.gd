extends Object
## Native headless stand-in for the browser MusterBoxWeb facade.
##
## Lets the HTML5 adapter's GDScript lifecycle run in native Godot without a
## browser (JavaScriptBridge does not exist outside web exports). Canned values
## only — the certified runtime is never exercised here, so this is purely an
## adapter logic smoke, not a runtime test.

var _status := {"initialized": false, "state": "uninitialized"}
var _events: Array = []
var _ticks := 0

func create(config: Dictionary) -> Dictionary:
	_status = {
		"initialized": true,
		"state": "uninitialized",
		"version": "1.0.0",
		"environment": str(config.get("environment", "sandbox")),
	}
	_events.append({"deliveryClass": "operational", "emittedAtMs": int(Time.get_unix_time_from_system()) * 1000, "event": "sdk-initialized"})
	return _status

func start() -> Dictionary:
	_status["state"] = "running"
	_status["started"] = true
	_events.append({"deliveryClass": "operational", "emittedAtMs": int(Time.get_unix_time_from_system()) * 1000, "event": "sdk-started"})
	return _status

func submitEvent(event_type: String, payload: Variant) -> Dictionary:
	return {"accepted": true, "kind": event_type, "payload": payload}

func tick() -> Dictionary:
	_ticks += 1
	_events.append({"deliveryClass": "operational", "emittedAtMs": int(Time.get_unix_time_from_system()) * 1000, "event": "event-queued"})
	return {
		"commands_processed": 1,
		"events_emitted": 1,
		"timers_executed": 0,
		"remaining_command_depth": 0,
		"remaining_event_depth": _events.size(),
		"has_more_work": true,
		"state_changed": false,
		"errors": [],
	}

func pollEvents(max_count: int) -> Array:
	var out: Array = []
	for i in range(mini(max_count, _events.size())):
		out.append(_events[i])
	_events = _events.slice(out.size())
	return out

func getStatus() -> Dictionary:
	return _status

func getDiagnostics() -> Dictionary:
	return {"sdk_version": "1.0.0", "platform": {"runtime": "stub"}}

func authenticate(identifier: String, password: String) -> Dictionary:
	return {"error": {"code": "OFFLINE", "message": "stub: no backend"}}

func refresh() -> Dictionary:
	return {"error": {"code": "OFFLINE", "message": "stub: no backend"}}

func logout() -> Dictionary:
	_status["authenticated"] = false
	_status["state"] = "uninitialized"
	return _status

func flush() -> Dictionary:
	return {}

func shutdown() -> Dictionary:
	_status = {"initialized": false, "state": "uninitialized"}
	return _status
