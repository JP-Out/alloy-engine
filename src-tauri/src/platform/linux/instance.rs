//! One running instance per release channel (06.6.1, I2).
//!
//! The primary instance owns the well-known session-bus name
//! `<identifier>.Instance` and exports `Activate(token)`. A second launch of
//! the same channel finds the name taken, asks the owner to show its window and
//! exits before Tauri builds the app: it never opens the database, starts
//! workers or touches the physical transport. Channels use different names, so
//! Stable and Development coexist.
//!
//! The decision happens before `tauri::Builder`, so a second launch never
//! builds the event loop or the app. `app.enableGTKAppId` is not used: with it,
//! a secondary `GtkApplication` forwards `activate` to the primary, and Tauri
//! turns every activation into a new `Ready` that runs the setup again. The bus
//! releases the name when the owner exits for any reason, so a crash never
//! leaves a stale lock. This is unrelated to the physical device lock of 06.6.2.

use std::{rc::Rc, time::Duration};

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

/// Time the second launch waits for the primary to answer `Activate`.
const ACTIVATE_TIMEOUT: Duration = Duration::from_secs(5);
/// Attempts when the owner disappears between `RequestName` and `Activate`.
const ATTEMPTS: usize = 3;

const DBUS_NAME_FLAG_DO_NOT_QUEUE: u32 = 4;
const REPLY_PRIMARY_OWNER: u32 = 1;
const REPLY_EXISTS: u32 = 3;
const REPLY_ALREADY_OWNER: u32 = 4;

#[derive(Debug)]
pub enum Outcome {
    /// This process owns the channel name and must keep the registration.
    Primary(Primary),
    /// The running instance was asked to show its window. Exit now.
    Forwarded,
}

/// Keeps the exported object alive for the life of the process.
#[derive(Debug)]
pub struct Primary {
    connection: gio::DBusConnection,
    registration: Option<gio::RegistrationId>,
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
    /// No session bus: single instance cannot be guaranteed.
    Bus,
    /// The name is owned by an instance that did not answer in time.
    Unresponsive,
    /// The bus refused the request.
    Refused,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Bus => "barramento de sessão indisponível",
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

/// Claims the instance of `identity` on the session bus.
///
/// `activate` runs on the thread-default main context of the caller (the GTK
/// main loop in the app) each time a later launch of the same channel starts.
pub fn acquire(
    identity: ChannelIdentity,
    activate: impl Fn(String) + 'static,
) -> Result<Outcome, Failure> {
    let connection = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
        .map_err(|_| Failure::Bus)?;
    acquire_on(&connection, identity, &startup_token(), activate)
}

pub(crate) fn acquire_on(
    connection: &gio::DBusConnection,
    identity: ChannelIdentity,
    token: &str,
    activate: impl Fn(String) + 'static,
) -> Result<Outcome, Failure> {
    let node = gio::DBusNodeInfo::for_xml(INTROSPECTION).map_err(|_| Failure::Refused)?;
    let interface = node
        .lookup_interface(INSTANCE_INTERFACE)
        .ok_or(Failure::Refused)?;
    let activate: Rc<dyn Fn(String)> = Rc::new(activate);
    let name = identity.instance_bus_name();
    for _ in 0..ATTEMPTS {
        // Export before claiming the name, so a launch that sees the name
        // taken always reaches a handler.
        let registration = register(connection, &interface, activate.clone())?;
        let reply = request_name(connection, &name);
        if matches!(reply, Ok(REPLY_PRIMARY_OWNER | REPLY_ALREADY_OWNER)) {
            return Ok(Outcome::Primary(Primary {
                connection: connection.clone(),
                registration: Some(registration),
            }));
        }
        let _ = connection.unregister_object(registration);
        if reply? != REPLY_EXISTS {
            return Err(Failure::Refused);
        }
        match forward(connection, &name, token) {
            Ok(()) => return Ok(Outcome::Forwarded),
            // The owner exited after `RequestName`: try to become the primary.
            Err(error)
                if error.matches(gio::DBusError::ServiceUnknown)
                    || error.matches(gio::DBusError::NameHasNoOwner) => {}
            Err(_) => return Err(Failure::Unresponsive),
        }
    }
    Err(Failure::Unresponsive)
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

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead, BufReader},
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

    fn launch(address: &str, identity: ChannelIdentity, serve: bool) -> Instance {
        launch_after(address, identity, serve, None)
    }

    fn launch_after(
        address: &str,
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
                    let result = acquire_on(&connection, identity, "launch-token", move |token| {
                        let _ = activated.send(token);
                    });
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
        let bus = bus();
        let stable = launch(&bus.address, STABLE, true);
        assert!(stable.primary);
        let again = acquire_on(&connect(&bus.address), STABLE, "second-token", |_| {
            panic!("a segunda instância não recebe ativações")
        });
        assert!(matches!(again, Ok(Outcome::Forwarded)));
        assert_eq!(
            stable.activations.recv_timeout(Duration::from_secs(2)),
            Ok("second-token".to_owned())
        );
    }

    #[test]
    fn stable_and_development_run_side_by_side() {
        let bus = bus();
        let stable = launch(&bus.address, STABLE, true);
        let development = launch(&bus.address, DEVELOPMENT, true);
        assert!(stable.primary && development.primary);
        // Each channel only reveals its own window.
        let dev_again = acquire_on(&connect(&bus.address), DEVELOPMENT, "", |_| {});
        assert!(matches!(dev_again, Ok(Outcome::Forwarded)));
        assert!(
            development
                .activations
                .recv_timeout(Duration::from_secs(2))
                .is_ok()
        );
        assert!(stable.activations.try_recv().is_err());
    }

    #[test]
    fn the_name_returns_when_the_owner_exits() {
        let bus = bus();
        let mut stable = launch(&bus.address, STABLE, true);
        stable.stop();
        // Closing the connection is what the kernel does on a crash.
        let next = launch(&bus.address, STABLE, true);
        assert!(next.primary);
    }

    #[test]
    fn an_unresponsive_owner_never_yields_a_second_instance() {
        let bus = bus();
        let stuck = launch(&bus.address, STABLE, false);
        assert!(stuck.primary);
        let started = Instant::now();
        let again = acquire_on(&connect(&bus.address), STABLE, "", |_| {});
        assert_eq!(again.err(), Some(Failure::Unresponsive));
        assert!(started.elapsed() >= ACTIVATE_TIMEOUT);
    }

    #[test]
    fn concurrent_launches_elect_exactly_one_primary() {
        let bus = bus();
        let start = Arc::new(Barrier::new(4));
        let instances: Vec<_> = (0..4)
            .map(|_| {
                let address = bus.address.clone();
                let start = start.clone();
                thread::spawn(move || launch_after(&address, STABLE, true, Some(start)))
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
}
