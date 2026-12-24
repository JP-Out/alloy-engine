//! Whether the compositor is presenting the main window (REF-042).
//!
//! GTK 3 only waits for the compositor when it paints from shared memory. With
//! GL, `eglSwapBuffers` commits the frame and GDK never asks for the next one,
//! so WebKitGTK keeps drawing at full rate on a workspace nobody sees, and the
//! page still reads itself as visible. GTK 3 predates the `suspended` state of
//! `xdg-shell` too. What remains is the `wl_surface.frame` callback, which
//! compositors hold back while the surface is out of sight.
//!
//! Each probe asks for one callback and damages a pixel, so GTK commits it. A
//! late answer means hidden; the same request, still pending, tells when the
//! window is back, without polling. Other display servers are never probed.

use std::{
    cell::RefCell,
    ffi::{c_int, c_void},
    ptr::{self, NonNull},
    time::Duration,
};

use gtk::{gdk, glib, prelude::*};
use tauri::{WebviewWindow, ipc::Channel};

/// Interval between answers and the next probe.
const EVERY: Duration = Duration::from_secs(1);
/// A visible window answers within a refresh of the display.
const PATIENCE: Duration = Duration::from_millis(700);

/// `wl_surface.frame` in the core protocol.
const WL_SURFACE_FRAME: u32 = 3;

#[repr(C)]
struct WlProxy {
    _opaque: [u8; 0],
}

#[repr(C)]
struct WlInterface {
    _opaque: [u8; 0],
}

#[repr(C)]
struct CallbackListener {
    done: extern "C" fn(*mut c_void, *mut WlProxy, u32),
}

// Already loaded by GDK, whose main loop also dispatches these events.
#[link(name = "wayland-client")]
unsafe extern "C" {
    static wl_callback_interface: WlInterface;
    fn wl_proxy_marshal_constructor(
        proxy: *mut WlProxy,
        opcode: u32,
        interface: *const WlInterface,
        ...
    ) -> *mut WlProxy;
    fn wl_proxy_add_listener(
        proxy: *mut WlProxy,
        listener: *const CallbackListener,
        data: *mut c_void,
    ) -> c_int;
    fn wl_proxy_destroy(proxy: *mut WlProxy);
}

static LISTENER: CallbackListener = CallbackListener { done: frame_done };

/// A `wl_callback` still waiting for the compositor. Dropping it discards the
/// answer, also when GDK has already destroyed the surface.
struct Request(NonNull<WlProxy>);

impl Request {
    fn new(window: &gtk::ApplicationWindow) -> Option<Self> {
        let surface = window.window()?;
        if !window.is_mapped() || surface.display().type_().name() != "GdkWaylandDisplay" {
            return None;
        }
        // SAFETY: the display is Wayland, so this is a `GdkWaylandWindow`; GDK
        // owns the returned `wl_surface`, null before the window is shown.
        let surface = unsafe {
            gdk_wayland_sys::gdk_wayland_window_get_wl_surface(gdk::Window::as_ptr(&surface).cast())
        };
        let surface = NonNull::new(surface.cast::<WlProxy>())?;
        // SAFETY: `surface` is alive on this thread, and the request takes one
        // `new_id` argument, passed as null like `wl_surface_frame` does.
        let callback = NonNull::new(unsafe {
            wl_proxy_marshal_constructor(
                surface.as_ptr(),
                WL_SURFACE_FRAME,
                &raw const wl_callback_interface,
                ptr::null_mut::<c_void>(),
            )
        })?;
        // SAFETY: new proxy without a listener; `LISTENER` is static.
        unsafe { wl_proxy_add_listener(callback.as_ptr(), &raw const LISTENER, ptr::null_mut()) };
        // The callback only counts from the next commit.
        window.queue_draw_area(0, 0, 1, 1);
        Some(Self(callback))
    }
}

impl Drop for Request {
    fn drop(&mut self) {
        // SAFETY: created by `new` and destroyed only here.
        unsafe { wl_proxy_destroy(self.0.as_ptr()) };
    }
}

struct Watch {
    window: gtk::ApplicationWindow,
    changes: Channel<bool>,
    shown: bool,
    pending: Option<Request>,
    timer: Option<glib::SourceId>,
    /// GDK makes a new surface each time the window is shown; a request to the
    /// old one is never answered.
    mapped: Option<glib::SignalHandlerId>,
}

impl Watch {
    fn probe(&mut self) {
        if let Some(timer) = self.timer.take() {
            timer.remove();
        }
        self.pending = Request::new(&self.window);
        // Unmapped, in the tray: the page already knows and stops watching.
        self.timer = Some(if self.pending.is_some() {
            glib::timeout_add_local_once(PATIENCE, || with_watch(Self::expired))
        } else {
            glib::timeout_add_local_once(EVERY, || with_watch(Self::due))
        });
    }

    fn due(&mut self) {
        self.timer = None;
        self.probe();
    }

    fn expired(&mut self) {
        self.timer = None;
        self.report(false);
    }

    fn answered(&mut self) {
        self.pending = None;
        if let Some(timer) = self.timer.take() {
            timer.remove();
        }
        self.report(true);
        self.timer = Some(glib::timeout_add_local_once(EVERY, || {
            with_watch(Self::due)
        }));
    }

    fn report(&mut self, shown: bool) {
        if self.shown != shown {
            self.shown = shown;
            let _ = self.changes.send(shown);
        }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        if let Some(timer) = self.timer.take() {
            timer.remove();
        }
        if let Some(handler) = self.mapped.take() {
            self.window.disconnect(handler);
        }
    }
}

thread_local! {
    /// One page, one watch. Only the GTK thread touches it.
    static WATCH: RefCell<Option<Watch>> = const { RefCell::new(None) };
}

fn with_watch(step: impl FnOnce(&mut Watch)) {
    WATCH.with_borrow_mut(|watch| watch.as_mut().map(step));
}

extern "C" fn frame_done(_data: *mut c_void, callback: *mut WlProxy, _time: u32) {
    with_watch(|watch| {
        if watch
            .pending
            .as_ref()
            .is_some_and(|request| request.0.as_ptr() == callback)
        {
            watch.answered();
        }
    });
}

/// Reports to `changes` each time the window goes out of sight or returns. It
/// starts from "shown" and replaces the previous watch.
pub(crate) fn watch(window: &WebviewWindow, changes: Channel<bool>) {
    let target = window.clone();
    let _ = window.run_on_main_thread(move || {
        let Ok(window) = target.gtk_window() else {
            return;
        };
        let mapped = window.connect_map(|_| with_watch(Watch::probe));
        let mut watch = Watch {
            window,
            changes,
            shown: true,
            pending: None,
            timer: None,
            mapped: Some(mapped),
        };
        watch.probe();
        WATCH.replace(Some(watch));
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
