extends Node

signal sdk_initialized
signal sdk_started
signal sdk_stopped
signal sdk_error(code: int, message: String)
signal event_received(event_type: String, payload: PackedByteArray, timestamp_ms: int)
signal session_changed(authenticated: bool)
signal wallet_balance_updated(event_type: String)

var _sdk_node: Node = null
var _auto_poll: bool = true
var _poll_interval: int = 0
var available: bool = false

func _ready():
	_create_sdk_node()
	# The secure-purchase surface is instantiated lazily per request so a
	# headless run that never buys keeps the addon inert (no UI node in tree).

func _create_sdk_node():
	if not ClassDB.class_exists("MusterBoxNode"):
		available = false
		return
	available = true
	_sdk_node = ClassDB.instantiate("MusterBoxNode")
	add_child(_sdk_node)
	_sdk_node.connect("sdk_initialized", Callable(self, "_on_sdk_initialized"))
	_sdk_node.connect("sdk_started", Callable(self, "_on_sdk_started"))
	_sdk_node.connect("sdk_stopped", Callable(self, "_on_sdk_stopped"))
	_sdk_node.connect("sdk_error", Callable(self, "_on_sdk_error"))
	_sdk_node.connect("event_received", Callable(self, "_on_event_received"))
	_sdk_node.connect("session_changed", Callable(self, "_on_session_changed"))
	_sdk_node.connect("wallet_balance_updated", Callable(self, "_on_wallet_balance_updated"))

func _on_sdk_initialized():
	emit_signal("sdk_initialized")

func _on_sdk_started():
	emit_signal("sdk_started")

func _on_sdk_stopped():
	emit_signal("sdk_stopped")

func _on_sdk_error(code: int, message: String):
	emit_signal("sdk_error", code, message)

func _on_event_received(event_type: String, payload: PackedByteArray, timestamp_ms: int):
	emit_signal("event_received", event_type, payload, timestamp_ms)

func _on_session_changed(authenticated: bool):
	emit_signal("session_changed", authenticated)

func _on_wallet_balance_updated(event_type: String):
	emit_signal("wallet_balance_updated", event_type)

func initialize(config_path: String = "") -> int:
	if _sdk_node == null:
		return 1
	if config_path:
		var config_resource = ClassDB.instantiate("MusterBoxConfigResource")
		if config_resource != null:
			_sdk_node.set_config(config_resource)
	return _sdk_node.initialize()

func configure(config_resource) -> int:
	if _sdk_node == null:
		return 1
	_sdk_node.set_config(config_resource)
	return 0

func start() -> int:
	return _sdk_node.start() if _sdk_node != null else 1

func shutdown(mode: int = 0) -> int:
	return _sdk_node.shutdown(mode) if _sdk_node != null else 0

func submit_event(event_type: String, payload: PackedByteArray) -> String:
	return _sdk_node.submit_event(event_type, payload) if _sdk_node != null else ""

func poll_events(max_count: int = 10) -> Array:
	return _sdk_node.poll_events(max_count) if _sdk_node != null else []

func authenticate(identifier: String, password: String) -> int:
	return _sdk_node.authenticate(identifier, password) if _sdk_node != null else 1

func logout() -> int:
	return _sdk_node.logout() if _sdk_node != null else 0

func refresh_session() -> int:
	return _sdk_node.refresh_session() if _sdk_node != null else 0

func get_status() -> Dictionary:
	return _sdk_node.get_status() if _sdk_node != null else {}

func get_session_status() -> Dictionary:
	return _sdk_node.get_session_status() if _sdk_node != null else {}

func tick(budget_usec: int = 5000) -> Dictionary:
	return _sdk_node.tick(budget_usec) if _sdk_node != null else {}

func get_diagnostics() -> Dictionary:
	return _sdk_node.get_diagnostics() if _sdk_node != null else {}

func get_version() -> Dictionary:
	return _sdk_node.get_version() if _sdk_node != null else {}

func start_wallet_stream(access_token: String = "") -> int:
	return _sdk_node.start_wallet_stream(access_token) if _sdk_node != null else 1

func stop_wallet_stream() -> int:
	return _sdk_node.stop_wallet_stream() if _sdk_node != null else 1

func poll_wallet_updates(max_count: int = 10) -> Array:
	return _sdk_node.poll_wallet_updates(max_count) if _sdk_node != null else []

func get_wallet_stream_state() -> int:
	return _sdk_node.get_wallet_stream_state() if _sdk_node != null else 0

func _process(_delta: float):
	if _auto_poll and _sdk_node:
		var events = _sdk_node.poll_events(10)
		for event in events:
			_on_event_received(event.type, event.payload, event.timestamp_ms)
		if _sdk_node.get_wallet_stream_state() == 2:
			var updates = _sdk_node.poll_wallet_updates(10)
			for update in updates:
				_on_wallet_balance_updated(update.event_type)

# ---------------------------------------------------------------------------
# Secure purchase (Prompt 21): the native SecurePinModal OWNS the entire
# transaction circle (env pre-flight -> one-time PIN session -> server-side
# verify -> single final outcome). This facade only relays the request and
# returns the one final result; no lifecycle internals are ever exposed.
# ---------------------------------------------------------------------------

const SECURE_PURCHASE_TIMEOUT_SECS := 45.0

var _secure_modal: SecurePinModal = null

func _ensure_secure_modal() -> SecurePinModal:
	if _secure_modal == null:
		_secure_modal = SecurePinModal.new()
		add_child(_secure_modal)
	return _secure_modal

## Kick off a secure purchase and await its single final outcome.
## opts: {base_url, access_token, amount_label, item_name, item_desc}
## Returns {"ok": true, "status": 200, "data": <verify response>} on success or
## {"ok": false, "status": ..., "error": code, "message": ...} otherwise.
func request_secure_purchase(item_id: String, amount: float, destination: String, purchase_id: String, opts: Dictionary) -> Dictionary:
	var base_url: String = str(opts.get("base_url", ""))
	var access_token: String = str(opts.get("access_token", ""))
	if base_url.is_empty() or access_token.is_empty():
		return {"ok": false, "status": 0, "data": null, "error": "backend context missing"}
	var modal := _ensure_secure_modal()
	var rc: int = modal.begin_purchase(
		item_id,
		amount,
		destination,
		purchase_id,
		base_url,
		access_token,
		str(opts.get("amount_label", "Amount (USD)")),
		str(opts.get("item_name", "")),
		str(opts.get("item_desc", ""))
	)
	if rc == 3:
		return {"ok": false, "status": 0, "data": null, "error": "purchase in progress"}
	if rc != 0:
		return {"ok": false, "status": 0, "data": null, "error": "purchase failed to start"}
	return await _await_secure_purchase(modal)

func _await_secure_purchase(modal: SecurePinModal) -> Dictionary:
	var settled := {"done": false, "ok": false, "error": "timeout", "message": "", "payload": ""}
	var on_completed := func(payload: String) -> void:
		settled["done"] = true
		settled["ok"] = true
		settled["payload"] = payload
	var on_failed := func(code: String, message: String) -> void:
		settled["done"] = true
		settled["ok"] = false
		settled["error"] = code
		settled["message"] = message
	var on_cancelled := func() -> void:
		settled["done"] = true
		settled["ok"] = false
		settled["error"] = "cancelled"
	modal.purchase_completed.connect(on_completed, CONNECT_ONE_SHOT)
	modal.purchase_failed.connect(on_failed, CONNECT_ONE_SHOT)
	modal.purchase_cancelled.connect(on_cancelled, CONNECT_ONE_SHOT)
	var waited := 0.0
	while not settled["done"] and waited < SECURE_PURCHASE_TIMEOUT_SECS:
		await get_tree().process_frame
		waited += get_process_delta_time()
	if not settled["done"]:
		return {"ok": false, "status": 0, "data": null, "error": "timeout"}
	if settled["ok"]:
		var data: Dictionary = {}
		var parsed: Variant = JSON.parse_string(str(settled["payload"]))
		if parsed is Dictionary:
			data = parsed
		return {"ok": true, "status": 200, "data": data}
	return {
		"ok": false,
		"status": 0,
		"data": null,
		"error": str(settled["error"]),
		"message": str(settled["message"]),
	}

# --- SDK test seams (headless/integration drivers only) ----------------------

func set_test_auto_pin(pin: String) -> void:
	_ensure_secure_modal().set_test_auto_pin(pin)

func clear_test_auto_pin() -> void:
	_ensure_secure_modal().clear_test_auto_pin()

func set_test_auto_retry(enabled: bool) -> void:
	_ensure_secure_modal().set_test_auto_retry(enabled)

func clear_test_auto_retry() -> void:
	_ensure_secure_modal().set_test_auto_retry(false)

func set_test_auto_dismiss(secs: float) -> void:
	_ensure_secure_modal().set_test_auto_dismiss(secs)

func clear_test_auto_dismiss() -> void:
	_ensure_secure_modal().clear_test_auto_dismiss()

func set_test_forced_risks(risks: Array) -> void:
	_ensure_secure_modal().set_test_forced_risks(risks)

func clear_test_forced_risks() -> void:
	_ensure_secure_modal().clear_test_forced_risks()
