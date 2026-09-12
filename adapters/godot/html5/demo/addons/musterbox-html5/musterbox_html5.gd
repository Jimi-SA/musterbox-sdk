extends Node
## MusterBox HTML5 thin adapter.
##
## Drives the certified JS SDK (@musterbox/sdk-js + @musterbox/sdk-wasm) from a
## Godot 4 HTML5 export through the JavaScriptBridge singleton. No business
## logic lives here — every call is relayed to the JS SDK, which is the single
## certified runtime.
##
## The exported web shell (see export/web_custom.html) preloads the SDK and
## exposes a window.MusterBoxWeb facade. Because JavaScriptBridge.eval() only
## converts JS strings (and numbers) into GDScript values — booleans and objects
## come back as opaque/null — the facade returns JSON strings for synchronous
## calls and the adapter JSON-parses them. Promise-returning calls
## (create/authenticate/refresh/logout/flush) are polled via a JS slot.
##
## On non-web builds (JavaScriptBridge absent) an internal MusterBoxHtml5Stub
## substitutes canned values so the same lifecycle can be exercised headless in
## native Godot (`godot --headless --path <demo>`).

signal sdk_initialized
signal sdk_started
signal sdk_stopped
signal sdk_error(code: String, message: String)
signal status_updated(status: Dictionary)

const DEFAULT_CONFIG := {"environment": "sandbox"}
const STUB_SCRIPT: GDScript = preload("res://addons/musterbox-html5/musterbox_html5_stub.gd")

var _bridge: Object = null
var _cb_seq := 0
var _pending := {}

func _ready() -> void:
	if OS.has_feature("web"):
		_bridge = Engine.get_singleton("JavaScriptBridge")
	else:
		_bridge = STUB_SCRIPT.new()

func _is_stub() -> bool:
	return _bridge != null and _bridge.get_script() == STUB_SCRIPT

## True when the certified runtime is reachable (web) or stubbed (native).
func available() -> bool:
	if _bridge == null:
		return false
	if _is_stub():
		return true
	var v: Variant = _bridge.eval(
		"String(typeof window !== 'undefined' && typeof window.MusterBoxWeb !== 'undefined')", true)
	return v is String and (v as String) == "true"

# --- JS bridge helpers -----------------------------------------------------

func _slot(slot: String) -> String:
	return "window.__mb_%s" % slot

func _args_to_js(args: Array) -> String:
	var parts: Array[String] = []
	for arg in args:
		if arg is String:
			parts.append(JSON.stringify(arg))
		elif arg is Dictionary or arg is Array:
			parts.append(JSON.stringify(arg))
		elif arg is bool:
			parts.append("true" if arg else "false")
		else:
			parts.append(str(arg))
	return ", ".join(parts)

func _call(method: String, args: Array) -> Variant:
	if _is_stub():
		return _bridge.callv(method, args)
	var expr := "MusterBoxWeb.%s(%s)" % [method, _args_to_js(args)]
	var result: Variant = _bridge.eval(expr, true)
	if result is String:
		var parsed: Variant = JSON.parse_string(result)
		return parsed if parsed != null else result
	return result

func _enqueue_async(method: String, args: Array, callback: Callable) -> void:
	if _is_stub():
		var result: Variant = _bridge.callv(method, args)
		callback.call_deferred(JSON.stringify(result))
		return
	var slot := "async_%d" % _cb_seq
	_cb_seq += 1
	_pending[slot] = callback
	var s := _slot(slot)
	var expr := "MusterBoxWeb.%s(%s)" % [method, _args_to_js(args)]
	var template := (
		"%s = {done:false, value:null}; "
		+ "%s.then(function(v){ %s.value = JSON.stringify(v); %s.done = true; })"
		+ ".catch(function(e){ %s.value = JSON.stringify({code: (e && e.code) || 'UNKNOWN', message: (e && e.message) || String(e)}); %s.done = true; });"
	)
	_bridge.eval(template % [s, expr, s, s, s, s], true)

func _poll_pending() -> void:
	if _bridge == null or _is_stub():
		return
	for slot in _pending.keys():
		var s := _slot(slot)
		var done: Variant = _bridge.eval("String(%s.done === true)" % s, true)
		if done is String and (done as String) == "true":
			var value: Variant = _bridge.eval("%s.value" % s, true)
			_bridge.eval("delete %s;" % s, true)
			var cb: Callable = _pending.get(slot, Callable())
			_pending.erase(slot)
			if cb.is_valid():
				cb.call(str(value))

func _process(_delta: float) -> void:
	_poll_pending()

# --- lifecycle -------------------------------------------------------------

## Async: create + initialize the certified runtime. Emits sdk_initialized or
## sdk_error when the JS promise settles. Failure carries the certified runtime's
## real error code ({code, message} rejection shape) — e.g. "initialization-failed"
## — instead of a synthetic constant.
func initialize(config: Dictionary = {}) -> bool:
	if _bridge == null:
		return false
	var merged := DEFAULT_CONFIG.duplicate(true)
	for key in config:
		merged[key] = config[key]
	_enqueue_async("create", [merged], func(json_text: String) -> void:
		var parsed: Variant = JSON.parse_string(json_text)
		if parsed is Dictionary and not (parsed as Dictionary).has("code"):
			emit_signal("sdk_initialized")
			emit_signal("status_updated", parsed)
		elif parsed is Dictionary:
			var failure := parsed as Dictionary
			emit_signal("sdk_error",
				str(failure.get("code", "UNKNOWN")),
				str(failure.get("message", str(json_text))))
		else:
			emit_signal("sdk_error", "INIT_FAILED", str(json_text)))
	return true

func start() -> Dictionary:
	var status: Variant = _call("start", [])
	if status is Dictionary:
		emit_signal("sdk_started")
		emit_signal("status_updated", status)
		return status
	return {}

func submit_event(event_type: String, payload: Variant = {}) -> Dictionary:
	var result: Variant = _call("submitEvent", [event_type, payload])
	return result if result is Dictionary else {}

func tick() -> Dictionary:
	var result: Variant = _call("tick", [])
	return result if result is Dictionary else {}

func poll_events(max_count: int = 10) -> Array:
	var result: Variant = _call("pollEvents", [max_count])
	return result if result is Array else []

func get_status() -> Dictionary:
	var result: Variant = _call("getStatus", [])
	return result if result is Dictionary else {}

func get_diagnostics() -> Dictionary:
	var result: Variant = _call("getDiagnostics", [])
	return result if result is Dictionary else {}

## Async: authenticate. callback receives a JSON string (session on success,
## {code, message} on failure).
func authenticate(identifier: String, password: String, callback: Callable) -> void:
	_enqueue_async("authenticate", [identifier, password], callback)

## Async: rotate credentials. callback receives a JSON string.
func refresh(callback: Callable) -> void:
	_enqueue_async("refresh", [], callback)

## Async: log out. callback receives a JSON string.
func logout(callback: Callable) -> void:
	_enqueue_async("logout", [], callback)

## Async: drain pending JS executor work (test helper). callback on completion.
func flush(callback: Callable) -> void:
	_enqueue_async("flush", [], callback)

func shutdown() -> void:
	_call("shutdown", [])
	emit_signal("sdk_stopped")
