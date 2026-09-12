// musterbox_web.js — Defold HTML5 plugin bridge onto the certified JS SDK.
//
// Defold HTML5 builds compile native extensions to wasm and also run plain
// `.js` plugin files in the page. This plugin is a thin relay onto the
// certified SDK facade installed by the game's index.html:
//
//   window.MusterBoxWeb (from @musterbox/sdk-js + @musterbox/sdk-wasm)
//
// The native Defold extension (src/musterbox_defold.cpp) calls these functions
// through its web shim; every call marshals JSON and all business logic lives
// in the wasm runtime (ADR-085/086). This mirrors the Unity WebGL jslib and
// Cocos build-template facade exactly — no new architecture exception.
//
// Async operations (create/authenticate/refresh/logout/flush) resolve after the
// current frame; their results are queued in an outbox drained once per frame
// from the native Update hook via musterbox_web_poll_result().

var MusterBoxWebPlugin = {
    outbox: [],

    _msg: function (err) {
        return err && err.message ? err.message : String(err);
    },

    _push: function (op, err, value) {
        MusterBoxWebPlugin.outbox.push(JSON.stringify({
            op: op,
            ok: !err,
            value: err ? null : (value === undefined ? null : JSON.stringify(value)),
            error: err ? MusterBoxWebPlugin._msg(err) : null,
        }));
    },

    available: function () {
        return (typeof window.MusterBoxWeb !== 'undefined') ? 1 : 0;
    },

    // Synchronous facade call, guarded so a missing facade method or a thrown
    // JS exception surfaces as a JSON error instead of killing the page.
    _sync: function (fn) {
        try {
            var value = fn();
            if (value === undefined) {
                return JSON.stringify(null);
            }
            return JSON.stringify(value);
        } catch (err) {
            return JSON.stringify({ error: MusterBoxWebPlugin._msg(err) });
        }
    },

    create: function (configJson) {
        try {
            window.MusterBoxWeb.create(configJson).then(function (status) {
                MusterBoxWebPlugin._push('create', null, status);
            }, function (err) {
                MusterBoxWebPlugin._push('create', err, null);
            });
        } catch (err) {
            MusterBoxWebPlugin._push('create', err, null);
        }
    },

    authenticate: function (identifier, password) {
        try {
            window.MusterBoxWeb.authenticate(identifier, password).then(function (session) {
                MusterBoxWebPlugin._push('authenticate', null, session);
            }, function (err) {
                MusterBoxWebPlugin._push('authenticate', err, null);
            });
        } catch (err) {
            MusterBoxWebPlugin._push('authenticate', err, null);
        }
    },

    refresh: function () {
        try {
            window.MusterBoxWeb.refresh().then(function (status) {
                MusterBoxWebPlugin._push('refresh', null, status);
            }, function (err) {
                MusterBoxWebPlugin._push('refresh', err, null);
            });
        } catch (err) {
            MusterBoxWebPlugin._push('refresh', err, null);
        }
    },

    logout: function () {
        try {
            window.MusterBoxWeb.logout().then(function (status) {
                MusterBoxWebPlugin._push('logout', null, status);
            }, function (err) {
                MusterBoxWebPlugin._push('logout', err, null);
            });
        } catch (err) {
            MusterBoxWebPlugin._push('logout', err, null);
        }
    },

    flush: function () {
        try {
            window.MusterBoxWeb.flush().then(function () {
                MusterBoxWebPlugin._push('flush', null, null);
            }, function (err) {
                MusterBoxWebPlugin._push('flush', err, null);
            });
        } catch (err) {
            MusterBoxWebPlugin._push('flush', err, null);
        }
    },

    poll_result: function () {
        if (MusterBoxWebPlugin.outbox.length === 0) {
            return null;
        }
        return MusterBoxWebPlugin.outbox.shift();
    },

    start: function () {
        return MusterBoxWebPlugin._sync(function () { return window.MusterBoxWeb.start(); });
    },

    submit_event: function (kind, payload) {
        return MusterBoxWebPlugin._sync(function () { return window.MusterBoxWeb.submitEvent(kind, payload); });
    },

    poll_events: function (maxEvents) {
        return MusterBoxWebPlugin._sync(function () { return window.MusterBoxWeb.pollEvents(maxEvents); });
    },

    get_status: function () {
        return MusterBoxWebPlugin._sync(function () { return window.MusterBoxWeb.getStatus(); });
    },

    get_diagnostics: function () {
        return MusterBoxWebPlugin._sync(function () { return window.MusterBoxWeb.getDiagnostics(); });
    },

    shutdown: function () {
        MusterBoxWebPlugin._sync(function () { window.MusterBoxWeb.shutdown(); });
    },
};
