extends Node

var _sdk: Node = null
var signal_received: bool = false

func setup():
    _sdk = MusterBoxNode.new()
    add_child(_sdk)

func test_sdk_initialized_signal():
    _sdk.connect("sdk_initialized", Callable(self, "_on_signal"))
    _sdk.initialize()

func _on_signal():
    signal_received = true

func teardown():
    remove_child(_sdk)
    _sdk.queue_free()
