//! One running instance per release channel (06.6.1, I2).
//!
//! Exclusivity comes from `flock` on
//! `/run/user/<uid>/alloy-engine/instance-<identifier>.lock`, derived from the
//! real UID like the device locks of 06.6.2. It does not depend on the session
//! bus, `XDG_RUNTIME_DIR` or the profile, so two launches of the same channel on
//! different buses still exclude each other. The kernel releases the lock when
//! the process ends for any reason; the file is never removed.
//!
//! The session bus only carries the activation: the lock holder owns
//! `<identifier>.Instance` and exports `Activate(token)`. A later launch that
//! finds the lock taken asks that owner to show its window and exits before
//! Tauri builds the app: it never opens the database, starts workers or touches
//! the physical transport. If the owner is not reachable on this bus (another
//! session) or does not answer, the launch exits with an error and never opens
//! a second instance. Channels use different locks and names, so Stable and
//! Development coexist.
//!
//! `app.enableGTKAppId` is not used: with it, a secondary `GtkApplication`
//! forwards `activate` to the primary, and Tauri turns every activation into a
//! new `Ready` that runs the setup again. This is unrelated to the physical
//! device lock of 06.6.2.

use std::{fs::File, rc::Rc, sync::Mutex, time::Duration};

use gio::prelude::*;
use gtk::{gio, glib};

use crate::channel::{ChannelIdentity, INSTANCE_INTERFACE, INSTANCE_PATH};

const INTROSPECTION: &str = r#"<node>
  <interface name="com.alloyengine.desktop.Instance">
    <method name="Activate">
      <arg name="startup_token" type="s" direction="in"/>
    </method>
  </interface>
</node>"#;

/// Time a later launch waits for the primary to answer `Activate`.
const ACTIVATE_TIMEOUT: Duration = Duration::from_secs(5);
/// Attempts while the previous owner is exiting (lock or name still held).
const ATTEMPTS: usize = 20;
const RETRY: Duration = Duration::from_millis(100);

const DBUS_NAME_FLAG_DO_NOT_QUEUE: u32 = 4;
const REPLY_PRIMARY_OWNER: u32 = 1;
const REPLY_EXISTS: u32 = 3;
const REPLY_ALREADY_OWNER: u32 = 4;

#[derive(Debug)]
pub enum Outcome {
    /// This process holds the channel lock and must keep it until it exits.
    Primary(Primary),
    /// Another instance runs and, unless this start is automatic, was asked to
    /// show its window. Exit now.
    Forwarded,
}

/// Holds the channel lock and keeps the exported object alive.
#[derive(Debug)]
pub struct Primary {
    connection: gio::DBusConnection,
    registration: Option<gio::RegistrationId>,
    _lock: File,
}

impl Drop for Primary {
    fn drop(&mut self) {
        if let Some(registration) = self.registration.take() {
            let _ = self.connection.unregister_object(registration);
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    /// No session bus: activation cannot be offered.
    Bus,
    /// The user runtime directory for the instance lock is missing or unsafe.
    Runtime,
    /// Another instance of this channel runs, but not on this session bus.
    Elsewhere,
    /// The owner of the channel did not answer in time.
    Unresponsive,
    /// The bus refused the request, or the name stayed with another process.
    Refused,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Bus => "barramento de sessão indisponível",
            Self::Runtime => "diretório de execução do usuário ausente ou inseguro",
            Self::Elsewhere => {
                "este canal já está aberto em outra sessão e não pode ser trazido para a frente"
            }
            Self::Unresponsive => "a instância em execução deste canal não respondeu",
            Self::Refused => "o barramento recusou o nome da instância",
        })
    }
}

/// Startup token of this launch, forwarded so the compositor may focus the
/// existing window (`xdg-activation` on Wayland, startup notification on X11).
pub fn startup_token() -> String {
    ["XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID"]
        .into_iter()
        .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
        .unwrap_or_default()
}

/// Claims the instance of `identity` for this user.
///
/// `activate` runs on the thread-default main context of the caller (the GTK
/// main loop in the app) each time a later launch of the same channel starts.
///
/// With `reveal` off (automatic start), a running instance is left as it is.
pub fn acquire(
    identity: ChannelIdentity,
    reveal: bool,
    activate: impl Fn(String) + 'static,
) -> Result<Outcome, Failure> {
    let connection = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
        .map_err(|_| Failure::Bus)?;
    acquire_on(
        &connection,
        identity,
        reveal.then(startup_token).as_deref(),
        || super::safety::instance_lock(identity.identifier).map_err(|_| Failure::Runtime),
        activate,
    )
}

pub(crate) fn acquire_on(
    connection: &gio::DBusConnection,
    identity: ChannelIdentity,
    token: Option<&str>,
    lock: impl Fn() -> Result<Option<File>, Failure>,
    activate: impl Fn(String) + 'static,
) -> Result<Outcome, Failure> {
    let name = identity.instance_bus_name();
    let mut reachable = false;
    for _ in 0..ATTEMPTS {
        if let Some(lock) = lock()? {
            return serve(connection, &name, lock, Rc::new(activate));
        }
        // The previous owner may be leaving with the last session, so the lock is
        // still retried before this launch gives way to it.
        let Some(token) = token else {
            std::thread::sleep(RETRY);
            continue;
        };
        match forward(connection, &name, token) {
            Ok(()) => return Ok(Outcome::Forwarded),
            // Nobody owns the name here: the holder is exiting, still starting,
            // or runs on another bus. Retry briefly, then give up.
            Err(error)
                if error.matches(gio::DBusError::ServiceUnknown)
                    || error.matches(gio::DBusError::NameHasNoOwner) => {}
            // An owner exists but does not handle the call yet (exporting).
            Err(error) if error.matches(gio::DBusError::UnknownObject) => reachable = true,
            Err(_) => return Err(Failure::Unresponsive),
        }
        std::thread::sleep(RETRY);
    }
    if token.is_none() {
        return Ok(Outcome::Forwarded);
    }
    Err(if reachable {
        Failure::Unresponsive
    } else {
        Failure::Elsewhere
    })
}

/// The lock holder exports the activation and claims the bus name. Another
/// owner of the name can only be a process that is exiting, so it is retried
/// briefly; the lock already guarantees exclusivity.
fn serve(
    connection: &gio::DBusConnection,
    name: &str,
    lock: File,
    activate: Rc<dyn Fn(String)>,
) -> Result<Outcome, Failure> {
    let node = gio::DBusNodeInfo::for_xml(INTROSPECTION).map_err(|_| Failure::Refused)?;
    let interface = node
        .lookup_interface(INSTANCE_INTERFACE)
        .ok_or(Failure::Refused)?;
    let registration = register(connection, &interface, activate)?;
    let mut primary = Primary {
        connection: connection.clone(),
        registration: Some(registration),
        _lock: lock,
    };
    for _ in 0..ATTEMPTS {
        match request_name(connection, name) {
            Ok(REPLY_PRIMARY_OWNER | REPLY_ALREADY_OWNER) => return Ok(Outcome::Primary(primary)),
            Ok(REPLY_EXISTS) => std::thread::sleep(RETRY),
            _ => break,
        }
    }
    if let Some(registration) = primary.registration.take() {
        let _ = connection.unregister_object(registration);
    }
    Err(Failure::Refused)
}

fn register(
    connection: &gio::DBusConnection,
    interface: &gio::DBusInterfaceInfo,
    activate: Rc<dyn Fn(String)>,
) -> Result<gio::RegistrationId, Failure> {
    connection
        .register_object(INSTANCE_PATH, interface)
        .method_call(move |_, _, _, _, method, parameters, invocation| {
            if method == "Activate" {
                let token = parameters
                    .try_child_value(0)
                    .and_then(|value| value.get::<String>())
                    .unwrap_or_default();
                invocation.return_value(None);
                activate(token);
            } else {
                invocation.return_dbus_error(
                    "org.freedesktop.DBus.Error.UnknownMethod",
                    "método desconhecido",
                );
            }
        })
        .build()
        .map_err(|_| Failure::Refused)
}

fn request_name(connection: &gio::DBusConnection, name: &str) -> Result<u32, Failure> {
    connection
        .call_sync(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "RequestName",
            Some(&(name, DBUS_NAME_FLAG_DO_NOT_QUEUE).to_variant()),
            Some(glib::VariantTy::new("(u)").expect("tipo D-Bus")),
            gio::DBusCallFlags::NO_AUTO_START,
            ACTIVATE_TIMEOUT.as_millis() as i32,
            gio::Cancellable::NONE,
        )
        .ok()
        .and_then(|reply| reply.try_child_value(0))
        .and_then(|value| value.get::<u32>())
        .ok_or(Failure::Refused)
}

fn forward(connection: &gio::DBusConnection, name: &str, token: &str) -> Result<(), glib::Error> {
    connection
        .call_sync(
            Some(name),
            INSTANCE_PATH,
            INSTANCE_INTERFACE,
            "Activate",
            Some(&(token,).to_variant()),
            None,
            gio::DBusCallFlags::NO_AUTO_START,
            ACTIVATE_TIMEOUT.as_millis() as i32,
            gio::Cancellable::NONE,
        )
        .map(|_| ())
}

/// Activations that arrive while the app is still opening (06.6.1 review).
///
/// The bus can deliver `Activate` before the Tauri setup has created and shown
/// the main window. Such a request is kept, the most recent token winning, and
/// handled once the window is ready, instead of being dropped.
#[derive(Debug, Default)]
pub struct ActivationGate(Mutex<GateState>);

#[derive(Debug, Default)]
struct GateState {
    ready: bool,
    pending: Option<String>,
}

impl ActivationGate {
    pub const fn new() -> Self {
        Self(Mutex::new(GateState {
            ready: false,
            pending: None,
        }))
    }

    /// Returns the token to reveal now, or `None` when it was deferred.
    pub fn request(&self, token: String) -> Option<String> {
        let mut state = self.0.lock().unwrap_or_else(|poison| poison.into_inner());
        if state.ready {
            Some(token)
        } else {
            state.pending = Some(token);
            None
        }
    }

    /// Marks the window as ready and returns a deferred activation, if any.
    pub fn open(&self) -> Option<String> {
        let mut state = self.0.lock().unwrap_or_else(|poison| poison.into_inner());
        state.ready = true;
        state.pending.take()
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead, BufReader},
        os::unix::fs::PermissionsExt,
        path::{Path, PathBuf},
        process::{Child, Command, Stdio},
        sync::{
            Arc, Barrier,
            atomic::{AtomicBool, Ordering},
            mpsc,
        },
        thread,
        time::Instant,
    };

    use super::*;
    use crate::channel::{DEVELOPMENT, STABLE};
    use crate::platform::linux::safety::instance_lock_in;

    /// Private bus: the tests never touch the session of the user.
    struct Bus {
        child: Child,
        address: String,
    }

    impl Drop for Bus {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    fn bus() -> Bus {
        let mut child = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--nopidfile", "--print-address=1"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("dbus-daemon é necessário para as regressões de instância única");
        let mut address = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();
        Bus {
            child,
            address: address.trim().to_owned(),
        }
    }

    /// Stand-in for `/run/user/<uid>`, shared by every launch of a test.
    fn runtime() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        dir
    }

    fn uid() -> u32 {
        rustix::process::getuid().as_raw()
    }

    fn lock_in(
        runtime: &Path,
        identity: ChannelIdentity,
    ) -> impl Fn() -> Result<Option<File>, Failure> + use<> {
        let runtime = runtime.to_owned();
        move || instance_lock_in(&runtime, uid(), identity.identifier).map_err(|_| Failure::Runtime)
    }

    fn connect(address: &str) -> gio::DBusConnection {
        gio::DBusConnection::for_address_sync(
            address,
            gio::DBusConnectionFlags::AUTHENTICATION_CLIENT
                | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION,
            None,
            gio::Cancellable::NONE,
        )
        .unwrap()
    }

    fn try_launch(
        address: &str,
        runtime: &Path,
        identity: ChannelIdentity,
    ) -> Result<Outcome, Failure> {
        acquire_on(
            &connect(address),
            identity,
            Some("second-token"),
            lock_in(runtime, identity),
            |_| panic!("uma execução encaminhada não recebe ativações"),
        )
    }

    /// An instance with its own main loop, like the GTK loop of the app.
    struct Instance {
        primary: bool,
        activations: mpsc::Receiver<String>,
        stop: Arc<AtomicBool>,
        thread: Option<thread::JoinHandle<()>>,
    }

    impl Instance {
        fn stop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            if let Some(thread) = self.thread.take() {
                thread.join().unwrap();
            }
        }
    }

    impl Drop for Instance {
        fn drop(&mut self) {
            self.stop();
        }
    }

    fn launch(address: &str, runtime: &Path, identity: ChannelIdentity, serve: bool) -> Instance {
        launch_after(address, runtime.to_owned(), identity, serve, None)
    }

    fn launch_after(
        address: &str,
        runtime: PathBuf,
        identity: ChannelIdentity,
        serve: bool,
        start: Option<Arc<Barrier>>,
    ) -> Instance {
        let (ready, outcome) = mpsc::channel();
        let (activated, activations) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let address = address.to_owned();
        let stopping = stop.clone();
        let thread = thread::spawn(move || {
            let context = glib::MainContext::new();
            context
                .with_thread_default(|| {
                    let connection = connect(&address);
                    if let Some(start) = start {
                        start.wait();
                    }
                    let result = acquire_on(
                        &connection,
                        identity,
                        Some("launch-token"),
                        lock_in(&runtime, identity),
                        move |token| {
                            let _ = activated.send(token);
                        },
                    );
                    let (guard, primary) = match result {
                        Ok(Outcome::Primary(guard)) => (Some(guard), Ok(true)),
                        Ok(Outcome::Forwarded) => (None, Ok(false)),
                        Err(failure) => (None, Err(failure)),
                    };
                    ready.send(primary).unwrap();
                    while !stopping.load(Ordering::SeqCst) {
                        if serve {
                            while context.iteration(false) {}
                        }
                        thread::sleep(Duration::from_millis(5));
                    }
                    drop(guard);
                    let _ = connection.close_sync(gio::Cancellable::NONE);
                })
                .unwrap();
        });
        let primary = outcome.recv().unwrap().expect("instância");
        Instance {
            primary,
            activations,
            stop,
            thread: Some(thread),
        }
    }

    #[test]
    fn a_second_launch_of_the_same_channel_reveals_the_first() {
        let (bus, runtime) = (bus(), runtime());
        let stable = launch(&bus.address, runtime.path(), STABLE, true);
        assert!(stable.primary);
        let again = try_launch(&bus.address, runtime.path(), STABLE);
        assert!(matches!(again, Ok(Outcome::Forwarded)));
        assert_eq!(
            stable.activations.recv_timeout(Duration::from_secs(2)),
            Ok("second-token".to_owned())
        );
        // The lock file stays and is never replaced.
        assert!(
            runtime
                .path()
                .join("alloy-engine/instance-com.alloyengine.desktop.lock")
                .is_file()
        );
    }

    /// The autostart entry and the Hyprland line may both start the app (REF-069).
    #[test]
    fn an_automatic_start_leaves_the_running_instance_alone() {
        let (bus, runtime) = (bus(), runtime());
        let stable = launch(&bus.address, runtime.path(), STABLE, true);
        assert!(stable.primary);
        let again = acquire_on(
            &connect(&bus.address),
            STABLE,
            None,
            lock_in(runtime.path(), STABLE),
            |_| panic!("uma execução encaminhada não recebe ativações"),
        );
        assert!(matches!(again, Ok(Outcome::Forwarded)));
        assert!(
            stable
                .activations
                .recv_timeout(Duration::from_millis(200))
                .is_err()
        );
    }

    #[test]
    fn stable_and_development_run_side_by_side() {
        let (bus, runtime) = (bus(), runtime());
        let stable = launch(&bus.address, runtime.path(), STABLE, true);
        let development = launch(&bus.address, runtime.path(), DEVELOPMENT, true);
        assert!(stable.primary && development.primary);
        // Each channel only reveals its own window.
        let dev_again = try_launch(&bus.address, runtime.path(), DEVELOPMENT);
        assert!(matches!(dev_again, Ok(Outcome::Forwarded)));
        assert!(
            development
                .activations
                .recv_timeout(Duration::from_secs(2))
                .is_ok()
        );
        assert!(stable.activations.try_recv().is_err());
    }

    /// Review of PR #10, item 1: before the lock, a launch on another session
    /// bus became a second primary of the same channel and profile.
    #[test]
    fn another_session_bus_never_yields_a_second_instance_of_the_channel() {
        let (one, two, runtime) = (bus(), bus(), runtime());
        let stable = launch(&one.address, runtime.path(), STABLE, true);
        assert!(stable.primary);
        let started = Instant::now();
        assert_eq!(
            try_launch(&two.address, runtime.path(), STABLE).err(),
            Some(Failure::Elsewhere)
        );
        assert!(started.elapsed() < ACTIVATE_TIMEOUT);
        assert!(stable.activations.try_recv().is_err());
        // The other channel is independent of the first one's bus.
        let development = launch(&two.address, runtime.path(), DEVELOPMENT, true);
        assert!(development.primary);
    }

    #[test]
    fn the_instance_returns_when_the_owner_exits() {
        let (bus, runtime) = (bus(), runtime());
        let mut stable = launch(&bus.address, runtime.path(), STABLE, true);
        stable.stop();
        // Closing the lock and the connection is what the kernel does on a crash.
        let next = launch(&bus.address, runtime.path(), STABLE, true);
        assert!(next.primary);
    }

    #[test]
    fn an_unresponsive_owner_never_yields_a_second_instance() {
        let (bus, runtime) = (bus(), runtime());
        let stuck = launch(&bus.address, runtime.path(), STABLE, false);
        assert!(stuck.primary);
        let started = Instant::now();
        assert_eq!(
            try_launch(&bus.address, runtime.path(), STABLE).err(),
            Some(Failure::Unresponsive)
        );
        assert!(started.elapsed() >= ACTIVATE_TIMEOUT);
    }

    #[test]
    fn concurrent_launches_elect_exactly_one_primary() {
        let (bus, runtime) = (bus(), runtime());
        let start = Arc::new(Barrier::new(4));
        let instances: Vec<_> = (0..4)
            .map(|_| {
                let address = bus.address.clone();
                let runtime = runtime.path().to_owned();
                let start = start.clone();
                thread::spawn(move || launch_after(&address, runtime, STABLE, true, Some(start)))
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|launching| launching.join().unwrap())
            .collect();
        let primaries: Vec<_> = instances.iter().filter(|i| i.primary).collect();
        assert_eq!(primaries.len(), 1);
        for _ in 0..3 {
            assert!(
                primaries[0]
                    .activations
                    .recv_timeout(Duration::from_secs(2))
                    .is_ok()
            );
        }
    }

    #[test]
    fn an_unsafe_runtime_directory_refuses_to_start() {
        let (bus, runtime) = (bus(), runtime());
        std::fs::set_permissions(runtime.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(
            try_launch(&bus.address, runtime.path(), STABLE).err(),
            Some(Failure::Runtime)
        );
    }

    /// Review of PR #10, item 3: an activation before the window was ready
    /// used to be dropped.
    #[test]
    fn activations_during_startup_are_kept_until_the_window_is_ready() {
        let gate = ActivationGate::default();
        assert_eq!(gate.request("first".into()), None);
        assert_eq!(gate.request("latest".into()), None);
        assert_eq!(gate.open(), Some("latest".to_owned()));
        assert_eq!(gate.request("later".into()), Some("later".to_owned()));
        assert_eq!(gate.open(), None);
        // Opening without any request reveals nothing.
        assert_eq!(ActivationGate::default().open(), None);
    }
}
