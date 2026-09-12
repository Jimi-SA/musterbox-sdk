extends Node
## MusterBox Godot HTML5 demo — lifecycle smoke.
##
## Drives the certified runtime through the musterbox-html5 adapter. On a web
## export it runs against the real JS SDK (window.MusterBoxWeb) and writes the
## outcome into the page (document.title = PASS/FAIL + #result). On native
## headless builds it runs against the adapter's internal stub, writes
## smoke-result.txt and exits 0/1 — this is how the adapter is validated in CI.

const ADAPTER_SCRIPT := "res://addons/musterbox-html5/musterbox_html5.gd"

var _adapter: Node = null
var _lines: Array[String] = []
var _failures := 0
var _web := OS.has_feature("web")

func _check(label: String, ok: bool, detail := "") -> void:
	if not ok:
		_failures += 1
	var text := ("PASS " if ok else "FAIL ") + label
	if detail != "":
		text += " — " + detail
	_lines.append(text)
	print(text)

func _ready() -> void:
	_adapter = Node.new()
	_adapter.set_script(load(ADAPTER_SCRIPT))
	add_child(_adapter)
	_run()

func _finish() -> void:
	if _web:
		var js: JavaScriptObject = Engine.get_singleton("JavaScriptBridge")
		js.eval("document.title = '%s'" % ("PASS" if _failures == 0 else "FAIL"), true)
		js.eval(
			"var el = document.getElementById('result'); if (el) el.textContent = %s;" %
			JSON.stringify("\n".join(_lines)),
			true)
		return
	var f := FileAccess.open("res://smoke-result.txt", FileAccess.WRITE)
	f.store_string("\n".join(_lines) + "\n")
	f.close()
	get_tree().quit(0 if _failures == 0 else 1)

var _init_done := false
var _auth_done := false
var _auth_result := {}

func _run() -> void:
	var waited := 0.0
	while not _adapter.available() and waited < 15.0:
		await get_tree().process_frame
		waited += get_process_delta_time()
	_check("adapter-available", _adapter.available())
	if not _adapter.available():
		_finish()
		return

	_adapter.sdk_initialized.connect(func() -> void: _init_done = true)
	_adapter.initialize({"gameId": "godot-html5-smoke", "environment": "local"})
	while not _init_done:
		await get_tree().process_frame
	_check("initialized", true)

	var status: Dictionary = _adapter.get_status()
	_check("initialized-state", status.get("state", "") == "uninitialized", str(status))

	var started: Dictionary = _adapter.start()
	_check("started", started.get("state", "") == "running", str(started.get("state", "")))

	var sub: Dictionary = _adapter.submit_event("godot:command", {"n": 1})
	_check("submit-event", sub.get("accepted", false) == true, str(sub))

	var tick: Dictionary = _adapter.tick()
	_check("tick", int(tick.get("commands_processed", 0)) >= 1, str(tick))

	var events: Array = _adapter.poll_events(10)
	_check("poll-events", events.size() >= 1, "events=%d" % events.size())

	var diag: Dictionary = _adapter.get_diagnostics()
	_check("diagnostics", diag.size() > 0)

	_adapter.authenticate("player@example.com", "wrong", func(json_text: String) -> void:
		var parsed: Variant = JSON.parse_string(json_text)
		_auth_result = parsed if parsed is Dictionary else {}
		_auth_done = true)
	while not _auth_done:
		await get_tree().process_frame
	_check("auth-offline-rejected", _auth_result.has("error") or _auth_result.has("code"), str(_auth_result))

	_adapter.shutdown()
	_check("shutdown", true)

	_finish()
