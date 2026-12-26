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
use sha2::{Digest, Sha256};
use store::{Admission, Expect, History, Kind, Store, StoreError};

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
        Change::Direction { choice } => format!("direction={:02x}", choice.raw()),
        Change::Color { r, g, b } => format!("color={r:02x}{g:02x}{b:02x}"),
        Change::Palette { position } => format!("palette={position}"),
        // Só o resumo: as cores estão no registro do aplicativo.
        Change::Keys { colors } => {
            let digest = Sha256::digest(colors.text());
            let short: String = digest[..8].iter().map(|b| format!("{b:02x}")).collect();
            format!("keys={short}")
        }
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
    let connection = unit.connection();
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
            if history.blocks(&connection) {
                let _ = store.journal(&format!(
                    "{now} uid={} op={} result=quarantined",
                    identity.uid,
                    describe(change)
                ));
                return refuse(Refusal::Quarantined);
            }
            if expected != token {
                return refuse(Refusal::Stale);
            }
            if started.elapsed() + TRANSACTION_BUDGET > DEADLINE {
                return refuse(Refusal::Busy);
            }
            let outcome = guarded(
                &mut store,
                &mut history,
                &connection,
                identity.uid,
                &state,
                change,
                || {
                    writing::apply(&mut hidraw, &state, change, &mut |pause| {
                        std::thread::sleep(pause)
                    })
                },
            );
            match outcome {
                Ok(outcome) => Response::of_outcome(&token, &outcome),
                Err(reason) => refuse(reason),
            }
        }
    }
}

/// Uma transação de escrita sob o bloqueio da conexão.
///
/// O bloqueio vale para a conexão USB (`connection`), não para o nó hidraw,
/// e sobrevive a uma reenumeração do nó sem desconexão física. O bloqueio e a
/// intenção são gravados antes de qualquer envio; se um dos dois falhar, nada
/// é enviado. O bloqueio só sai com um desfecho confirmado ou recusado (a
/// recusa de `writing::apply` acontece antes do primeiro envio) **e
/// registrado no diário**. Um desfecho não confirmado, uma invocação
/// interrompida, uma falha ao registrar o desfecho ou ao gravar a liberação
/// mantêm a conexão bloqueada: falha fechada, independente de o aplicativo ter
/// gravado os próprios registros.
fn guarded(
    store: &mut Store,
    history: &mut History,
    connection: &str,
    uid: u32,
    state: &str,
    change: Change,
    apply: impl FnOnce() -> Outcome,
) -> Result<Outcome, Refusal> {
    let op = describe(change);
    let now = now_ms();
    history.blocked = Some(connection.to_owned());
    if store.save(history).is_err() {
        return Err(Refusal::Environment);
    }
    // Intenção registrada antes de qualquer envio modificador.
    if store
        .journal(&format!(
            "{now} uid={uid} op={op} phase=intent state={}",
            short(state)
        ))
        .is_err()
    {
        history.blocked = None;
        let _ = store.save(history);
        return Err(Refusal::Environment);
    }
    let outcome = apply();
    let result = match &outcome {
        Outcome::Confirmed { after, .. } => {
            format!("confirmed after={}", short(&writing::state_digest(after)))
        }
        Outcome::Refused { reason } => format!("refused reason={reason:?}"),
        Outcome::Unconfirmed { fault, after, .. } => format!(
            "unconfirmed fault={fault:?} after={} blocked",
            after
                .as_ref()
                .map_or("none".to_owned(), |after| short(&writing::state_digest(
                    after
                ))
                .to_owned())
        ),
    };
    // Sem o desfecho no diário, a conexão continua bloqueada: liberar sem
    // registro apagaria a única prova de que a transação terminou.
    let recorded = store
        .journal(&format!(
            "{} uid={uid} op={op} phase=result {result}",
            now_ms()
        ))
        .is_ok();
    if recorded && !matches!(outcome, Outcome::Unconfirmed { .. }) {
        history.blocked = None;
        if store.save(history).is_err() {
            let _ = store.journal(&format!("{} uid={uid} op={op} release=failed", now_ms()));
        }
    }
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_core::vata::fixture::{BenchDevice, Inject};
    use store::tests::{installed, me};

    const CONNECTION: &str = "b3d7:3-3";

    fn on_disk(dir: &Path) -> History {
        let text = std::fs::read_to_string(dir.join(store::STATE)).unwrap();
        History::parse(&text, u64::MAX).unwrap()
    }

    fn attempt(dir: &Path, device: &mut BenchDevice, value: u8) -> Result<Outcome, Refusal> {
        attempt_with(dir, device, value, |_| {})
    }

    /// Como em `main`: recusa sem envio se a conexão estiver bloqueada;
    /// `during` roda depois do envio e antes do registro do desfecho.
    fn attempt_with(
        dir: &Path,
        device: &mut BenchDevice,
        value: u8,
        during: impl FnOnce(&Path),
    ) -> Result<Outcome, Refusal> {
        let state = writing::state_digest(&read_raw(device).unwrap());
        let mut store = Store::open(dir, me(), Duration::ZERO).unwrap();
        let mut history = store.history(now_ms()).unwrap();
        if history.blocks(CONNECTION) {
            return Err(Refusal::Quarantined);
        }
        guarded(
            &mut store,
            &mut history,
            CONNECTION,
            1000,
            &state,
            Change::Brightness { value },
            || {
                // O bloqueio já está gravado quando o primeiro envio acontece.
                assert!(on_disk(dir).blocks(CONNECTION));
                let outcome =
                    writing::apply(device, &state, Change::Brightness { value }, &mut |_| {});
                during(dir);
                outcome
            },
        )
    }

    fn modifying(device: &BenchDevice) -> usize {
        device
            .log
            .iter()
            .filter(|report| matches!(report[3], 0x01 | 0x06 | 0x02))
            .count()
    }

    #[test]
    fn confirmed_and_refused_writes_release_the_connection() {
        let dir = installed();
        let mut device = BenchDevice::solid();
        assert!(matches!(
            attempt(dir.path(), &mut device, 4),
            Ok(Outcome::Confirmed { .. })
        ));
        assert_eq!(on_disk(dir.path()).blocked, None);
        // Recusa do núcleo: nada foi enviado e a conexão segue livre.
        assert!(matches!(
            attempt(dir.path(), &mut device, 4),
            Ok(Outcome::Refused {
                reason: Refusal::NoChange
            })
        ));
        assert_eq!(on_disk(dir.path()).blocked, None);
        assert!(matches!(
            attempt(dir.path(), &mut device, 5),
            Ok(Outcome::Confirmed { .. })
        ));
    }

    #[test]
    fn an_unconfirmed_write_blocks_any_later_direct_invocation() {
        let dir = installed();
        let mut device = BenchDevice::solid();
        device.inject(6, 0, Inject::Ignore);
        assert!(matches!(
            attempt(dir.path(), &mut device, 4),
            Ok(Outcome::Unconfirmed { .. })
        ));
        assert!(on_disk(dir.path()).blocks(CONNECTION));
        // Nova invocação, sem nenhum registro do aplicativo: recusada sem envio.
        let sent = modifying(&device);
        assert_eq!(
            attempt(dir.path(), &mut device, 4).unwrap_err(),
            Refusal::Quarantined
        );
        assert_eq!(modifying(&device), sent, "nenhum relatório modificador");
        // O nó hidraw não faz parte da chave: reenumerado, segue bloqueado.
        assert_eq!(on_disk(dir.path()).blocked.as_deref(), Some(CONNECTION));
        // Outra conexão (a reconexão muda o endereço) não herda o bloqueio.
        assert!(!on_disk(dir.path()).blocks("b3d8:3-3"));
        assert!(!on_disk(dir.path()).blocks("b3d7:3-3.1"));
    }

    #[test]
    fn a_block_from_the_previous_format_still_covers_its_connection() {
        // Bloqueio gravado por um auxiliar anterior, com o nó no token.
        let mut history = History {
            blocked: Some("b3d7:3-3:243:1".to_owned()),
            ..History::default()
        };
        assert!(history.blocks(CONNECTION));
        assert!(!history.blocks("b3d7:3-3.1"));
        assert!(!history.blocks("b3d8:3-3"));
        history.blocked = Some(CONNECTION.to_owned());
        assert!(history.blocks(CONNECTION));
        assert!(!history.blocks("b3d7:3"));
    }

    #[test]
    fn an_outcome_that_cannot_be_journaled_keeps_the_connection_blocked() {
        let dir = installed();
        let mut device = BenchDevice::solid();
        // O diário passa do limite depois do envio: o desfecho não é gravado.
        let outcome = attempt_with(dir.path(), &mut device, 4, |dir| {
            let oversized = "x".repeat(store::MAX_JOURNAL as usize + 1);
            std::fs::write(dir.join(store::JOURNAL), oversized).unwrap();
        });
        // A escrita em si foi confirmada, mas o bloqueio não é liberado.
        assert!(matches!(outcome, Ok(Outcome::Confirmed { .. })));
        assert!(on_disk(dir.path()).blocks(CONNECTION));
        let sent = modifying(&device);
        assert_eq!(
            attempt(dir.path(), &mut device, 5).unwrap_err(),
            Refusal::Quarantined
        );
        assert_eq!(modifying(&device), sent, "nenhum relatório modificador");
    }

    #[test]
    fn an_interrupted_write_keeps_the_connection_blocked() {
        let dir = installed();
        let mut device = BenchDevice::solid();
        let state = writing::state_digest(&read_raw(&mut device).unwrap());
        let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut store = Store::open(dir.path(), me(), Duration::ZERO).unwrap();
            let mut history = store.history(now_ms()).unwrap();
            let _ = guarded(
                &mut store,
                &mut history,
                CONNECTION,
                1000,
                &state,
                Change::Brightness { value: 4 },
                || panic!("invocação interrompida no meio da transação"),
            );
        }));
        assert!(interrupted.is_err());
        assert!(on_disk(dir.path()).blocks(CONNECTION));
        let journal = std::fs::read_to_string(dir.path().join(store::JOURNAL)).unwrap();
        assert!(journal.contains("phase=intent"));
        assert!(!journal.contains("phase=result"));
    }
}
