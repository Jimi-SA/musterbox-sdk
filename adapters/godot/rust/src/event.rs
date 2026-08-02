use gdext::prelude::*;

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub struct MusterBoxEvent {
    base: Base<RefCounted>,

    #[var]
    pub event_type: GString,

    #[var]
    pub payload: PackedByteArray,

    #[var]
    pub event_id: GString,

    #[var]
    pub timestamp_ms: i64,
}

#[godot_api]
impl MusterBoxEvent {
    pub fn new(
        event_type: GString,
        payload: PackedByteArray,
        event_id: GString,
        timestamp_ms: i64,
    ) -> Gd<Self> {
        let mut instance: Gd<Self> = Gd::default();
        {
            let mut guard = instance.bind_mut();
            guard.event_type = event_type;
            guard.payload = payload;
            guard.event_id = event_id;
            guard.timestamp_ms = timestamp_ms;
        }
        instance
    }
}
