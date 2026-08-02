use gdext::classes::{EditorPlugin, IEditorPlugin};
use gdext::prelude::*;

#[derive(GodotClass)]
#[class(tool, init, base=EditorPlugin)]
pub struct MusterBoxEditorPlugin {
    base: Base<EditorPlugin>,
}

#[godot_api]
impl MusterBoxEditorPlugin {
    fn init(base: Base<EditorPlugin>) -> Self {
        Self { base }
    }
}

#[godot_api]
impl IEditorPlugin for MusterBoxEditorPlugin {
    fn enter_tree(&mut self) {
        godot_print!("MusterBox SDK Editor Plugin loaded");
        godot_print!("Use MusterBoxNode to integrate the MusterBox SDK into your scenes");
    }

    fn exit_tree(&mut self) {
        godot_print!("MusterBox SDK Editor Plugin unloaded");
    }
}
