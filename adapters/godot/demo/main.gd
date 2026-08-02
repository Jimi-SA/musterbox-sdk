extends Control

@onready var log_output = $VBoxContainer/LogOutput
@onready var status_label = $StatusLabel

func _ready():
    MusterBox.connect("sdk_initialized", Callable(self, "_on_sdk_initialized"))
    MusterBox.connect("sdk_started", Callable(self, "_on_sdk_started"))
    MusterBox.connect("sdk_stopped", Callable(self, "_on_sdk_stopped"))
    MusterBox.connect("sdk_error", Callable(self, "_on_sdk_error"))
    MusterBox.connect("event_received", Callable(self, "_on_event_received"))
    MusterBox.connect("session_changed", Callable(self, "_on_session_changed"))
    _log("MusterBox Demo ready")

func _log(msg: String):
    var time = Time.get_ticks_msec()
    log_output.text += "[%d] %s\n" % [time, msg]

func _on_sdk_initialized():
    _log("SDK initialized")

func _on_sdk_started():
    _log("SDK started")
    _update_status()

func _on_sdk_stopped():
    _log("SDK stopped")
    _update_status()

func _on_sdk_error(code: int, message: String):
    _log("ERROR [%d]: %s" % [code, message])

func _on_event_received(event_type: String, payload: PackedByteArray, timestamp_ms: int):
    _log("Event: %s (timestamp: %d)" % [event_type, timestamp_ms])

func _on_session_changed(authenticated: bool):
    _log("Session authenticated: %s" % str(authenticated))

func _on_initialize_pressed():
    var result = MusterBox.initialize()
    _log("Initialize result: %d" % result)

func _on_start_pressed():
    var result = MusterBox.start()
    _log("Start result: %d" % result)

func _on_submit_pressed():
    var payload = "{\"test\": true}".to_utf8_buffer()
    var event_id = MusterBox.submit_event("demo.test_event", payload)
    _log("Submitted event: %s" % event_id)

func _on_shutdown_pressed():
    var result = MusterBox.shutdown()
    _log("Shutdown result: %d" % result)

func _on_status_pressed():
    _update_status()

func _on_authenticate_pressed():
    var ctx = {"player_id": "demo-player-1", "display_name": "Demo Player"}
    var result = MusterBox.authenticate("demo-game", ctx)
    _log("Authenticate result: %d" % result)

func _update_status():
    var s = MusterBox.get_status()
    status_label.text = "Status: %s | Auth: %s | Uptime: %s" % [
        str(s.get("lifecycle", "?")),
        str(s.get("session_authenticated", false)),
        str(s.get("uptime_ms", 0))
    ]
