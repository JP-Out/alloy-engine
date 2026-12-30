//! Acesso definitivo ao VATA PRO pelo auxiliar `setgid alloy-hid` (07.5).
//!
//! O aplicativo nunca abre o nó: executa o auxiliar instalado num caminho fixo
//! do root, com ambiente vazio, sem `stdin`, e lê uma linha JSON validada.
//! Sem o auxiliar instalado e com as permissões esperadas, a operação é
//! recusada (falha fechada, sem recair para o acesso direto).
//!
//! Cada escrita, antes de executar o auxiliar:
//! 1. toma a trava do dispositivo da raiz de segurança compartilhada;
//! 2. grava, sob a trava de registros, o bloqueio durável da conexão USB e o
//!    registro `pending` com a intenção e o estado anterior (sincronizados);
//! 3. executa a mudança uma única vez e grava o desfecho;
//! 4. remove o bloqueio só se o desfecho foi confirmado ou recusado antes de
//!    qualquer envio. Um desfecho não confirmado mantém a conexão bloqueada até
//!    a reconexão física; uma interrupção do aplicativo também.

use std::{
    ffi::CString,
    io::{self, Read},
    os::unix::fs::MetadataExt,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use alloy_core::vata::{
    control::{Intent, WriteResult},
    reading::{RawLighting, ReadFailure},
    wire::{self, Body, Response, WireRaw},
    writing::{Change, Fault, Refusal},
};

use crate::{
    inventory::vata::{Applied, ApplyJob, Outcome},
    platform::linux::safety::{
        HardwareSafety, RecordDir, Refusal as SafetyRefusal, VATA_RECOVERY, boot_id,
        process_channel,
    },
};

/// Caminho do auxiliar instalado pelo pacote (Stable).
pub(super) const PACKAGE_HELPER: &str = "/usr/lib/alloy-engine/alloy-hid-helper";
/// Caminho da instalação sem gerenciador de pacotes (REF-089): `/var/lib` é
/// gravável também onde `/usr` é só de leitura.
pub(super) const MANAGED_HELPER: &str = "/var/lib/alloy-engine/alloy-hid-helper";
/// Caminho da instalação de bancada do canal Dev.
pub(super) const BENCH_HELPER: &str = "/usr/local/lib/alloy-engine/alloy-hid-helper";
pub(super) const GROUP: &str = "alloy-hid";
/// Prazo do auxiliar: o dele (10 s) com folga. Depois disso, é encerrado.
const HELPER_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_OUTPUT: u64 = 16 * 1024;

pub(super) fn helper_path() -> &'static Path {
    Path::new(if process_channel() == "development" {
        BENCH_HELPER
    } else if crate::update::managed() {
        MANAGED_HELPER
    } else {
        PACKAGE_HELPER
    })
}

fn group_id(name: &str) -> Option<u32> {
    let name = CString::new(name).ok()?;
    let mut buffer = vec![0u8; 4096];
    // SAFETY: estrutura de dados simples; zero é um valor inicial válido.
    let mut group: libc::group = unsafe { std::mem::zeroed() };
    let mut result = std::ptr::null_mut();
    // SAFETY: ponteiros válidos e tamanho exato do buffer.
    let status = unsafe {
        libc::getgrnam_r(
            name.as_ptr(),
            &mut group,
            buffer.as_mut_ptr().cast(),
            buffer.len(),
            &mut result,
        )
    };
    (status == 0 && !result.is_null()).then_some(group.gr_gid)
}

/// O auxiliar e os diretórios acima dele pertencem ao root e não podem ser
/// alterados por outros; o binário é `setgid` do grupo `alloy-hid`.
pub(super) fn installed(path: &Path) -> bool {
    let Some(gid) = group_id(GROUP) else {
        return false;
    };
    installed_as(path, 0, gid)
}

pub(super) fn installed_as(path: &Path, owner: u32, gid: u32) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    let file = meta.is_file()
        && meta.uid() == owner
        && meta.gid() == gid
        && meta.mode() & 0o2000 != 0
        && meta.mode() & 0o4000 == 0
        && meta.mode() & 0o022 == 0
        && meta.mode() & 0o001 != 0;
    file && path.ancestors().skip(1).all(|dir| {
        std::fs::symlink_metadata(dir)
            .is_ok_and(|meta| meta.is_dir() && meta.uid() == owner && meta.mode() & 0o022 == 0)
    })
}

/// Executa o auxiliar e interpreta a sua linha. `None`: sem resultado válido
/// (encerrado, prazo, saída malformada).
pub(super) fn run(path: &Path, arguments: &[String], timeout: Duration) -> Option<Response> {
    let mut child = Command::new(path)
        .args(arguments)
        .env_clear()
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let stdout = child.stdout.take()?;
    let reader = std::thread::Builder::new()
        .name("alloy-vata-helper".into())
        .spawn(move || {
            let mut output = Vec::new();
            let _ = stdout.take(MAX_OUTPUT).read_to_end(&mut output);
            output
        })
        .ok();
    let deadline = Instant::now() + timeout;
    let finished = loop {
        match child.try_wait() {
            Ok(Some(_)) => break true,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break false;
            }
        }
    };
    let output = reader?.join().ok()?;
    finished.then(|| Response::parse(output.trim_ascii_end()))?
}

/// O token do auxiliar (`b<bus>d<dev>:<porta>:<maj>:<min>`) é o dispositivo
/// USB que o inventário observa agora em `usb` (mesma porta e endereço).
pub(super) fn same_unit(token: &str, usb: &Path) -> bool {
    let attribute = |name: &str| {
        std::fs::read_to_string(usb.join(name))
            .ok()
            .map(|value| value.trim().to_owned())
    };
    let (Some(port), Some(bus), Some(dev)) = (
        usb.file_name().and_then(|name| name.to_str()),
        attribute("busnum"),
        attribute("devnum"),
    ) else {
        return false;
    };
    let mut parts = token.split(':');
    parts.next() == Some(format!("b{bus}d{dev}").as_str()) && parts.next() == Some(port)
}

/// Leitura pelo auxiliar.
pub(super) fn read(path: &Path, usb: &Path) -> Outcome {
    if !installed(path) {
        return Outcome::Refused(Refusal::HelperUnavailable);
    }
    match run(path, &wire::read_arguments(), HELPER_TIMEOUT).map(|r| r.body) {
        Some(Body::Read { unit, raw, .. }) => match raw.decode() {
            Some(raw) if same_unit(&unit, usb) => Outcome::Fetched { raw, unit },
            Some(_) => Outcome::Read(Err(ReadFailure::Stale)),
            None => Outcome::Read(Err(ReadFailure::InvalidResponse)),
        },
        Some(Body::ReadFailed { reason }) => Outcome::Read(Err(reason)),
        Some(Body::Refused { reason }) => Outcome::Refused(reason),
        _ => Outcome::Read(Err(ReadFailure::Io)),
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// Publica um registro novo e sincronizado, sem substituir nenhum anterior.
pub(super) fn write_record(root: &RecordDir, mut value: serde_json::Value) -> io::Result<String> {
    let directory = root.private_child(VATA_RECOVERY)?;
    if let Some(fields) = value.as_object_mut() {
        fields.insert("version".into(), 1.into());
        fields.insert("operation".into(), "vata_lighting".into());
        fields.insert("channel".into(), process_channel().into());
        fields.insert("appVersion".into(), env!("CARGO_PKG_VERSION").into());
        fields.insert("boot".into(), boot_id().into());
        fields.insert("createdAtMs".into(), now_ms().into());
    }
    let mut bytes = serde_json::to_vec(&value)?;
    bytes.push(b'\n');
    let name = format!("{}.json", uuid::Uuid::new_v4());
    if !directory.publish(&name, &bytes, false)? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    Ok(name)
}

fn change_json(change: Change) -> serde_json::Value {
    serde_json::to_value(change).unwrap_or_default()
}

/// Registro `pending`: o que será pedido e o estado anterior (para uma
/// restauração manual, nunca automática).
pub(super) fn pending_record(job: &ApplyJob, usb_token: &str) -> serde_json::Value {
    serde_json::json!({
        "state": "pending",
        "request": serde_json::to_value(job.intent).unwrap_or_default(),
        "change": change_json(job.change),
        "stateDigest": job.state,
        "unit": job.unit,
        "usbToken": usb_token,
        "before": WireRaw::from(&job.before),
    })
}

/// Desfecho que resolve um `pending`.
pub(super) fn outcome_record(
    pending: &str,
    result: &WriteResult,
    after: Option<&RawLighting>,
) -> serde_json::Value {
    let (state, detail) = match result {
        WriteResult::Confirmed { .. } => ("confirmed", serde_json::Value::Null),
        WriteResult::Refused { reason, .. } => {
            ("refused", serde_json::to_value(reason).unwrap_or_default())
        }
        WriteResult::Unconfirmed { fault, .. } => (
            "unconfirmed",
            serde_json::to_value(fault).unwrap_or_default(),
        ),
    };
    serde_json::json!({
        "state": state,
        "resolves": pending,
        "detail": detail,
        "after": after.map(WireRaw::from),
    })
}

/// Executa a mudança pelo auxiliar com a trava, o bloqueio e os registros.
pub(super) fn apply(
    path: &Path,
    safety: Option<&HardwareSafety>,
    usb_token: &str,
    job: &ApplyJob,
) -> Applied {
    if !installed(path) {
        return refused(job.intent, Refusal::HelperUnavailable);
    }
    transact(safety, usb_token, job, |arguments| {
        run(path, arguments, HELPER_TIMEOUT)
    })
}

/// A transação durável em volta de uma única execução do auxiliar.
pub(super) fn transact(
    safety: Option<&HardwareSafety>,
    usb_token: &str,
    job: &ApplyJob,
    helper: impl FnOnce(&[String]) -> Option<Response>,
) -> Applied {
    let refused = |reason| refused(job.intent, reason);
    let Some(unit) = job.unit.as_deref().filter(|unit| wire::valid_unit(unit)) else {
        return refused(Refusal::Stale);
    };
    let Some(safety) = safety else {
        return refused(Refusal::SafetyUnavailable);
    };
    let _guard = match safety.acquire(usb_token) {
        Ok(guard) => guard,
        Err(SafetyRefusal::InUse(_)) => return refused(Refusal::InUse),
        Err(SafetyRefusal::Quarantined) => return refused(Refusal::Quarantined),
        Err(SafetyRefusal::Unavailable(_)) => return refused(Refusal::SafetyUnavailable),
    };
    let Some(root) = safety.root() else {
        return refused(Refusal::SafetyUnavailable);
    };
    let pending = match safety.arm(usb_token, || {
        super::a50_backup::block_usb(&root, usb_token)?;
        write_record(&root, pending_record(job, usb_token))
    }) {
        Ok(name) => name,
        Err(error) => {
            eprintln!("Registro da escrita do VATA não gravado: {error}");
            // Um bloqueio já gravado permanece: só pode bloquear.
            let _ = safety.settle(usb_token, None);
            return refused(Refusal::Record);
        }
    };
    let arguments = wire::arguments(unit, &job.state, job.change);
    let response = helper(&arguments).map(|response| response.body);
    let (result, after) = match response {
        // A confirmação vale só para a unidade pedida.
        Some(Body::Confirmed {
            unit: confirmed,
            after,
            ..
        }) if confirmed == unit => match after.decode() {
            Some(after) => (WriteResult::Confirmed { intent: job.intent }, Some(after)),
            None => (
                WriteResult::Unconfirmed {
                    intent: job.intent,
                    fault: Fault::Response,
                },
                None,
            ),
        },
        Some(Body::Refused { reason }) => (
            WriteResult::Refused {
                intent: job.intent,
                reason,
            },
            None,
        ),
        Some(Body::Unconfirmed { fault, after, .. }) => (
            WriteResult::Unconfirmed {
                intent: job.intent,
                fault,
            },
            after.and_then(|after| after.decode()),
        ),
        // Sem resposta válida, a escrita pode ter acontecido.
        _ => (
            WriteResult::Unconfirmed {
                intent: job.intent,
                fault: Fault::Interrupted,
            },
            None,
        ),
    };
    let recorded = write_record(&root, outcome_record(&pending, &result, after.as_ref()))
        .inspect_err(|error| eprintln!("Desfecho da escrita do VATA não gravado: {error}"))
        .is_ok();
    // O auxiliar mantém o próprio bloqueio da conexão (escrita anterior sem
    // desfecho, inclusive de outra invocação): o aplicativo passa a refleti-lo.
    let clean = recorded
        && !matches!(
            result,
            WriteResult::Unconfirmed { .. }
                | WriteResult::Refused {
                    reason: Refusal::Quarantined,
                    ..
                }
        );
    let lift = || super::a50_backup::unblock_usb(&root, usb_token);
    let lifted = safety
        .settle(
            usb_token,
            clean.then_some(&lift as &dyn Fn() -> io::Result<()>),
        )
        .inspect_err(|error| eprintln!("Bloqueio do VATA não removido: {error}"))
        .is_ok();
    Applied {
        quarantined: !(clean && lifted),
        after: after.map(|after| (after, Some(unit.to_owned()))),
        result,
    }
}

/// Mudança no transporte falso da evidência de bancada (Dev, rotulada como
/// simulação). Nenhum nó é aberto e nenhum registro físico é gravado.
pub(super) fn apply_fixture(
    device: &mut alloy_core::vata::fixture::BenchDevice,
    job: &ApplyJob,
) -> Applied {
    use alloy_core::vata::writing::{Outcome as WriteOutcome, apply};
    match apply(device, &job.state, job.change, &mut |pause| {
        std::thread::sleep(pause)
    }) {
        WriteOutcome::Confirmed { after, .. } => Applied {
            result: WriteResult::Confirmed { intent: job.intent },
            after: Some((after, None)),
            quarantined: false,
        },
        WriteOutcome::Refused { reason } => Applied {
            result: WriteResult::Refused {
                intent: job.intent,
                reason,
            },
            after: None,
            quarantined: false,
        },
        WriteOutcome::Unconfirmed { fault, after, .. } => Applied {
            result: WriteResult::Unconfirmed {
                intent: job.intent,
                fault,
            },
            after: after.map(|after| (after, None)),
            quarantined: true,
        },
    }
}

pub(super) fn refused(intent: Intent, reason: Refusal) -> Applied {
    Applied {
        result: WriteResult::Refused { intent, reason },
        after: None,
        quarantined: false,
    }
}

/// Intenção recusada pelo próprio escritor (modo sem escrita).
pub(super) fn not_permitted(intent: Intent) -> Applied {
    Applied {
        result: WriteResult::Refused {
            intent,
            reason: Refusal::NotPermitted,
        },
        after: None,
        quarantined: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::vata::ReadKey;
    use crate::platform::linux::safety::{STABLE_IDENTIFIER, test_safety};
    use alloy_core::{
        safety::{PhysicalSafety, ReleaseChannel},
        vata::{
            fixture::BenchDevice,
            reading::read_raw,
            writing::{Outcome as WriteOutcome, apply as write, state_digest},
        },
    };
    use std::cell::Cell;

    const USB: &str = "3:5:21:4242";
    const UNIT: &str = "b3d5:3-2:241:0";

    fn job(change: Change, intent: Intent) -> ApplyJob {
        let before = read_raw(&mut BenchDevice::spectrum()).unwrap();
        ApplyJob {
            key: ReadKey {
                id: alloy_core::DeviceId::from_verified_key("fixture").unwrap(),
                generation: 1,
                hid_generation: 1,
            },
            intent,
            change,
            state: state_digest(&before),
            unit: Some(UNIT.into()),
            before,
        }
    }

    fn brightness() -> ApplyJob {
        job(
            Change::Brightness { value: 4 },
            Intent::Brightness { value: 4 },
        )
    }

    /// O auxiliar simulado pelo transporte falso: mesma resposta do binário.
    fn simulated(device: &mut BenchDevice, arguments: &[String]) -> Option<Response> {
        let state = arguments[arguments.iter().position(|a| a == "--state")? + 1].clone();
        let change = match (arguments[8].as_str(), arguments[9].as_str()) {
            ("brightness", value) => Change::Brightness {
                value: value.parse().ok()?,
            },
            _ => return None,
        };
        let outcome = write(device, &state, change, &mut |_| {});
        Some(Response::of_outcome(UNIT, &outcome))
    }

    fn records(safety: &HardwareSafety) -> Vec<serde_json::Value> {
        let Some(directory) = safety.root().unwrap().child(VATA_RECOVERY).unwrap() else {
            return Vec::new();
        };
        let mut names = directory.names().unwrap();
        names.sort();
        names
            .iter()
            .map(|name| serde_json::from_slice(&directory.read(name, 1 << 16).unwrap()).unwrap())
            .collect()
    }

    fn states(records: &[serde_json::Value]) -> Vec<String> {
        let mut states: Vec<_> = records
            .iter()
            .map(|record| record["state"].as_str().unwrap().to_owned())
            .collect();
        states.sort();
        states
    }

    fn ready(dir: &Path) -> HardwareSafety {
        let safety = test_safety(
            dir,
            ReleaseChannel::Development,
            "com.alloyengine.desktop.dev",
        );
        assert_eq!(safety.prepare(), PhysicalSafety::Ready);
        safety
    }

    #[test]
    fn a_confirmed_write_records_intent_and_outcome_and_lifts_the_block() {
        let dir = tempfile::tempdir().unwrap();
        let safety = ready(dir.path());
        let mut device = BenchDevice::spectrum();
        let seen = std::cell::RefCell::new(Vec::new());
        let applied = transact(Some(&safety), USB, &brightness(), |arguments| {
            // O bloqueio e o registro pendente existem antes da execução.
            let pending = records(&safety);
            assert_eq!(states(&pending), ["pending"]);
            assert_eq!(pending[0]["operation"], "vata_lighting");
            assert_eq!(pending[0]["usbToken"], USB);
            let before = pending[0]["before"]["records"][0].as_str().unwrap();
            assert!(before.starts_with("040503ff00ff0000"), "{before}");
            seen.borrow_mut().extend_from_slice(arguments);
            simulated(&mut device, arguments)
        });
        assert_eq!(
            applied.result,
            WriteResult::Confirmed {
                intent: Intent::Brightness { value: 4 }
            }
        );
        assert!(!applied.quarantined);
        assert_eq!(applied.after.as_ref().unwrap().0.records[0][1], 4);
        let arguments = seen.into_inner();
        assert_eq!(
            &arguments[..5],
            ["vata", "--protocol", "2", "apply", "--unit"]
        );
        assert_eq!(&arguments[8..], ["brightness", "4"]);
        assert_eq!(states(&records(&safety)), ["confirmed", "pending"]);
        // O bloqueio foi removido: a unidade pode ser operada de novo.
        assert!(safety.acquire(USB).is_ok());
    }

    #[test]
    fn an_unconfirmed_or_interrupted_write_keeps_the_connection_blocked() {
        for response in [
            None,
            Some(Response::new(Body::Unconfirmed {
                unit: UNIT.into(),
                fault: Fault::Readback,
                before: WireRaw::from(&brightness().before),
                after: None,
            })),
            // Confirmação de outra unidade não confirma nada.
            Some(Response::new(Body::Confirmed {
                unit: "b3d6:3-2:241:0".into(),
                state: brightness().state,
                before: WireRaw::from(&brightness().before),
                after: WireRaw::from(&brightness().before),
            })),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let safety = ready(dir.path());
            let applied = transact(Some(&safety), USB, &brightness(), |_| response.clone());
            assert!(
                matches!(applied.result, WriteResult::Unconfirmed { .. }),
                "{response:?}"
            );
            assert!(applied.quarantined);
            assert_eq!(states(&records(&safety)), ["pending", "unconfirmed"]);
            assert!(matches!(
                safety.acquire(USB),
                Err(crate::platform::linux::safety::Refusal::Quarantined)
            ));
        }
    }

    #[test]
    fn a_refusal_of_the_helper_lifts_the_block_and_nothing_is_retried() {
        let dir = tempfile::tempdir().unwrap();
        let safety = ready(dir.path());
        let calls = Cell::new(0);
        let applied = transact(Some(&safety), USB, &brightness(), |_| {
            calls.set(calls.get() + 1);
            Some(Response::new(Body::Refused {
                reason: Refusal::RateLimited,
            }))
        });
        assert_eq!(calls.get(), 1);
        assert_eq!(
            applied.result,
            WriteResult::Refused {
                intent: Intent::Brightness { value: 4 },
                reason: Refusal::RateLimited
            }
        );
        assert!(!applied.quarantined);
        assert_eq!(states(&records(&safety)), ["pending", "refused"]);
        assert!(safety.acquire(USB).is_ok());
    }

    #[test]
    fn a_connection_blocked_by_the_helper_is_quarantined_in_the_app_too() {
        let dir = tempfile::tempdir().unwrap();
        let safety = ready(dir.path());
        let applied = transact(Some(&safety), USB, &brightness(), |_| {
            Some(Response::new(Body::Refused {
                reason: Refusal::Quarantined,
            }))
        });
        assert_eq!(
            applied.result,
            WriteResult::Refused {
                intent: Intent::Brightness { value: 4 },
                reason: Refusal::Quarantined
            }
        );
        assert!(applied.quarantined);
        assert!(matches!(
            safety.acquire(USB),
            Err(crate::platform::linux::safety::Refusal::Quarantined)
        ));
    }

    #[test]
    fn nothing_runs_without_safety_unit_lock_or_a_clean_connection() {
        let never =
            |_: &[String]| -> Option<Response> { panic!("o auxiliar não pode ser executado") };
        let refusal = |applied: Applied| match applied.result {
            WriteResult::Refused { reason, .. } => reason,
            other => panic!("{other:?}"),
        };
        assert_eq!(
            refusal(transact(None, USB, &brightness(), never)),
            Refusal::SafetyUnavailable
        );
        let dir = tempfile::tempdir().unwrap();
        let safety = ready(dir.path());
        let mut without_unit = brightness();
        without_unit.unit = None;
        assert_eq!(
            refusal(transact(Some(&safety), USB, &without_unit, never)),
            Refusal::Stale
        );
        // Stable e Dev se excluem pela trava do dispositivo.
        let stable = test_safety(dir.path(), ReleaseChannel::Stable, STABLE_IDENTIFIER);
        assert_eq!(stable.prepare(), PhysicalSafety::Ready);
        let held = stable.acquire(USB).unwrap();
        assert_eq!(
            refusal(transact(Some(&safety), USB, &brightness(), never)),
            Refusal::InUse
        );
        drop(held);
        // Uma escrita não confirmada bloqueia as seguintes até a reconexão.
        let _ = transact(Some(&safety), USB, &brightness(), |_| None);
        assert_eq!(
            refusal(transact(Some(&safety), USB, &brightness(), never)),
            Refusal::Quarantined
        );
        assert!(records(&safety).len() == 2);
    }

    #[test]
    fn the_fixture_writer_follows_the_same_outcomes() {
        let mut device = BenchDevice::spectrum();
        let applied = apply_fixture(&mut device, &brightness());
        assert!(matches!(applied.result, WriteResult::Confirmed { .. }));
        // O estado mudou: a mesma intenção, sobre o digest antigo, é recusada.
        let stale = apply_fixture(&mut device, &brightness());
        assert_eq!(
            stale.result,
            WriteResult::Refused {
                intent: Intent::Brightness { value: 4 },
                reason: Refusal::Stale
            }
        );
        let mut failing = BenchDevice::spectrum();
        failing.inject(0x02, 0, alloy_core::vata::fixture::Inject::Timeout);
        let applied = apply_fixture(&mut failing, &brightness());
        assert!(applied.quarantined);
        let _ = WriteOutcome::Refused {
            reason: Refusal::Stale,
        };
    }

    #[test]
    fn only_a_root_owned_setgid_helper_outside_writable_directories_is_used() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let helper = dir.path().join("alloy-hid-helper");
        std::fs::write(&helper, "#!/bin/sh\n").unwrap();
        let meta = std::fs::metadata(&helper).unwrap();
        let (uid, gid) = (meta.uid(), meta.gid());
        for mode in [0o755, 0o2775, 0o6755, 0o2757] {
            std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(mode)).unwrap();
            assert!(!installed_as(&helper, uid, gid), "{mode:o}");
        }
        // Bits corretos, mas o diretório temporário fica sob /tmp (gravável).
        std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o2755)).unwrap();
        assert!(!installed_as(&helper, uid, gid));
        assert!(!installed(Path::new("/nonexistent/alloy-hid-helper")));
        assert!(matches!(
            read(
                Path::new("/nonexistent/alloy-hid-helper"),
                Path::new("/nonexistent")
            ),
            Outcome::Refused(Refusal::HelperUnavailable)
        ));
    }

    #[test]
    fn the_helper_runs_without_environment_and_within_its_deadline() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let script = |name: &str, body: &str| {
            let path = dir.path().join(name);
            std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
            path
        };
        assert!(std::env::var_os("HOME").is_some());
        let refused = r#"{"version":2,"result":"refused","reason":"no_session"}"#;
        // Ambiente vazio: só responde se nenhuma variável chegou ao processo.
        let clean = script(
            "clean",
            &format!("[ -z \"$HOME$USER$LD_PRELOAD$ALLOY_VATA_WRITE\" ] && echo '{refused}'"),
        );
        assert_eq!(
            run(&clean, &[], Duration::from_secs(5)).map(|r| r.body),
            Some(Body::Refused {
                reason: Refusal::NoSession
            })
        );
        let slow = script("slow", "exec /usr/bin/sleep 30");
        let started = Instant::now();
        assert_eq!(run(&slow, &[], Duration::from_millis(200)), None);
        assert!(started.elapsed() < Duration::from_secs(5));
        let garbage = script("garbage", "echo '{\"version\":2}'");
        assert_eq!(run(&garbage, &[], Duration::from_secs(5)), None);
    }

    #[test]
    fn the_unit_token_must_match_the_observed_usb_device() {
        let dir = tempfile::tempdir().unwrap();
        let usb = dir.path().join("3-2");
        std::fs::create_dir(&usb).unwrap();
        std::fs::write(usb.join("busnum"), "3\n").unwrap();
        std::fs::write(usb.join("devnum"), "5\n").unwrap();
        assert!(same_unit(UNIT, &usb));
        assert!(!same_unit("b3d6:3-2:241:0", &usb));
        assert!(!same_unit("b3d5:3-1:241:0", &usb));
        assert!(!same_unit(UNIT, &dir.path().join("missing")));
    }
}
