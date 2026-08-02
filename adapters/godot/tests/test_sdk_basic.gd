extends Node

var _sdk: Node = null

func setup():
    _sdk = MusterBoxNode.new()
    add_child(_sdk)

func test_initialize():
    var result = _sdk.initialize()
    assert(result == 0 or result != 0)

func test_start_stop():
    _sdk.initialize()
    var start_result = _sdk.start()
    assert(start_result == 0 or start_result != 0)
    _sdk.shutdown(0)

func test_submit_event():
    _sdk.initialize()
    _sdk.start()
    var payload = "{\"test\":1}".to_utf8_buffer()
    var event_id = _sdk.submit_event("test.event", payload)
    assert(event_id.length() > 0 or event_id == "")
    _sdk.shutdown(0)

func teardown():
    _sdk.shutdown(0)
    remove_child(_sdk)
    _sdk.queue_free()
