//! Window controls drawn by the application itself (REF-074).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What the header needs to know about the window that holds it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WindowFrame {
    /// The application draws the window controls, in place of the system bar.
    pub controls: bool,
    pub maximized: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WindowAction {
    Minimize,
    ToggleMaximize,
    Close,
    /// The pointer holds the header: the window follows it.
    Move,
}
