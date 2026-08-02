//! Native secure payment modal (official MusterBox SDK surface).
//!
//! The SDK OWNS the entire transaction lifecycle. The host game never sees the
//! PIN, the state machine, or any wallet transaction detail — it only calls
//! `begin_purchase` (via `MusterBoxNode.secure_purchase`) and receives ONE
//! final outcome signal (`purchase_completed` / `purchase_failed` /
//! `purchase_cancelled`). Nothing about the circle is exposed to the game.
//!
//! Lifecycle (mirrors the wallet `PaymentAuthorizationModal` in the MusterBox
//! mobile app):
//!
//!   Review (transaction confirmation) -> PIN entry (4-digit pad)
//!     -> Processing (modal STAYS ACTIVE, no buttons, cannot cancel)
//!     -> Result: Success (✓, Done) | Failed (✕, Try Again / Close)
//!     -> Dismissed  ->  final outcome signal
//!
//! The modal is never removed while a payment is in flight: after the PIN is
//! submitted it transitions to `Processing` and only leaves the tree once the
//! SDK has resolved the backend outcome (`show_result`) and the player
//! dismisses the result (or the success auto-close timer fires).
//!
//! The PIN is captured entirely inside native code and only leaves this class
//! as an opaque `submitted` value; it never crosses into game script. The
//! buffer auto-clears on focus loss and the pad rate-limits wrong attempts
//! (3 tries, then a timed lockout).
//!
//! Backend work runs on worker threads (`reqwest::blocking`); results are
//! marshalled back to the Godot main thread through mpsc channels drained in
//! `process`. Worker threads never touch Godot objects.

use std::sync::mpsc::{self, Receiver};

use gdext::builtin::{Color, Corner, GString, Side, Vector2};
use gdext::classes::box_container::AlignmentMode;
use gdext::classes::control::{FocusMode, LayoutPreset, MouseFilter};
use gdext::classes::notify::NodeNotification;
use gdext::classes::text_server::AutowrapMode;
use gdext::classes::{
    Button, CanvasLayer, CenterContainer, ColorRect, Control, GridContainer, HBoxContainer,
    ICanvasLayer, InputEvent, InputEventKey, InputEventMouseButton, Label, MarginContainer, Node,
    PanelContainer, StyleBoxFlat, VBoxContainer,
};
use gdext::global::{HorizontalAlignment, Key, MouseButton};
use gdext::prelude::*;

use musterbox_sdk::SDK_VERSION;

/// The wallet PIN is a fixed 4-digit code (matching the mobile wallet).
const PIN_MAX: usize = 4;
const MAX_ATTEMPTS: i32 = 3;
const LOCKOUT_SECS: f64 = 30.0;
/// Success result auto-dismiss, mirroring the mobile `RESULT_AUTO_CLOSE_SECONDS`.
const RESULT_AUTO_CLOSE_SECS: f64 = 4.0;
/// Headless test seam: how long a retryable failure waits before the SDK
/// auto-taps "Try Again" when `test_auto_retry` is armed.
const TEST_AUTO_RETRY_DELAY_SECS: f64 = 0.3;
const MODAL_LAYER: i32 = 100;

/// Modal lifecycle steps.
const STEP_REVIEW: i32 = 0;
const STEP_PIN: i32 = 1;
const STEP_PROCESSING: i32 = 2;
const STEP_RESULT: i32 = 3;

const SPINNER_FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const SPINNER_FRAME_SECS: f64 = 0.09;

/// (action value, button label). `clear`/`back` are handled specially.
const PAD_KEYS: [(&str, &str); 12] = [
    ("1", "1"),
    ("2", "2"),
    ("3", "3"),
    ("4", "4"),
    ("5", "5"),
    ("6", "6"),
    ("7", "7"),
    ("8", "8"),
    ("9", "9"),
    ("clear", "C"),
    ("0", "0"),
    ("back", "DEL"),
];

const C_SCRIM: Color = Color::from_rgba8(0x0F, 0x11, 0x14, 0x7D);
const C_CARD_BG: Color = Color::from_rgba8(0xFF, 0xFF, 0xFF, 0xFF);
const C_CARD_BORDER: Color = Color::from_rgba8(0xE5, 0xE7, 0xEB, 0xFF);
const C_HANDLE_BG: Color = Color::from_rgba8(0xD1, 0xD5, 0xDB, 0xFF);
const C_INK_HI: Color = Color::from_rgba8(0x11, 0x18, 0x27, 0xFF);
const C_INK_MID: Color = Color::from_rgba8(0x6B, 0x72, 0x80, 0xFF);
const C_INK_FAINT: Color = Color::from_rgba8(0x9C, 0xA3, 0xAF, 0xFF);
const C_DIVIDER: Color = Color::from_rgba8(0xF3, 0xF4, 0xF6, 0xFF);
const C_ACCENT: Color = Color::from_rgba8(0x2D, 0x0A, 0x66, 0xFF);
const C_ACCENT_PRESSED: Color = Color::from_rgba8(0x1F, 0x07, 0x4C, 0xFF);
const C_ACCENT_DISABLED: Color = Color::from_rgba8(0x2D, 0x0A, 0x66, 0x3D);
const C_DANGER: Color = Color::from_rgba8(0xDC, 0x26, 0x26, 0xFF);
const C_SUCCESS: Color = Color::from_rgba8(0x22, 0xC5, 0x5E, 0xFF);
const C_KEY_BG: Color = Color::from_rgba8(0xF3, 0xF4, 0xF6, 0xFF);
const C_KEY_BG_PRESSED: Color = Color::from_rgba8(0xE5, 0xE7, 0xEB, 0xFF);
const C_SHADOW: Color = Color::from_rgba(0.0, 0.0, 0.0, 0.18);

fn dots_text(filled: usize) -> String {
    let mut text = String::with_capacity(PIN_MAX * 2 - 1);
    for i in 0..PIN_MAX {
        if i > 0 {
            text.push(' ');
        }
        text.push(if i < filled { '●' } else { '○' });
    }
    text
}

/// Everything the SDK needs to drive one secure purchase. Lives only in the
/// native extension; the game never sees any of it.
#[derive(Clone)]
struct PurchaseContext {
    item_id: String,
    amount: f64,
    destination: String,
    purchase_id: String,
    base_url: String,
    access_token: String,
    amount_label: String,
    amount_str: String,
    item_name: String,
    item_desc: String,
    session_id: String,
    session_token: String,
    test_forced_risks: Vec<String>,
}

enum MintOutcome {
    Ready {
        session_id: String,
        session_token: String,
    },
    Blocked {
        level: String,
        risks: Vec<String>,
    },
    Failed {
        status: i32,
        message: String,
    },
}

enum VerifyOutcome {
    Ok {
        status: i32,
        payload: String,
    },
    WrongPin {
        locked: bool,
    },
    Failed {
        status: i32,
        code: String,
        message: String,
    },
}

enum PendingOutcome {
    Completed { payload: String },
    Failed { code: String, message: String },
}

/// Minimal internal HTTP POST. Worker-thread only; never touches Godot.
fn post_json(
    base_url: &str,
    path: &str,
    token: &str,
    body: &serde_json::Value,
    extra_headers: &[(&str, &str)],
) -> Result<(i32, String), String> {
    let client = reqwest::blocking::Client::builder()
        .build()
        .map_err(|e| e.to_string())?;
    let url = format!("{}{}", base_url.trim_end_matches('/'), path);
    let mut request = client.post(url).json(body);
    if !token.is_empty() {
        request = request.bearer_auth(token);
    }
    for (key, value) in extra_headers {
        request = request.header(*key, *value);
    }
    let response = request.send().map_err(|e| e.to_string())?;
    let status = response.status().as_u16() as i32;
    let text = response.text().unwrap_or_default();
    Ok((status, text))
}

/// Worker-thread pre-flight + one-time backend PIN session mint.
fn run_mint(ctx: &PurchaseContext) -> MintOutcome {
    let env = musterbox_ffi::security::check_environment_integrity();

    let mut detected: Vec<String> = Vec::new();
    for risk in &env.risks {
        if risk.detected || ctx.test_forced_risks.iter().any(|name| name == risk.name) {
            detected.push(risk.name.to_string());
        }
    }

    if !detected.is_empty() {
        let has_critical = detected
            .iter()
            .any(|name| name == "DEVICE_ROOTED" || name == "DEBUGGER_ATTACHED");
        let level = if has_critical { "COMPROMISED" } else { "WARN" };
        let body = serde_json::json!({
            "event_type": "ENV_COMPROMISED",
            "details": {
                "item_id": ctx.item_id,
                "amount": ctx.amount,
                "purchase_id": ctx.purchase_id,
                "risks": detected,
                "level": level,
            },
        });
        let _ = post_json(
            &ctx.base_url,
            "/security/events",
            &ctx.access_token,
            &body,
            &[],
        );
        return MintOutcome::Blocked {
            level: level.to_string(),
            risks: detected,
        };
    }

    let env_payload = serde_json::json!({
        "risks": detected,
        "level": env.level,
        "platform": musterbox_ffi::security::platform(),
        "sdkVersion": SDK_VERSION,
        "details": { "device": "godot" },
        "item_id": ctx.item_id,
        "amount": ctx.amount,
    });
    let body = serde_json::json!({ "env_integrity_payload": env_payload });

    match post_json(
        &ctx.base_url,
        "/security/pin-session",
        &ctx.access_token,
        &body,
        &[],
    ) {
        Ok((status, text)) if (200..300).contains(&status) => {
            let parsed: serde_json::Value =
                serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
            let sid = parsed
                .get("sessionId")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let stok = parsed
                .get("sessionToken")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if sid.is_empty() || stok.is_empty() {
                MintOutcome::Failed {
                    status,
                    message: "pin-session response missing sessionId/sessionToken".into(),
                }
            } else {
                MintOutcome::Ready {
                    session_id: sid,
                    session_token: stok,
                }
            }
        }
        Ok((status, text)) => MintOutcome::Failed {
            status,
            message: text,
        },
        Err(e) => MintOutcome::Failed {
            status: 0,
            message: e,
        },
    }
}

/// Worker-thread server-side PIN verification for one submitted PIN.
fn run_verify(
    ctx: &PurchaseContext,
    session_id: &str,
    session_token: &str,
    pin: &str,
) -> VerifyOutcome {
    let body = serde_json::json!({
        "pin": pin,
        "amount": ctx.amount.to_string(),
        "destinationAddress": ctx.destination,
        "idempotencyKey": ctx.purchase_id,
    });
    let path = format!("/security/pin-session/{session_id}/verify");
    let headers = [("x-secure-session", session_token)];
    match post_json(&ctx.base_url, &path, &ctx.access_token, &body, &headers) {
        Ok((status, text)) if (200..300).contains(&status) => {
            let parsed: serde_json::Value =
                serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
            let valid = parsed
                .get("valid")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            if valid {
                VerifyOutcome::Ok {
                    status,
                    payload: text,
                }
            } else {
                let locked = parsed
                    .get("locked")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                VerifyOutcome::WrongPin { locked }
            }
        }
        Ok((status, text)) => {
            let parsed: serde_json::Value =
                serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
            // The API wraps errors as {"error": {"code", "message", "status"}},
            // but Nest's plain BadRequest shape uses top-level "message".
            let error = parsed.get("error");
            let message = error
                .and_then(|e| e.get("message"))
                .and_then(|v| v.as_str())
                .or_else(|| parsed.get("message").and_then(|v| v.as_str()))
                .unwrap_or("")
                .to_string();
            let code = error
                .and_then(|e| e.get("code"))
                .and_then(|v| v.as_str())
                .or_else(|| parsed.get("code").and_then(|v| v.as_str()))
                .or_else(|| parsed.get("message").and_then(|v| v.as_str()))
                .or_else(|| {
                    error
                        .and_then(|e| e.get("message"))
                        .and_then(|v| v.as_str())
                })
                .unwrap_or("")
                .to_string();
            let code = if code.is_empty() {
                format!("VERIFY_FAILED_{status}")
            } else {
                code
            };
            VerifyOutcome::Failed {
                status,
                code,
                message,
            }
        }
        Err(e) => VerifyOutcome::Failed {
            status: 0,
            code: "VERIFY_TRANSPORT".into(),
            message: e,
        },
    }
}

#[derive(GodotClass)]
#[class(base=CanvasLayer)]
pub struct SecurePinModal {
    base: Base<CanvasLayer>,
    open: bool,
    locked: bool,
    attempts: i32,
    pin: String,
    built: bool,
    step: i32,
    result_success: bool,
    result_allow_retry: bool,
    result_message: String,
    error_shown: bool,
    lock_shown: bool,
    spinner_elapsed: f64,
    spinner_frame: usize,
    purchase: Option<PurchaseContext>,
    mint_rx: Option<Receiver<MintOutcome>>,
    verify_rx: Option<Receiver<VerifyOutcome>>,
    pending_outcome: Option<PendingOutcome>,
    test_auto_pin: String,
    test_auto_retry: bool,
    test_auto_dismiss_secs: f64,
    test_forced_risks: Vec<String>,
    dots_label: Option<Gd<Label>>,
    error_label: Option<Gd<Label>>,
    lock_label: Option<Gd<Label>>,
    pad: Option<Gd<GridContainer>>,
    confirm_btn: Option<Gd<Button>>,
    back_btn: Option<Gd<Button>>,
    review_section: Option<Gd<VBoxContainer>>,
    pin_section: Option<Gd<VBoxContainer>>,
    processing_section: Option<Gd<VBoxContainer>>,
    result_section: Option<Gd<VBoxContainer>>,
    spinner_lbl: Option<Gd<Label>>,
    amount_caption_lbl: Option<Gd<Label>>,
    amount_value_lbl: Option<Gd<Label>>,
    item_name_lbl: Option<Gd<Label>>,
    item_desc_lbl: Option<Gd<Label>>,
    pin_subtitle_lbl: Option<Gd<Label>>,
    result_icon_lbl: Option<Gd<Label>>,
    result_title_lbl: Option<Gd<Label>>,
    result_msg_lbl: Option<Gd<Label>>,
    result_retry_btn: Option<Gd<Button>>,
    result_done_btn: Option<Gd<Button>>,
}

#[godot_api]
impl SecurePinModal {
    /// The 4-digit PIN captured on the native pad. Emitted when the player
    /// confirms; the modal then transitions to `Processing` and stays open.
    #[signal]
    pub fn submitted(pin: GString);

    #[signal]
    pub fn cancelled();

    #[signal]
    pub fn locked();

    /// Emitted when the player dismisses the result screen (Done / Close /
    /// success auto-close / test-seam dismiss). The host may then tear the
    /// purchase down.
    #[signal]
    pub fn result_dismissed();

    /// Emitted when the player taps "Try Again" on a failed result screen.
    /// The modal returns to the PIN step and stays open.
    #[signal]
    pub fn retry_requested();

    /// FINAL outcome of a secure purchase, delivered only after the modal has
    /// run the whole circle and been dismissed. The payload is the backend
    /// verify response JSON on success. The game never inspects the lifecycle.
    #[signal]
    pub fn purchase_completed(payload: GString);

    #[signal]
    pub fn purchase_failed(code: GString, message: GString);

    #[signal]
    pub fn purchase_cancelled();

    /// Start a secure purchase. The SDK owns the whole sequence from here:
    /// env pre-flight -> one-time PIN session mint -> Review/PIN/Processing/
    /// Result lifecycle -> one final `purchase_*` signal. Returns 0 on
    /// success (the flow continues asynchronously), 2 when the backend
    /// context is missing, 3 when a purchase is already in flight.
    #[func]
    pub fn begin_purchase(
        &mut self,
        item_id: GString,
        amount: f64,
        destination: GString,
        purchase_id: GString,
        base_url: GString,
        access_token: GString,
        amount_label: GString,
        item_name: GString,
        item_desc: GString,
    ) -> i32 {
        if self.purchase.is_some() {
            return 3;
        }
        if access_token.to_string().is_empty() || base_url.to_string().is_empty() {
            return 2;
        }
        let ctx = PurchaseContext {
            item_id: item_id.to_string(),
            amount,
            destination: destination.to_string(),
            purchase_id: purchase_id.to_string(),
            base_url: base_url.to_string(),
            access_token: access_token.to_string(),
            amount_label: amount_label.to_string(),
            amount_str: format!("${amount:.2}"),
            item_name: item_name.to_string(),
            item_desc: item_desc.to_string(),
            session_id: String::new(),
            session_token: String::new(),
            test_forced_risks: self.test_forced_risks.clone(),
        };
        let (tx, rx) = mpsc::channel();
        self.mint_rx = Some(rx);
        let thread_ctx = ctx.clone();
        std::thread::spawn(move || {
            let outcome = run_mint(&thread_ctx);
            let _ = tx.send(outcome);
        });
        self.purchase = Some(ctx);
        0
    }

    /// Show the sheet on the confirmation (review) step: the player sees the
    /// amount + item details before authorizing. When `preserve_error` is set
    /// (re-prompt after a wrong PIN) the sheet opens directly on the PIN step.
    #[func]
    pub fn open_modal(
        &mut self,
        amount_label: GString,
        amount: GString,
        item_name: GString,
        item_desc: GString,
        preserve_error: bool,
    ) {
        self.build_ui();
        self.open = true;
        self.pin.clear();
        self.step = if preserve_error {
            STEP_PIN
        } else {
            STEP_REVIEW
        };
        self.result_success = false;
        self.result_allow_retry = false;
        self.result_message = String::new();
        self.error_shown = false;
        self.lock_shown = false;
        self.spinner_elapsed = 0.0;
        self.spinner_frame = 0;

        if let Some(amount_caption) = self.amount_caption_lbl.as_mut() {
            amount_caption.set_text(&amount_label);
        }
        if let Some(amount_value) = self.amount_value_lbl.as_mut() {
            amount_value.set_text(&amount);
        }
        if let Some(item_name_lbl) = self.item_name_lbl.as_mut() {
            item_name_lbl.set_text(&item_name);
        }
        if let Some(item_desc_lbl) = self.item_desc_lbl.as_mut() {
            item_desc_lbl.set_text(&item_desc);
            item_desc_lbl.set_visible(!item_desc.is_empty());
        }
        if let Some(pin_subtitle) = self.pin_subtitle_lbl.as_mut() {
            pin_subtitle.set_text(&format!("Enter your wallet PIN to authorize {amount}"));
        }
        self.refresh();
        self.base_mut().set_visible(true);
    }

    /// Hide the modal without emitting any signal.
    #[func]
    pub fn close_modal(&mut self) {
        self.open = false;
        self.pin.clear();
        self.step = STEP_REVIEW;
        self.refresh();
        self.base_mut().set_visible(false);
    }

    /// Record one failed verification attempt. Transitions from Processing back
    /// to the PIN step with an inline error; locks the pad after `MAX_ATTEMPTS`.
    #[func]
    pub fn fail_attempt(&mut self) {
        if !self.open || self.locked {
            return;
        }
        self.attempts += 1;
        self.step = STEP_PIN;
        self.error_shown = true;
        self.lock_shown = false;
        if self.attempts >= MAX_ATTEMPTS {
            self.lock();
            return;
        }
        let remaining = MAX_ATTEMPTS - self.attempts;
        if let Some(error) = self.error_label.as_mut() {
            error.set_text(&format!("Incorrect PIN — {remaining} attempt(s) left"));
        }
        self.pin.clear();
        self.refresh();
    }

    /// Re-arm the pad after a lockout. Also called automatically by the
    /// built-in `LOCKOUT_SECS` timer.
    #[func]
    pub fn reset_attempts(&mut self) {
        self.locked = false;
        self.attempts = 0;
        self.error_shown = false;
        self.lock_shown = false;
        self.step = STEP_PIN;
        self.pin.clear();
        self.refresh();
    }

    /// Test seam: type a full PIN and confirm it without pressing the pad.
    /// Mirrors a real confirm: Review/Pin -> Processing (modal stays open).
    #[func]
    pub fn enter_pin(&mut self, pin: GString) {
        let value: String = pin.to_string().chars().take(PIN_MAX).collect();
        self.step = STEP_PIN;
        self.pin = value;
        self.refresh();
        self.do_submit();
    }

    /// Transition Processing -> Result. On success the result auto-dismisses
    /// after `RESULT_AUTO_CLOSE_SECS`; on failure a "Try Again" button is shown
    /// only when `allow_retry`. The modal stays open until dismissed.
    #[func]
    pub fn show_result(&mut self, success: bool, message: GString, allow_retry: bool) {
        if !self.open {
            return;
        }
        self.step = STEP_RESULT;
        self.result_success = success;
        self.result_message = message.to_string();
        self.result_allow_retry = allow_retry;
        self.error_shown = false;
        self.lock_shown = false;
        self.refresh();
        if success {
            let secs = if self.test_auto_dismiss_secs > 0.0 {
                self.test_auto_dismiss_secs
            } else {
                RESULT_AUTO_CLOSE_SECS
            };
            self.schedule_after(secs, "dismiss_result");
        } else if self.test_auto_retry && allow_retry {
            // Headless driver: auto-tap "Try Again" so the retry loop can be
            // exercised against the real backend without a human tap.
            self.schedule_after(TEST_AUTO_RETRY_DELAY_SECS, "retry_from_result");
        } else if self.test_auto_dismiss_secs > 0.0 {
            self.schedule_after(self.test_auto_dismiss_secs, "dismiss_result");
        }
    }

    /// Dismiss from the Result step. Emits `result_dismissed` and the final
    /// purchase outcome. Idempotent.
    #[func]
    pub fn dismiss_result(&mut self) {
        if !self.open || self.step != STEP_RESULT {
            return;
        }
        self.open = false;
        self.step = STEP_REVIEW;
        self.pin.clear();
        self.refresh();
        self.base_mut().set_visible(false);
        self.signals().result_dismissed().emit();
        match self.pending_outcome.take() {
            Some(PendingOutcome::Completed { payload }) => {
                self.purchase = None;
                self.signals()
                    .purchase_completed()
                    .emit(&GString::from(&payload));
            }
            Some(PendingOutcome::Failed { code, message }) => {
                self.purchase = None;
                self.signals()
                    .purchase_failed()
                    .emit(&GString::from(&code), &GString::from(&message));
            }
            None => {}
        }
    }

    /// "Try Again": from a failed Result back to the PIN step. Stays open and
    /// emits `retry_requested`.
    #[func]
    pub fn retry_from_result(&mut self) {
        if !self.open || self.step != STEP_RESULT || !self.result_allow_retry {
            return;
        }
        self.step = STEP_PIN;
        self.pin.clear();
        self.error_shown = false;
        self.lock_shown = false;
        self.refresh();
        self.signals().retry_requested().emit();
        if !self.test_auto_pin.is_empty() {
            self.enter_pin(GString::from(&self.test_auto_pin));
        }
    }

    #[func]
    pub fn get_pin_length(&self) -> i32 {
        self.pin.chars().count() as i32
    }

    #[func]
    pub fn is_open(&self) -> bool {
        self.open
    }

    #[func]
    pub fn is_locked(&self) -> bool {
        self.locked
    }

    #[func]
    pub fn get_step(&self) -> i32 {
        self.step
    }

    #[func]
    pub fn is_processing(&self) -> bool {
        self.open && self.step == STEP_PROCESSING
    }

    #[func]
    pub fn is_result(&self) -> bool {
        self.open && self.step == STEP_RESULT
    }

    // --- SDK test seams (headless/integration drivers only) -------------------

    #[func]
    pub fn set_test_auto_pin(&mut self, pin: GString) {
        self.test_auto_pin = pin.to_string();
    }

    #[func]
    pub fn clear_test_auto_pin(&mut self) {
        self.test_auto_pin.clear();
    }

    #[func]
    pub fn set_test_auto_retry(&mut self, enabled: bool) {
        self.test_auto_retry = enabled;
    }

    #[func]
    pub fn set_test_auto_dismiss(&mut self, secs: f64) {
        self.test_auto_dismiss_secs = secs;
    }

    #[func]
    pub fn clear_test_auto_dismiss(&mut self) {
        self.test_auto_dismiss_secs = 0.0;
    }

    #[func]
    pub fn set_test_forced_risks(&mut self, risks: Array<GString>) {
        self.test_forced_risks = risks.iter_shared().map(|name| name.to_string()).collect();
    }

    #[func]
    pub fn clear_test_forced_risks(&mut self) {
        self.test_forced_risks.clear();
    }

    // --- UI callbacks ----------------------------------------------------------

    #[func]
    fn _on_digit(&mut self, digit: GString) {
        self.handle_digit(&digit.to_string());
    }

    #[func]
    fn _on_scrim_clicked(&mut self, event: Gd<InputEvent>) {
        if let Ok(mouse) = event.try_cast::<InputEventMouseButton>() {
            if mouse.is_pressed() && mouse.get_button_index() == MouseButton::LEFT {
                self.do_cancel();
            }
        }
    }

    #[func]
    fn _do_proceed(&mut self) {
        if !self.open || self.locked || self.step != STEP_REVIEW {
            return;
        }
        self.step = STEP_PIN;
        self.pin.clear();
        self.refresh();
    }

    #[func]
    fn _do_back(&mut self) {
        if !self.open || self.locked || self.step != STEP_PIN {
            return;
        }
        self.step = STEP_REVIEW;
        self.pin.clear();
        self.refresh();
    }

    #[func]
    fn _do_submit(&mut self) {
        self.do_submit();
    }

    #[func]
    fn _do_cancel(&mut self) {
        self.do_cancel();
    }

    #[func]
    fn _do_result_done(&mut self) {
        self.dismiss_result();
    }

    #[func]
    fn _do_result_retry(&mut self) {
        self.retry_from_result();
    }
}

impl SecurePinModal {
    fn build_ui(&mut self) {
        if self.built {
            return;
        }
        self.built = true;

        let mut scrim = ColorRect::new_alloc();
        scrim.set_anchors_preset(LayoutPreset::FULL_RECT);
        scrim.set_color(C_SCRIM);
        scrim.set_mouse_filter(MouseFilter::STOP);
        scrim.connect(
            "gui_input",
            &Callable::from_object_method(&self.to_gd(), "_on_scrim_clicked"),
        );

        // Bottom sheet host: full-rect VBox hugging the bottom edge.
        let mut host = VBoxContainer::new_alloc();
        host.set_anchors_preset(LayoutPreset::FULL_RECT);
        host.set_alignment(AlignmentMode::END);
        host.set_mouse_filter(MouseFilter::IGNORE);

        let mut sheet_margin = MarginContainer::new_alloc();
        sheet_margin.add_theme_constant_override("margin_left", 16);
        sheet_margin.add_theme_constant_override("margin_right", 16);
        sheet_margin.set_mouse_filter(MouseFilter::IGNORE);

        let mut center = CenterContainer::new_alloc();
        center.set_mouse_filter(MouseFilter::IGNORE);

        let mut panel = PanelContainer::new_alloc();
        panel.set_custom_minimum_size(Vector2::new(380.0, 0.0));
        let mut card = StyleBoxFlat::new_gd();
        card.set_bg_color(C_CARD_BG);
        card.set_border_color(C_CARD_BORDER);
        card.set_border_width(Side::TOP, 1);
        card.set_border_width(Side::LEFT, 1);
        card.set_border_width(Side::RIGHT, 1);
        card.set_corner_radius(Corner::TOP_LEFT, 28);
        card.set_corner_radius(Corner::TOP_RIGHT, 28);
        card.set_corner_radius(Corner::BOTTOM_LEFT, 0);
        card.set_corner_radius(Corner::BOTTOM_RIGHT, 0);
        card.set_shadow_color(C_SHADOW);
        card.set_shadow_size(28);
        card.set_shadow_offset(Vector2::new(0.0, -6.0));
        panel.add_theme_stylebox_override("panel", &card);

        let mut inner = MarginContainer::new_alloc();
        inner.add_theme_constant_override("margin_left", 24);
        inner.add_theme_constant_override("margin_top", 10);
        inner.add_theme_constant_override("margin_right", 24);
        inner.add_theme_constant_override("margin_bottom", 24);

        let mut root = VBoxContainer::new_alloc();
        root.add_theme_constant_override("separation", 12);

        // --- drag handle ---
        let mut handle_row = HBoxContainer::new_alloc();
        handle_row.set_alignment(AlignmentMode::CENTER);
        let mut handle = PanelContainer::new_alloc();
        handle.set_custom_minimum_size(Vector2::new(48.0, 4.0));
        let mut handle_box = StyleBoxFlat::new_gd();
        handle_box.set_bg_color(C_HANDLE_BG);
        handle_box.set_corner_radius_all(2);
        handle.add_theme_stylebox_override("panel", &handle_box);
        handle_row.add_child(&handle.upcast::<Node>());
        root.add_child(&handle_row.upcast::<Node>());

        // --- STEP REVIEW: what the player is about to buy ---
        let mut review = VBoxContainer::new_alloc();
        review.add_theme_constant_override("separation", 10);

        let mut review_title = Label::new_alloc();
        review_title.set_text("Secure Payment");
        review_title.add_theme_font_size_override("font_size", 22);
        review_title.add_theme_color_override("font_color", C_INK_HI);
        review_title.set_horizontal_alignment(HorizontalAlignment::CENTER);

        let mut review_subtitle = Label::new_alloc();
        review_subtitle.set_text("Review the payment details before authorizing from your wallet.");
        review_subtitle.add_theme_font_size_override("font_size", 13);
        review_subtitle.add_theme_color_override("font_color", C_INK_MID);
        review_subtitle.set_horizontal_alignment(HorizontalAlignment::CENTER);
        review_subtitle.set_autowrap_mode(AutowrapMode::WORD_SMART);

        let mut amount_block = VBoxContainer::new_alloc();
        amount_block.add_theme_constant_override("separation", 2);
        let mut amount_label = Label::new_alloc();
        amount_label.set_text("Amount");
        amount_label.add_theme_font_size_override("font_size", 12);
        amount_label.add_theme_color_override("font_color", C_INK_FAINT);
        amount_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        let mut amount_value = Label::new_alloc();
        amount_value.add_theme_font_size_override("font_size", 34);
        amount_value.add_theme_color_override("font_color", C_INK_HI);
        amount_value.set_horizontal_alignment(HorizontalAlignment::CENTER);
        amount_block.add_child(&amount_label.clone().upcast::<Node>());
        amount_block.add_child(&amount_value.clone().upcast::<Node>());

        let mut divider = ColorRect::new_alloc();
        divider.set_color(C_DIVIDER);
        divider.set_custom_minimum_size(Vector2::new(0.0, 1.0));

        let mut details = VBoxContainer::new_alloc();
        details.add_theme_constant_override("separation", 2);
        let mut details_title = Label::new_alloc();
        details_title.set_text("Item");
        details_title.add_theme_font_size_override("font_size", 12);
        details_title.add_theme_color_override("font_color", C_INK_FAINT);
        let mut item_name = Label::new_alloc();
        item_name.add_theme_font_size_override("font_size", 16);
        item_name.add_theme_color_override("font_color", C_INK_HI);
        item_name.set_autowrap_mode(AutowrapMode::WORD_SMART);
        let mut item_desc = Label::new_alloc();
        item_desc.add_theme_font_size_override("font_size", 13);
        item_desc.add_theme_color_override("font_color", C_INK_MID);
        item_desc.set_autowrap_mode(AutowrapMode::WORD_SMART);
        item_desc.set_visible(false);
        details.add_child(&details_title.upcast::<Node>());
        details.add_child(&item_name.clone().upcast::<Node>());
        details.add_child(&item_desc.clone().upcast::<Node>());

        let mut review_actions = HBoxContainer::new_alloc();
        review_actions.add_theme_constant_override("separation", 12);
        review_actions.set_alignment(AlignmentMode::CENTER);

        let mut proceed = Button::new_alloc();
        proceed.set_text("Proceed");
        proceed.set_custom_minimum_size(Vector2::new(200.0, 50.0));
        proceed.connect(
            "pressed",
            &Callable::from_object_method(&self.to_gd(), "_do_proceed"),
        );
        style_primary_button(&mut proceed);

        let mut review_cancel = Button::new_alloc();
        review_cancel.set_text("Cancel");
        review_cancel.set_custom_minimum_size(Vector2::new(110.0, 50.0));
        review_cancel.connect(
            "pressed",
            &Callable::from_object_method(&self.to_gd(), "_do_cancel"),
        );
        style_ghost_button(&mut review_cancel);

        review_actions.add_child(&review_cancel.upcast::<Node>());
        review_actions.add_child(&proceed.upcast::<Node>());

        review.add_child(&review_title.upcast::<Node>());
        review.add_child(&review_subtitle.upcast::<Node>());
        review.add_child(&amount_block.upcast::<Node>());
        review.add_child(&divider.upcast::<Node>());
        review.add_child(&details.upcast::<Node>());
        review.add_child(&review_actions.upcast::<Node>());

        // --- STEP PIN: 4-digit pad on the OS-level custom keypad ---
        let mut pin = VBoxContainer::new_alloc();
        pin.add_theme_constant_override("separation", 10);

        let mut pin_header = HBoxContainer::new_alloc();
        pin_header.add_theme_constant_override("separation", 8);

        let mut back = Button::new_alloc();
        back.set_text("<");
        back.set_custom_minimum_size(Vector2::new(40.0, 40.0));
        back.connect(
            "pressed",
            &Callable::from_object_method(&self.to_gd(), "_do_back"),
        );
        style_icon_button(&mut back);

        let mut pin_title = Label::new_alloc();
        pin_title.set_text("Enter PIN");
        pin_title.add_theme_font_size_override("font_size", 20);
        pin_title.add_theme_color_override("font_color", C_INK_HI);
        pin_title.set_horizontal_alignment(HorizontalAlignment::CENTER);

        let mut header_filler = Control::new_alloc();
        header_filler.set_custom_minimum_size(Vector2::new(40.0, 40.0));

        pin_header.add_child(&back.clone().upcast::<Node>());
        pin_header.add_child(&pin_title.upcast::<Node>());
        pin_header.add_child(&header_filler.upcast::<Node>());

        let mut pin_subtitle = Label::new_alloc();
        pin_subtitle.add_theme_font_size_override("font_size", 13);
        pin_subtitle.add_theme_color_override("font_color", C_INK_MID);
        pin_subtitle.set_horizontal_alignment(HorizontalAlignment::CENTER);
        pin_subtitle.set_autowrap_mode(AutowrapMode::WORD_SMART);

        let mut dots = Label::new_alloc();
        dots.add_theme_font_size_override("font_size", 30);
        dots.add_theme_color_override("font_color", C_INK_HI);
        dots.set_horizontal_alignment(HorizontalAlignment::CENTER);
        dots.set_text(&dots_text(0));

        let mut error = Label::new_alloc();
        error.add_theme_font_size_override("font_size", 13);
        error.add_theme_color_override("font_color", C_DANGER);
        error.set_horizontal_alignment(HorizontalAlignment::CENTER);
        error.set_visible(false);

        let mut lock = Label::new_alloc();
        lock.add_theme_font_size_override("font_size", 13);
        lock.add_theme_color_override("font_color", C_DANGER);
        lock.set_horizontal_alignment(HorizontalAlignment::CENTER);
        lock.set_text("Too many attempts — payment locked. Try again in 30 seconds.");
        lock.set_autowrap_mode(AutowrapMode::WORD_SMART);
        lock.set_visible(false);

        let mut pad = GridContainer::new_alloc();
        pad.set_columns(3);
        pad.add_theme_constant_override("h_separation", 10);
        pad.add_theme_constant_override("v_separation", 10);

        for (value, label) in PAD_KEYS {
            let mut button = Button::new_alloc();
            button.set_text(label);
            button.set_custom_minimum_size(Vector2::new(104.0, 52.0));
            let bound = GString::from(value);
            let mut args = Array::<Variant>::new();
            args.push(&bound);
            let mut callable = Callable::from_object_method(&self.to_gd(), "_on_digit");
            callable = callable.bindv(&args);
            button.connect("pressed", &callable);
            style_key_button(&mut button);
            pad.add_child(&button.upcast::<Node>());
        }

        let mut pin_actions = HBoxContainer::new_alloc();
        pin_actions.add_theme_constant_override("separation", 12);
        pin_actions.set_alignment(AlignmentMode::CENTER);

        let mut pin_cancel = Button::new_alloc();
        pin_cancel.set_text("Cancel");
        pin_cancel.set_custom_minimum_size(Vector2::new(110.0, 50.0));
        pin_cancel.connect(
            "pressed",
            &Callable::from_object_method(&self.to_gd(), "_do_cancel"),
        );
        style_ghost_button(&mut pin_cancel);

        let mut confirm = Button::new_alloc();
        confirm.set_text("Confirm Payment");
        confirm.set_custom_minimum_size(Vector2::new(200.0, 50.0));
        confirm.set_disabled(true);
        confirm.connect(
            "pressed",
            &Callable::from_object_method(&self.to_gd(), "_do_submit"),
        );
        style_primary_button(&mut confirm);

        pin_actions.add_child(&pin_cancel.upcast::<Node>());
        pin_actions.add_child(&confirm.clone().upcast::<Node>());

        pin.add_child(&pin_header.upcast::<Node>());
        pin.add_child(&pin_subtitle.clone().upcast::<Node>());
        pin.add_child(&dots.clone().upcast::<Node>());
        pin.add_child(&error.clone().upcast::<Node>());
        pin.add_child(&lock.clone().upcast::<Node>());
        pin.add_child(&pad.clone().upcast::<Node>());
        pin.add_child(&pin_actions.upcast::<Node>());

        // --- STEP PROCESSING: modal stays active, no buttons, cannot cancel ---
        let mut proc = VBoxContainer::new_alloc();
        proc.add_theme_constant_override("separation", 12);

        let mut spinner = Label::new_alloc();
        spinner.add_theme_font_size_override("font_size", 40);
        spinner.add_theme_color_override("font_color", C_ACCENT);
        spinner.set_horizontal_alignment(HorizontalAlignment::CENTER);
        spinner.set_text(SPINNER_FRAMES[0]);

        let mut proc_title = Label::new_alloc();
        proc_title.set_text("Processing...");
        proc_title.add_theme_font_size_override("font_size", 20);
        proc_title.add_theme_color_override("font_color", C_INK_HI);
        proc_title.set_horizontal_alignment(HorizontalAlignment::CENTER);

        let mut proc_subtitle = Label::new_alloc();
        proc_subtitle.set_text("Please wait while we verify your transaction");
        proc_subtitle.add_theme_font_size_override("font_size", 13);
        proc_subtitle.add_theme_color_override("font_color", C_INK_MID);
        proc_subtitle.set_horizontal_alignment(HorizontalAlignment::CENTER);
        proc_subtitle.set_autowrap_mode(AutowrapMode::WORD_SMART);

        proc.add_child(&spinner.clone().upcast::<Node>());
        proc.add_child(&proc_title.upcast::<Node>());
        proc.add_child(&proc_subtitle.upcast::<Node>());

        // --- STEP RESULT: success (Done) / failed (Try Again or Close) ---
        let mut res = VBoxContainer::new_alloc();
        res.add_theme_constant_override("separation", 10);

        let mut result_icon = Label::new_alloc();
        result_icon.add_theme_font_size_override("font_size", 48);
        result_icon.set_horizontal_alignment(HorizontalAlignment::CENTER);

        let mut result_title = Label::new_alloc();
        result_title.add_theme_font_size_override("font_size", 20);
        result_title.add_theme_color_override("font_color", C_INK_HI);
        result_title.set_horizontal_alignment(HorizontalAlignment::CENTER);

        let mut result_msg = Label::new_alloc();
        result_msg.add_theme_font_size_override("font_size", 13);
        result_msg.add_theme_color_override("font_color", C_INK_MID);
        result_msg.set_horizontal_alignment(HorizontalAlignment::CENTER);
        result_msg.set_autowrap_mode(AutowrapMode::WORD_SMART);

        let mut result_actions = HBoxContainer::new_alloc();
        result_actions.add_theme_constant_override("separation", 12);
        result_actions.set_alignment(AlignmentMode::CENTER);

        let mut result_retry = Button::new_alloc();
        result_retry.set_text("Try Again");
        result_retry.set_custom_minimum_size(Vector2::new(130.0, 50.0));
        result_retry.connect(
            "pressed",
            &Callable::from_object_method(&self.to_gd(), "_do_result_retry"),
        );
        style_ghost_button(&mut result_retry);

        let mut result_done = Button::new_alloc();
        result_done.set_text("Done");
        result_done.set_custom_minimum_size(Vector2::new(170.0, 50.0));
        result_done.connect(
            "pressed",
            &Callable::from_object_method(&self.to_gd(), "_do_result_done"),
        );
        style_primary_button(&mut result_done);

        result_actions.add_child(&result_retry.clone().upcast::<Node>());
        result_actions.add_child(&result_done.clone().upcast::<Node>());

        res.add_child(&result_icon.clone().upcast::<Node>());
        res.add_child(&result_title.clone().upcast::<Node>());
        res.add_child(&result_msg.clone().upcast::<Node>());
        res.add_child(&result_actions.upcast::<Node>());

        self.dots_label = Some(dots.clone());
        self.error_label = Some(error.clone());
        self.lock_label = Some(lock.clone());
        self.pad = Some(pad.clone());
        self.confirm_btn = Some(confirm.clone());
        self.back_btn = Some(back.clone());
        self.review_section = Some(review.clone());
        self.pin_section = Some(pin.clone());
        self.processing_section = Some(proc.clone());
        self.result_section = Some(res.clone());
        self.spinner_lbl = Some(spinner.clone());
        self.amount_caption_lbl = Some(amount_label.clone());
        self.amount_value_lbl = Some(amount_value.clone());
        self.item_name_lbl = Some(item_name.clone());
        self.item_desc_lbl = Some(item_desc.clone());
        self.pin_subtitle_lbl = Some(pin_subtitle.clone());
        self.result_icon_lbl = Some(result_icon.clone());
        self.result_title_lbl = Some(result_title.clone());
        self.result_msg_lbl = Some(result_msg.clone());
        self.result_retry_btn = Some(result_retry.clone());
        self.result_done_btn = Some(result_done.clone());

        root.add_child(&review.clone().upcast::<Node>());
        root.add_child(&pin.clone().upcast::<Node>());
        root.add_child(&proc.clone().upcast::<Node>());
        root.add_child(&res.clone().upcast::<Node>());

        inner.add_child(&root.upcast::<Node>());
        panel.add_child(&inner.upcast::<Node>());
        center.add_child(&panel.upcast::<Node>());
        sheet_margin.add_child(&center.upcast::<Node>());
        host.add_child(&sheet_margin.upcast::<Node>());

        self.base_mut().add_child(&scrim.upcast::<Node>());
        self.base_mut().add_child(&host.upcast::<Node>());
        self.base_mut().set_layer(MODAL_LAYER);
        self.base_mut().set_visible(false);
    }

    fn refresh(&mut self) {
        if let Some(dots) = self.dots_label.as_mut() {
            dots.set_text(&dots_text(self.pin.chars().count()));
        }
        if let Some(confirm) = self.confirm_btn.as_mut() {
            confirm.set_disabled(
                self.locked || self.step != STEP_PIN || self.pin.chars().count() < PIN_MAX,
            );
        }
        if let Some(review) = self.review_section.as_mut() {
            review.set_visible(self.step == STEP_REVIEW);
        }
        if let Some(pin_section) = self.pin_section.as_mut() {
            pin_section.set_visible(self.step == STEP_PIN);
        }
        if let Some(proc) = self.processing_section.as_mut() {
            proc.set_visible(self.step == STEP_PROCESSING);
        }
        if let Some(res) = self.result_section.as_mut() {
            res.set_visible(self.step == STEP_RESULT);
        }
        if let Some(back) = self.back_btn.as_mut() {
            back.set_visible(self.step == STEP_PIN && !self.locked);
        }
        if let Some(error) = self.error_label.as_mut() {
            error.set_visible(self.error_shown && self.step == STEP_PIN);
        }
        if let Some(lock) = self.lock_label.as_mut() {
            lock.set_visible(self.lock_shown && self.step == STEP_PIN);
        }
        if self.step == STEP_RESULT {
            if let Some(icon) = self.result_icon_lbl.as_mut() {
                if self.result_success {
                    icon.set_text("✓");
                    icon.add_theme_color_override("font_color", C_SUCCESS);
                } else {
                    icon.set_text("✕");
                    icon.add_theme_color_override("font_color", C_DANGER);
                }
            }
            if let Some(title) = self.result_title_lbl.as_mut() {
                title.set_text(if self.result_success {
                    "Success!"
                } else {
                    "Failed"
                });
                title.add_theme_color_override(
                    "font_color",
                    if self.result_success {
                        C_SUCCESS
                    } else {
                        C_DANGER
                    },
                );
            }
            if let Some(msg) = self.result_msg_lbl.as_mut() {
                msg.set_text(&self.result_message);
            }
            if let Some(retry) = self.result_retry_btn.as_mut() {
                retry.set_visible(self.result_allow_retry);
            }
            if let Some(done) = self.result_done_btn.as_mut() {
                done.set_text(if self.result_success { "Done" } else { "Close" });
            }
        }
        self.set_pad_enabled(self.step == STEP_PIN && !self.locked);
    }

    fn handle_digit(&mut self, digit: &str) {
        if self.locked || !self.open || self.step != STEP_PIN {
            return;
        }
        match digit {
            "clear" => self.pin.clear(),
            "back" => {
                self.pin.pop();
            }
            value => {
                if self.pin.chars().count() < PIN_MAX {
                    self.pin.push_str(value);
                }
            }
        }
        self.refresh();
    }

    fn do_submit(&mut self) {
        if !self.open || self.locked || self.step != STEP_PIN || self.pin.chars().count() < PIN_MAX
        {
            return;
        }
        let value = GString::from(&self.pin);
        self.pin.clear();
        // Transition to Processing; the modal STAYS open. The SDK verifies the
        // PIN against the backend on a worker thread and then drives the result.
        self.step = STEP_PROCESSING;
        self.error_shown = false;
        self.lock_shown = false;
        self.spinner_elapsed = 0.0;
        self.spinner_frame = 0;
        self.refresh();
        self.signals().submitted().emit(&value);
        if let Some(ctx) = &self.purchase {
            let session_id = ctx.session_id.clone();
            let session_token = ctx.session_token.clone();
            let thread_ctx = ctx.clone();
            let pin_value = value.to_string();
            let (tx, rx) = mpsc::channel();
            self.verify_rx = Some(rx);
            std::thread::spawn(move || {
                let outcome = run_verify(&thread_ctx, &session_id, &session_token, &pin_value);
                let _ = tx.send(outcome);
            });
        }
    }

    fn do_cancel(&mut self) {
        if !self.open || self.locked {
            return;
        }
        if self.step != STEP_REVIEW && self.step != STEP_PIN {
            return;
        }
        let had_purchase = self.purchase.is_some();
        self.pin.clear();
        self.open = false;
        self.step = STEP_REVIEW;
        self.pending_outcome = None;
        self.purchase = None;
        self.refresh();
        self.base_mut().set_visible(false);
        self.signals().cancelled().emit();
        if had_purchase {
            self.signals().purchase_cancelled().emit();
        }
    }

    fn lock(&mut self) {
        self.locked = true;
        self.step = STEP_PIN;
        self.error_shown = false;
        self.lock_shown = true;
        self.pin.clear();
        self.refresh();
        self.signals().locked().emit();

        let mut tree = self.base().get_tree();
        if let Some(mut timer) = tree.create_timer(LOCKOUT_SECS) {
            let callable = Callable::from_object_method(&self.to_gd(), "reset_attempts");
            timer.connect("timeout", &callable);
        }
    }

    fn set_pad_enabled(&mut self, enabled: bool) {
        if let Some(pad) = &self.pad {
            for node in pad.get_children().iter_shared() {
                if let Ok(mut button) = node.clone().try_cast::<Button>() {
                    button.set_disabled(!enabled);
                }
            }
        }
    }

    fn update_spinner(&mut self, delta: f64) {
        if self.step != STEP_PROCESSING {
            return;
        }
        self.spinner_elapsed += delta;
        while self.spinner_elapsed >= SPINNER_FRAME_SECS {
            self.spinner_elapsed -= SPINNER_FRAME_SECS;
            self.spinner_frame = (self.spinner_frame + 1) % SPINNER_FRAMES.len();
        }
        if let Some(spinner) = self.spinner_lbl.as_mut() {
            spinner.set_text(SPINNER_FRAMES[self.spinner_frame]);
        }
    }

    fn schedule_after(&mut self, secs: f64, method: &'static str) {
        let mut tree = self.base().get_tree();
        if let Some(mut timer) = tree.create_timer(secs) {
            let callable = Callable::from_object_method(&self.to_gd(), method);
            timer.connect("timeout", &callable);
        }
    }

    fn poll_channels(&mut self) {
        let mint_outcome = self.mint_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        let verify_outcome = self.verify_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if mint_outcome.is_some() {
            self.mint_rx = None;
        }
        if verify_outcome.is_some() {
            self.verify_rx = None;
        }
        if let Some(outcome) = mint_outcome {
            self.handle_mint(outcome);
        }
        if let Some(outcome) = verify_outcome {
            self.handle_verify(outcome);
        }
    }

    fn handle_mint(&mut self, outcome: MintOutcome) {
        match outcome {
            MintOutcome::Ready {
                session_id,
                session_token,
            } => {
                let labels: Option<(String, String, String, String)> =
                    self.purchase.as_ref().map(|ctx| {
                        (
                            ctx.amount_label.clone(),
                            ctx.amount_str.clone(),
                            ctx.item_name.clone(),
                            ctx.item_desc.clone(),
                        )
                    });
                let Some((amount_label, amount_str, item_name, item_desc)) = labels else {
                    return;
                };
                if let Some(ctx) = &mut self.purchase {
                    ctx.session_id = session_id;
                    ctx.session_token = session_token;
                }
                self.open_modal(
                    GString::from(&amount_label),
                    GString::from(&amount_str),
                    GString::from(&item_name),
                    GString::from(&item_desc),
                    false,
                );
                if !self.test_auto_pin.is_empty() {
                    self.enter_pin(GString::from(&self.test_auto_pin));
                }
            }
            MintOutcome::Blocked { level, risks } => {
                let message = format!("Environment compromised ({level}): {}", risks.join(", "));
                self.emit_failed_and_close("SECURITY_BLOCKED", &message);
            }
            MintOutcome::Failed { status, message } => {
                self.emit_failed_and_close(
                    "PIN_SESSION_FAILED",
                    &format!("{message} (HTTP {status})"),
                );
            }
        }
    }

    fn handle_verify(&mut self, outcome: VerifyOutcome) {
        match outcome {
            VerifyOutcome::Ok { status: _, payload } => {
                self.attempts = 0;
                self.pending_outcome = Some(PendingOutcome::Completed { payload });
                self.show_result(true, "Payment successful".into(), true);
            }
            VerifyOutcome::WrongPin { locked } => {
                self.attempts += 1;
                if locked || self.attempts >= MAX_ATTEMPTS {
                    self.pending_outcome = Some(PendingOutcome::Failed {
                        code: "PIN_LOCKED".into(),
                        message: "Payment failed — PIN locked.".into(),
                    });
                    self.show_result(false, "Payment failed — PIN locked.".into(), false);
                } else {
                    let left = MAX_ATTEMPTS - self.attempts;
                    let message =
                        format!("Payment failed — incorrect PIN. {left} attempt(s) left.");
                    self.pending_outcome = Some(PendingOutcome::Failed {
                        code: "PIN_REJECTED".into(),
                        message: message.clone(),
                    });
                    self.show_result(false, (&message).into(), true);
                }
            }
            VerifyOutcome::Failed {
                status,
                code,
                message,
            } => {
                let detail = if message.is_empty() {
                    code.clone()
                } else {
                    message
                };
                let display = format!("Payment failed. {detail}");
                self.pending_outcome = Some(PendingOutcome::Failed {
                    code,
                    message: display.clone(),
                });
                self.show_result(false, (&display).into(), false);
                let _ = status;
            }
        }
    }

    fn emit_failed_and_close(&mut self, code: &str, message: &str) {
        self.open = false;
        self.step = STEP_REVIEW;
        self.pin.clear();
        self.pending_outcome = None;
        self.purchase = None;
        self.refresh();
        self.base_mut().set_visible(false);
        self.signals()
            .purchase_failed()
            .emit(&GString::from(code), &GString::from(message));
    }
}

fn style_key_button(button: &mut Button) {
    let mut normal = StyleBoxFlat::new_gd();
    normal.set_bg_color(C_KEY_BG);
    normal.set_corner_radius_all(12);
    normal.set_border_width_all(1);
    normal.set_border_color(C_CARD_BORDER);

    let mut active = StyleBoxFlat::new_gd();
    active.set_bg_color(C_KEY_BG_PRESSED);
    active.set_corner_radius_all(12);

    let mut disabled = StyleBoxFlat::new_gd();
    disabled.set_bg_color(C_KEY_BG);
    disabled.set_corner_radius_all(12);
    disabled.set_border_width_all(1);
    disabled.set_border_color(C_CARD_BORDER);

    button.add_theme_stylebox_override("normal", &normal);
    button.add_theme_stylebox_override("hover", &active);
    button.add_theme_stylebox_override("pressed", &active);
    button.add_theme_stylebox_override("disabled", &disabled);
    button.add_theme_font_size_override("font_size", 22);
    button.add_theme_color_override("font_color", C_INK_HI);
    button.set_focus_mode(FocusMode::NONE);
}

fn style_primary_button(button: &mut Button) {
    let mut normal = StyleBoxFlat::new_gd();
    normal.set_bg_color(C_ACCENT);
    normal.set_corner_radius_all(14);

    let mut pressed = StyleBoxFlat::new_gd();
    pressed.set_bg_color(C_ACCENT_PRESSED);
    pressed.set_corner_radius_all(14);

    let mut disabled = StyleBoxFlat::new_gd();
    disabled.set_bg_color(C_ACCENT_DISABLED);
    disabled.set_corner_radius_all(14);

    button.add_theme_stylebox_override("normal", &normal);
    button.add_theme_stylebox_override("hover", &pressed);
    button.add_theme_stylebox_override("pressed", &pressed);
    button.add_theme_stylebox_override("disabled", &disabled);
    button.add_theme_font_size_override("font_size", 15);
    button.add_theme_color_override("font_color", Color::from_rgba8(0xFF, 0xFF, 0xFF, 0xFF));
    button.set_focus_mode(FocusMode::NONE);
}

fn style_ghost_button(button: &mut Button) {
    let mut normal = StyleBoxFlat::new_gd();
    normal.set_bg_color(C_CARD_BG);
    normal.set_corner_radius_all(14);
    normal.set_border_width_all(1);
    normal.set_border_color(C_CARD_BORDER);

    let mut pressed = StyleBoxFlat::new_gd();
    pressed.set_bg_color(C_KEY_BG_PRESSED);
    pressed.set_corner_radius_all(14);
    pressed.set_border_width_all(1);
    pressed.set_border_color(C_CARD_BORDER);

    button.add_theme_stylebox_override("normal", &normal);
    button.add_theme_stylebox_override("hover", &pressed);
    button.add_theme_stylebox_override("pressed", &pressed);
    button.add_theme_font_size_override("font_size", 15);
    button.add_theme_color_override("font_color", C_INK_MID);
    button.set_focus_mode(FocusMode::NONE);
}

fn style_icon_button(button: &mut Button) {
    let mut normal = StyleBoxFlat::new_gd();
    normal.set_bg_color(C_KEY_BG);
    normal.set_corner_radius_all(12);

    let mut pressed = StyleBoxFlat::new_gd();
    pressed.set_bg_color(C_KEY_BG_PRESSED);
    pressed.set_corner_radius_all(12);

    button.add_theme_stylebox_override("normal", &normal);
    button.add_theme_stylebox_override("hover", &pressed);
    button.add_theme_stylebox_override("pressed", &pressed);
    button.add_theme_font_size_override("font_size", 20);
    button.add_theme_color_override("font_color", C_INK_HI);
    button.set_focus_mode(FocusMode::NONE);
}

#[godot_api]
impl ICanvasLayer for SecurePinModal {
    fn init(base: Base<CanvasLayer>) -> Self {
        Self {
            base,
            open: false,
            locked: false,
            attempts: 0,
            pin: String::new(),
            built: false,
            step: STEP_REVIEW,
            result_success: false,
            result_allow_retry: false,
            result_message: String::new(),
            error_shown: false,
            lock_shown: false,
            spinner_elapsed: 0.0,
            spinner_frame: 0,
            purchase: None,
            mint_rx: None,
            verify_rx: None,
            pending_outcome: None,
            test_auto_pin: String::new(),
            test_auto_retry: false,
            test_auto_dismiss_secs: 0.0,
            test_forced_risks: Vec::new(),
            dots_label: None,
            error_label: None,
            lock_label: None,
            pad: None,
            confirm_btn: None,
            back_btn: None,
            review_section: None,
            pin_section: None,
            processing_section: None,
            result_section: None,
            spinner_lbl: None,
            amount_caption_lbl: None,
            amount_value_lbl: None,
            item_name_lbl: None,
            item_desc_lbl: None,
            pin_subtitle_lbl: None,
            result_icon_lbl: None,
            result_title_lbl: None,
            result_msg_lbl: None,
            result_retry_btn: None,
            result_done_btn: None,
        }
    }

    fn process(&mut self, delta: f64) {
        self.update_spinner(delta);
        self.poll_channels();
    }

    fn on_notification(&mut self, what: NodeNotification) {
        if let NodeNotification::WM_WINDOW_FOCUS_OUT | NodeNotification::APPLICATION_FOCUS_OUT =
            what
        {
            if self.open && !self.locked && self.step == STEP_PIN {
                self.pin.clear();
                self.refresh();
            }
        }
    }

    fn unhandled_input(&mut self, event: Gd<InputEvent>) {
        if !self.open || self.locked || self.step != STEP_PIN {
            return;
        }
        let Ok(key_event) = event.try_cast::<InputEventKey>() else {
            return;
        };
        if !key_event.is_pressed() || key_event.is_echo() {
            return;
        }
        let key = key_event.get_keycode();
        let ord = key.ord();
        if ord >= Key::KEY_0.ord() && ord <= Key::KEY_9.ord() {
            let digit = (ord - Key::KEY_0.ord()).to_string();
            self.handle_digit(&digit);
        } else if key == Key::BACKSPACE {
            self.handle_digit("back");
        } else if key == Key::ENTER || key == Key::KP_ENTER {
            self.do_submit();
        } else {
            return;
        }
        if let Some(mut viewport) = self.base().get_viewport() {
            viewport.set_input_as_handled();
        }
    }
}
