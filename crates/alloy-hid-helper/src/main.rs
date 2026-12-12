//! `alloy-hid-helper`: auxiliar `setgid alloy-hid` do Alloy Engine (Etapa 07.5).
//!
//! Único programa com acesso ao `hidraw` da interface 01 do Redragon VATA PRO
//! (regra udev `root:alloy-hid 0660`, sem `uaccess`). Executa só operações
//! semânticas (`vata read` e `vata apply`), valida tudo de forma independente
//! de quem o invoca, escreve uma linha JSON e termina. Nunca roda como root,
//! nunca entrega o descritor do dispositivo, nunca examina nem encaminha
//! relatórios de digitação e falha fechada em qualquer divergência.
//!
//! Modelo de ameaças: qualquer processo de qualquer usuário pode executá-lo,
//! com argumentos, ambiente, descritores herdados, limites de recursos e sinais
//! arbitrários. O processo `setgid` não é depurável pelo usuário (o kernel o
//! marca como não "dumpable") e o glibc ignora `LD_PRELOAD` e afins (modo
//! seguro). O auxiliar não lê nenhuma variável de ambiente.

mod args;
mod device;
mod harden;
mod session;
mod store;

use std::{
    ffi::OsString,
    io::Write,
    path::Path,
    process::ExitCode,
    time::{Duration, Instant},
};

use alloy_core::vata::{
    reading::read_raw,
    wire::{Body, Response},
    writing::{self, Change, Outcome, Refusal},
};

use args::Command;
use store::{Admission, Expect, Kind, Store, StoreError};

/// Prazo total de uma invocação.
const DEADLINE: Duration = Duration::from_secs(10);
/// Tempo mínimo restante para começar uma transação de escrita.
const TRANSACTION_BUDGET: Duration = Duration::from_secs(4);
/// Espera máxima pela trava de outra invocação.
const LOCK_WAIT: Duration = Duration::from_secs(2);

fn emit(response: &Response) -> ExitCode {
    let code = match &response.body {
        Body::Read { .. } | Body::Confirmed { .. } => 0,
        Body::ReadFailed { .. } | Body::Refused { .. } => 1,
        Body::Unconfirmed { .. } => 3,
    };
    if let Ok(mut line) = serde_json::to_vec(response) {
        line.push(b'\n');
        let _ = std::io::stdout().lock().write_all(&line);
    }
    ExitCode::from(code)
}

fn refuse(reason: Refusal) -> Response {
    Response::new(Body::Refused { reason })
}

fn now_ms() -> u64 {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: ponteiro válido para um timespec.
    unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut time) };
    (time.tv_sec as u64) * 1000 + (time.tv_nsec as u64) / 1_000_000
}

fn short(digest: &str) -> &str {
    &digest[..digest.len().min(16)]
}

fn describe(change: Change) -> String {
    match change {
        Change::Effect { id } => format!("effect={id}"),
        Change::Brightness { value } => format!("brightness={value}"),
        Change::Speed { value } => format!("speed={value}"),
        Change::Color { r, g, b } => format!("color={r:02x}{g:02x}{b:02x}"),
    }
}

fn main() -> ExitCode {
    // Um pânico nunca imprime nada (sem backtrace, sem variáveis de ambiente).
    std::panic::set_hook(Box::new(|_| std::process::abort()));
    let started = Instant::now();
    let identity = match harden::process() {
        Ok(identity) => identity,
        Err(()) => return emit(&refuse(Refusal::Environment)),
    };
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    let Some(command) = args::parse(&arguments) else {
        return emit(&refuse(Refusal::Usage));
    };
    emit(&run(&identity, command, started))
}

fn run(identity: &harden::Identity, command: Command, started: Instant) -> Response {
    if !session::active_local(Path::new(session::SESSIONS), identity.uid, 0) {
        return refuse(Refusal::NoSession);
    }
    let expect = Expect {
        uid: 0,
        gid: identity.gid,
    };
    let mut store = match Store::open(Path::new(store::DIRECTORY), expect, LOCK_WAIT) {
        Ok(store) => store,
        Err(StoreError::Busy) => return refuse(Refusal::Busy),
        Err(_) => return refuse(Refusal::Environment),
    };
    let kind = match command {
        Command::Read => Kind::Read,
        Command::Apply { .. } => Kind::Write,
    };
    // Limites: o início é registrado antes de qualquer acesso ao dispositivo,
    // então interromper a invocação não devolve a cota.
    let now = now_ms();
    let Ok(mut history) = store.history(now) else {
        return refuse(Refusal::Environment);
    };
    match history.admit(kind, now) {
        Admission::Now => {}
        Admission::After(wait) => std::thread::sleep(Duration::from_millis(wait)),
        Admission::Refuse => {
            let _ = store.journal(&format!(
                "{now} uid={} op={kind:?} result=rate_limited",
                identity.uid
            ));
            return refuse(Refusal::RateLimited);
        }
    }
    let now = now_ms();
    history.record(kind, now);
    if store.save(&history).is_err() {
        return refuse(Refusal::Environment);
    }

    let roots = device::Roots::default();
    let unit = match device::discover(&roots) {
        Ok(unit) => unit,
        Err(reason) => return refuse(reason),
    };
    let mut hidraw = match device::open(&roots, &unit) {
        Ok(hidraw) => hidraw,
        Err(reason) => return refuse(reason),
    };
    let token = unit.token();
    match command {
        Command::Read => match read_raw(&mut hidraw) {
            Ok(raw) => {
                let state = writing::state_digest(&raw);
                let _ = store.journal(&format!(
                    "{now} uid={} op=read result=read state={}",
                    identity.uid,
                    short(&state)
                ));
                Response::new(Body::Read {
                    unit: token,
                    state,
                    raw: (&raw).into(),
                })
            }
            Err(reason) => {
                let _ = store.journal(&format!(
                    "{now} uid={} op=read result=read_failed",
                    identity.uid
                ));
                Response::new(Body::ReadFailed { reason })
            }
        },
        Command::Apply {
            unit: expected,
            state,
            change,
        } => {
            if expected != token {
                return refuse(Refusal::Stale);
            }
            if started.elapsed() + TRANSACTION_BUDGET > DEADLINE {
                return refuse(Refusal::Busy);
            }
            let op = describe(change);
            // Intenção registrada antes de qualquer envio modificador.
            if store
                .journal(&format!(
                    "{now} uid={} op={op} phase=intent state={}",
                    identity.uid,
                    short(&state)
                ))
                .is_err()
            {
                return refuse(Refusal::Environment);
            }
            let outcome = writing::apply(&mut hidraw, &state, change, &mut |pause| {
                std::thread::sleep(pause)
            });
            let result = match &outcome {
                Outcome::Confirmed { after, .. } => {
                    format!("confirmed after={}", short(&writing::state_digest(after)))
                }
                Outcome::Refused { reason } => format!("refused reason={reason:?}"),
                Outcome::Unconfirmed { fault, after, .. } => format!(
                    "unconfirmed fault={fault:?} after={}",
                    after.as_ref().map_or("none".to_owned(), |after| short(
                        &writing::state_digest(after)
                    )
                    .to_owned())
                ),
            };
            let _ = store.journal(&format!(
                "{} uid={} op={op} phase=result {result}",
                now_ms(),
                identity.uid
            ));
            Response::of_outcome(&token, &outcome)
        }
    }
}
