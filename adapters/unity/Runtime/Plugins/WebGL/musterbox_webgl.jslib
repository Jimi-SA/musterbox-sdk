// musterbox_webgl.jslib — thin Unity WebGL bridge onto the certified JS SDK.
//
// The certified SDK ships as @musterbox/sdk-js + @musterbox/sdk-wasm, loaded by
// the MusterBox WebGL index template (WebGLTemplates/MusterBox/index.html),
// which installs a single window.MusterBoxWeb facade. This jslib is a pure
// relay: every call marshals JSON across the boundary and all business logic
// lives in the wasm runtime.
//
// Async operations (create/authenticate/refresh/logout/flush) resolve after the
// current frame, so their results are queued in an outbox that the C# side
// drains from Update() via MusterBoxWeb_PollResult().
//
// Conventions:
//   * No leading underscore  -> callable from C# via [DllImport("__Internal")].
//   * Leading underscore     -> internal helper, not exposed to C#.
//   * Every synchronous call returns a malloc'd, NUL-terminated JSON string the
//     caller must free with MusterBoxWeb_Free(). The value is either the raw
//     runtime JSON or {"ok":false,"error":"..."} on failure.

mergeInto(LibraryManager.library, {
  // ---- internal helpers ---------------------------------------------------

  _MusterBoxWeb_State: { outbox: [] },

  _MusterBoxWeb_Utf8ToString: function (ptr, len) {
    var bytes = new Uint8Array(len);
    for (var i = 0; i < len; ++i) bytes[i] = HEAPU8[ptr + i];
    return new TextDecoder('utf-8').decode(bytes);
  },

  _MusterBoxWeb_ReturnJson: function (json) {
    var bytes = lengthBytesUTF8(json) + 1;
    var ptr = _malloc(bytes);
    stringToUTF8(json, ptr, bytes);
    return ptr;
  },

  _MusterBoxWeb_Msg: function (err) {
    return err && err.message ? err.message : String(err);
  },

  _MusterBoxWeb_Code: function (err) {
    return err && err.code !== undefined ? String(err.code) : null;
  },

  _MusterBoxWeb_ErrorJson: function (err) {
    return '{"ok":false,"code":' + JSON.stringify(_MusterBoxWeb_Code(err))
         + ',"error":' + JSON.stringify(_MusterBoxWeb_Msg(err)) + '}';
  },

  _MusterBoxWeb_PushResult: function (op, err, value) {
    _MusterBoxWeb_State.outbox.push(JSON.stringify({
      op: op,
      ok: !err,
      value: err ? null : JSON.stringify(value),
      code: _MusterBoxWeb_Code(err),
      error: err ? _MusterBoxWeb_Msg(err) : null,
    }));
  },

  // ---- availability -------------------------------------------------------

  MusterBoxWeb_Available: function () {
    return typeof window.MusterBoxWeb !== 'undefined' ? 1 : 0;
  },

  // ---- async operations (results drained via PollResult) ------------------

  MusterBoxWeb_Create: function (configPtr, configLen) {
    var config = _MusterBoxWeb_Utf8ToString(configPtr, configLen);
    window.MusterBoxWeb.create(config).then(function (status) {
      _MusterBoxWeb_PushResult('create', null, status);
    }, function (err) {
      _MusterBoxWeb_PushResult('create', err, null);
    });
  },

  MusterBoxWeb_Authenticate: function (idPtr, idLen, pwPtr, pwLen) {
    var identifier = _MusterBoxWeb_Utf8ToString(idPtr, idLen);
    var password = _MusterBoxWeb_Utf8ToString(pwPtr, pwLen);
    window.MusterBoxWeb.authenticate(identifier, password).then(function (session) {
      _MusterBoxWeb_PushResult('authenticate', null, session);
    }, function (err) {
      _MusterBoxWeb_PushResult('authenticate', err, null);
    });
  },

  MusterBoxWeb_Refresh: function () {
    window.MusterBoxWeb.refresh().then(function (status) {
      _MusterBoxWeb_PushResult('refresh', null, status);
    }, function (err) {
      _MusterBoxWeb_PushResult('refresh', err, null);
    });
  },

  MusterBoxWeb_Logout: function () {
    window.MusterBoxWeb.logout().then(function (status) {
      _MusterBoxWeb_PushResult('logout', null, status);
    }, function (err) {
      _MusterBoxWeb_PushResult('logout', err, null);
    });
  },

  MusterBoxWeb_Flush: function () {
    window.MusterBoxWeb.flush().then(function () {
      _MusterBoxWeb_PushResult('flush', null, null);
    }, function (err) {
      _MusterBoxWeb_PushResult('flush', err, null);
    });
  },

  MusterBoxWeb_PollResult: function () {
    if (_MusterBoxWeb_State.outbox.length === 0) return 0;
    return _MusterBoxWeb_ReturnJson(_MusterBoxWeb_State.outbox.shift());
  },

  // ---- synchronous operations (raw JSON returned directly) ----------------

  MusterBoxWeb_Start: function () {
    try { return _MusterBoxWeb_ReturnJson(JSON.stringify(window.MusterBoxWeb.start())); }
    catch (err) { return _MusterBoxWeb_ReturnJson(_MusterBoxWeb_ErrorJson(err)); }
  },

  MusterBoxWeb_SubmitEvent: function (kindPtr, kindLen, payloadPtr, payloadLen) {
    try {
      var kind = _MusterBoxWeb_Utf8ToString(kindPtr, kindLen);
      var payload = _MusterBoxWeb_Utf8ToString(payloadPtr, payloadLen);
      return _MusterBoxWeb_ReturnJson(JSON.stringify(window.MusterBoxWeb.submitEvent(kind, payload)));
    } catch (err) { return _MusterBoxWeb_ReturnJson(_MusterBoxWeb_ErrorJson(err)); }
  },

  MusterBoxWeb_Tick: function () {
    try { return _MusterBoxWeb_ReturnJson(JSON.stringify(window.MusterBoxWeb.tick())); }
    catch (err) { return _MusterBoxWeb_ReturnJson(_MusterBoxWeb_ErrorJson(err)); }
  },

  MusterBoxWeb_PollEvents: function (maxEvents) {
    try { return _MusterBoxWeb_ReturnJson(JSON.stringify(window.MusterBoxWeb.pollEvents(maxEvents))); }
    catch (err) { return _MusterBoxWeb_ReturnJson(_MusterBoxWeb_ErrorJson(err)); }
  },

  MusterBoxWeb_GetStatus: function () {
    try { return _MusterBoxWeb_ReturnJson(JSON.stringify(window.MusterBoxWeb.getStatus())); }
    catch (err) { return _MusterBoxWeb_ReturnJson(_MusterBoxWeb_ErrorJson(err)); }
  },

  MusterBoxWeb_GetDiagnostics: function () {
    try { return _MusterBoxWeb_ReturnJson(JSON.stringify(window.MusterBoxWeb.getDiagnostics())); }
    catch (err) { return _MusterBoxWeb_ReturnJson(_MusterBoxWeb_ErrorJson(err)); }
  },

  MusterBoxWeb_SetTitle: function (titlePtr, titleLen) {
    try { document.title = _MusterBoxWeb_Utf8ToString(titlePtr, titleLen); } catch (err) {}
  },

  MusterBoxWeb_Shutdown: function () {
    try { window.MusterBoxWeb.shutdown(); } catch (err) {}
  },

  MusterBoxWeb_Free: function (ptr) {
    if (ptr) _free(ptr);
  },
});
