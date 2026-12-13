//! Invocação direta do binário, como qualquer outro programa poderia fazer.
//! Sem o bit `setgid` (teste como usuário comum), o auxiliar precisa recusar
//! antes de tocar em sessão, estado ou dispositivo, com uma linha JSON fixa.

use std::process::{Command, Stdio};

fn helper() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_alloy-hid-helper"));
    command.stdin(Stdio::null()).stderr(Stdio::piped());
    command
}

const ENVIRONMENT: &str = "{\"version\":2,\"result\":\"refused\",\"reason\":\"environment\"}\n";

#[test]
fn without_setgid_every_invocation_is_refused_before_any_access() {
    let state = "0".repeat(64);
    for arguments in [
        vec!["vata", "--protocol", "2", "read"],
        vec!["vata", "read"],
        vec![
            "vata",
            "--protocol",
            "2",
            "apply",
            "--unit",
            "b3d5:3-4:241:3",
            "--state",
            &state,
            "brightness",
            "0",
        ],
        vec!["nonsense"],
        vec![],
    ] {
        let output = helper()
            .args(&arguments)
            .env("RUST_BACKTRACE", "1")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{arguments:?}");
        assert_eq!(String::from_utf8(output.stdout).unwrap(), ENVIRONMENT);
        assert!(output.stderr.is_empty(), "nada em stderr");
    }
}

#[test]
fn hostile_limits_and_closed_descriptors_still_fail_closed() {
    use std::os::unix::process::CommandExt;
    let mut command = helper();
    command
        .args(["vata", "--protocol", "2", "read"])
        .stdout(Stdio::piped());
    // SAFETY: só chamadas async-signal-safe entre fork e exec.
    unsafe {
        command.pre_exec(|| {
            let tiny = libc::rlimit {
                rlim_cur: 1,
                rlim_max: 1,
            };
            libc::setrlimit(libc::RLIMIT_CPU, &tiny);
            libc::close(0);
            Ok(())
        });
    }
    let output = command.output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(String::from_utf8(output.stdout).unwrap(), ENVIRONMENT);
}
