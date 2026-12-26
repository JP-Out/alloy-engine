//! Tells the page whether the header has the window controls and whether the
//! window is maximized (REF-074). The window manager can maximize it too, by
//! shortcut or by dragging, so the state comes from GTK and not from the buttons.

use std::cell::{Cell, RefCell};

use alloy_core::window::WindowFrame;
use gtk::{gdk, glib, prelude::*};
use tauri::{WebviewWindow, ipc::Channel};

struct Watch {
    changes: Channel<WindowFrame>,
    frame: WindowFrame,
}

impl Watch {
    fn report(&mut self, maximized: bool) {
        if self.frame.maximized != maximized {
            self.frame.maximized = maximized;
            let _ = self.changes.send(self.frame);
        }
    }
}

thread_local! {
    /// One page, one watch. Only the GTK thread touches it.
    static WATCH: RefCell<Option<Watch>> = const { RefCell::new(None) };
    /// The window outlives the page: one handler serves every reload.
    static CONNECTED: Cell<bool> = const { Cell::new(false) };
}

/// Without the bar of the system, some Wayland compositors (KWin) still draw their
/// own over a window that never said it draws its controls. GTK says the opposite
/// each time the window is shown, so this answers after it. No effect on X11,
/// where the decoration hint is enough, nor where the protocol is missing.
pub(crate) fn refuse_server_decoration(window: &WebviewWindow) {
    let Ok(window) = window.gtk_window() else {
        return;
    };
    window.connect_map(|window| {
        let Some(surface) = window.window() else {
            return;
        };
        if surface.display().type_().name() == "GdkWaylandDisplay" {
            // SAFETY: the display is Wayland, so this is a live `GdkWaylandWindow`,
            // on the GTK thread.
            unsafe {
                gdk_wayland_sys::gdk_wayland_window_announce_csd(
                    gdk::Window::as_ptr(&surface).cast(),
                );
            }
        }
    });
}

/// Sends the current frame and then each change. It replaces the previous watch.
pub(crate) fn watch(window: &WebviewWindow, changes: Channel<WindowFrame>) {
    if !super::super::owns_controls(window) {
        return;
    }
    let target = window.clone();
    let _ = window.run_on_main_thread(move || {
        let Ok(window) = target.gtk_window() else {
            return;
        };
        let frame = WindowFrame {
            controls: true,
            maximized: window.is_maximized(),
        };
        if !CONNECTED.replace(true) {
            window.connect_window_state_event(|_, event| {
                let maximized = event
                    .new_window_state()
                    .contains(gdk::WindowState::MAXIMIZED);
                WATCH.with_borrow_mut(|watch| watch.as_mut().map(|watch| watch.report(maximized)));
                glib::Propagation::Proceed
            });
        }
        let _ = changes.send(frame);
        WATCH.replace(Some(Watch { changes, frame }));
    });
}

/// Ends the watch of this channel, if it is still the current one.
pub(crate) fn unwatch(window: &WebviewWindow, id: u32) {
    let _ = window.run_on_main_thread(move || {
        WATCH.with_borrow_mut(|watch| {
            watch.take_if(|watch| watch.changes.id() == id);
        });
    });
}
