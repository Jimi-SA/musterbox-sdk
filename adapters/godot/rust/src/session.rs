use gdext::prelude::*;

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub struct MusterBoxSession {
    base: Base<RefCounted>,

    #[var]
    pub game_id: GString,

    #[var]
    pub authenticated: bool,
}

#[godot_api]
impl MusterBoxSession {
    pub fn new(game_id: GString, authenticated: bool) -> Gd<Self> {
        let mut instance: Gd<Self> = Gd::default();
        {
            let mut guard = instance.bind_mut();
            guard.game_id = game_id;
            guard.authenticated = authenticated;
        }
        instance
    }
}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub struct MusterBoxSessionStatus {
    base: Base<RefCounted>,

    #[var]
    pub authenticated: bool,

    #[var]
    pub has_valid_token: bool,

    #[var]
    pub game_id: GString,
}

#[godot_api]
impl MusterBoxSessionStatus {
    pub fn new(authenticated: bool, has_valid_token: bool, game_id: GString) -> Gd<Self> {
        let mut instance: Gd<Self> = Gd::default();
        {
            let mut guard = instance.bind_mut();
            guard.authenticated = authenticated;
            guard.has_valid_token = has_valid_token;
            guard.game_id = game_id;
        }
        instance
    }
}
