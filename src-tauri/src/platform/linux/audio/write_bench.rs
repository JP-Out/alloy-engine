//! Gate C/D bench, compiled only into the opted-in Linux tests.

use std::{
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use crate::inventory::Inventory;
use alloy_core::{
    AudioRole, DeviceModel,
    astro::audio::{PairOutcome, RouteReading, apply_pair, mix_gains, peak, same_gains},
};

use super::{
    write_props::Effect,
    writer::{AudioPair, AudioTarget, Sender},
};

fn find(inventory: &Inventory, role: AudioRole) -> Option<AudioTarget> {
    let state = inventory.snapshot();
    let mut devices = state.devices.iter().filter(|item| {
        item.model == DeviceModel::AstroA50Gen4PcXbox
            && item.recognition == alloy_core::Recognition::Recognized
            && item.connection == alloy_core::ConnectionState::Connected
    });
    let device = devices.next()?;
    if devices.next().is_some() {
        return None;
    }
    let levels = inventory.audio().levels;
    let reading = levels.iter().find(|reading| {
        reading.id == device.id
            && reading.generation == device.generation
            && reading.route.role == role
    })?;
    let route = &reading.route;
    Some(AudioTarget {
        id: device.id.clone(),
        generation: device.generation,
        role,
        observed: RouteReading {
            instance: route.instance,
            revision: route.revision,
            gains: route.channels.clone()?,
            muted: route.muted?,
        },
        last_nonzero: reading.last_nonzero.clone(),
        require_idle: true,
    })
}

fn ready(inventory: &Inventory, role: AudioRole) -> AudioTarget {
    let deadline = Instant::now() + Duration::from_secs(7);
    let mut stable = None::<(AudioTarget, Instant)>;
    loop {
        if let Some(target) = find(inventory, role) {
            if let Some((expected, since)) = &stable
                && target.id == expected.id
                && target.generation == expected.generation
                && target.observed == expected.observed
            {
                if since.elapsed() >= Duration::from_millis(200) {
                    return target;
                }
            } else {
                stable = Some((target, Instant::now()));
            }
        } else {
            stable = None;
        }
        assert!(
            Instant::now() < deadline,
            "rota verificada sem leitura estável: {role:?}"
        );
        thread::sleep(Duration::from_millis(40));
    }
}

fn reversible(
    inventory: &Inventory,
    sender: &Sender,
    before: AudioTarget,
    peer: Option<AudioTarget>,
    change: Effect,
    restore: Effect,
) {
    println!(
        "Estado inicial {:?}: ganhos {:?}, mute {}",
        before.role, before.observed.gains, before.observed.muted
    );
    let started = Instant::now();
    let changed = sender
        .set_checked(
            before.clone(),
            peer.clone(),
            change.clone(),
            started + Duration::from_millis(500),
            || true,
        )
        .expect(
            "escrita não confirmada; interromper e verificar estado local antes de nova intenção",
        );
    let change_ms = started.elapsed().as_millis();
    let after = find(inventory, before.role).expect("contexto ausente depois da alteração");
    assert_eq!(after.id, before.id);
    assert_eq!(after.generation, before.generation);
    assert_eq!(
        after.observed, changed,
        "alteração externa; restauração bloqueada"
    );
    let started = Instant::now();
    let recovered = sender
        .set_checked(
            after,
            peer,
            restore,
            started + Duration::from_millis(500),
            || true,
        )
        .expect("restauração não confirmada; não repetir");
    assert!(change.confirmed(&before.observed, &changed));
    assert_eq!(recovered.instance, before.observed.instance);
    assert_eq!(recovered.muted, before.observed.muted);
    assert!(same_gains(&recovered.gains, &before.observed.gains));
    println!(
        "{:?}: confirmação em {change_ms} ms, restauração em {} ms, {} canais, mute e ganho originais confirmados",
        before.role,
        started.elapsed().as_millis(),
        recovered.gains.len()
    );
}

fn lower_one_point(before: &AudioTarget) -> Effect {
    let maximum = peak(&before.observed.gains);
    assert!(
        (0.10..=1.0).contains(&maximum),
        "ganho original fora da faixa segura de ensaio"
    );
    let ratio = (maximum - 0.01) / maximum;
    Effect::Gains(
        before
            .observed
            .gains
            .iter()
            .map(|gain| gain * ratio)
            .collect(),
    )
}

#[test]
#[ignore = "Gate C: modifica ganho físico de Game e Chat temporariamente"]
fn authorized_astro_pipewire_outputs() {
    assert_eq!(
        std::env::var("ALLOY_ASTRO_PIPEWIRE_BENCH").as_deref(),
        Ok("approved-c")
    );
    assert_ne!(rustix::process::geteuid().as_raw(), 0);
    let inventory = Inventory::new(None, true, None);
    let sender = inventory.audio_writer().expect("observador indisponível");
    ready(&inventory, AudioRole::GamePlayback);
    ready(&inventory, AudioRole::ChatPlayback);
    for (selected, other) in [
        (AudioRole::GamePlayback, AudioRole::ChatPlayback),
        (AudioRole::ChatPlayback, AudioRole::GamePlayback),
    ] {
        let before = find(&inventory, selected).unwrap();
        let untouched = find(&inventory, other).unwrap();
        reversible(
            &inventory,
            &sender,
            before.clone(),
            Some(untouched.clone()),
            lower_one_point(&before),
            Effect::Gains(before.observed.gains),
        );
        assert_eq!(
            find(&inventory, other).unwrap().observed,
            untouched.observed
        );
    }
}

#[test]
#[ignore = "Gate E: move o balanço físico em ±1 e restaura os ganhos originais"]
fn authorized_astro_pipewire_balance() {
    assert_eq!(
        std::env::var("ALLOY_ASTRO_PIPEWIRE_BENCH").as_deref(),
        Ok("approved-e")
    );
    assert_ne!(rustix::process::geteuid().as_raw(), 0);
    let inventory = Inventory::new(None, true, None);
    let sender = inventory.audio_writer().expect("observador indisponível");
    let targets = [
        ready(&inventory, AudioRole::GamePlayback),
        ready(&inventory, AudioRole::ChatPlayback),
    ];
    let original = targets.clone().map(|target| target.observed);
    assert!(
        original
            .iter()
            .all(|route| { route.gains.len() == 2 && (peak(&route.gains) - 1.0).abs() < 0.000_05 })
    );
    let mut bridge = AudioPair {
        sender: &sender,
        targets,
        observe: &|| inventory.audio(),
        permit: Arc::new(|| true),
    };
    let mut confirmed = original.clone();
    for position in [-1, 0, 1, 0] {
        let expected = mix_gains(&original[0].gains, &original[1].gains, position).unwrap();
        let started = Instant::now();
        let PairOutcome::Confirmed(readback) =
            apply_pair(&mut bridge, &confirmed, &expected, started)
        else {
            panic!("balanço sem confirmação em {position}; interromper sem repetição");
        };
        for index in 0..2 {
            assert_eq!(original[index].instance, readback[index].instance);
            assert_eq!(original[index].muted, readback[index].muted);
            assert!(same_gains(&expected[index], &readback[index].gains));
        }
        confirmed = readback;
        println!(
            "Balanço {position}: Game {:?}, Chat {:?}, confirmação em {} ms",
            confirmed[0].gains,
            confirmed[1].gains,
            started.elapsed().as_millis()
        );
    }
    assert!(confirmed.iter().zip(&original).all(|(actual, original)| {
        same_gains(&actual.gains, &original.gains) && actual.muted == original.muted
    }));
}

#[test]
#[ignore = "Gate D: altera ganho e mute da fonte física, sem captura"]
fn authorized_astro_pipewire_microphone() {
    assert_eq!(
        std::env::var("ALLOY_ASTRO_PIPEWIRE_BENCH").as_deref(),
        Ok("approved-d")
    );
    assert_ne!(rustix::process::geteuid().as_raw(), 0);
    let inventory = Inventory::new(None, true, None);
    let sender = inventory.audio_writer().expect("observador indisponível");
    let source = ready(&inventory, AudioRole::Microphone);
    let before_mute = source.observed.muted;
    assert!(
        source.observed.gains.len() == 1
            && (source.observed.gains[0] - 1.0).abs() < 0.000_05
            && !before_mute,
        "Gate D requer fonte mono em 100% e mute desligado"
    );
    reversible(
        &inventory,
        &sender,
        source.clone(),
        None,
        lower_one_point(&source),
        Effect::Gains(source.observed.gains),
    );
    let source = find(&inventory, AudioRole::Microphone).unwrap();
    assert_eq!(source.observed.muted, before_mute);
    reversible(
        &inventory,
        &sender,
        source,
        None,
        Effect::MicMute(!before_mute),
        Effect::MicMute(before_mute),
    );
}

#[test]
#[ignore = "Restauração do Gate D: requer autorização própria para o estado observado"]
fn authorized_astro_restore_mic() {
    assert_eq!(
        std::env::var("ALLOY_ASTRO_PIPEWIRE_BENCH").as_deref(),
        Ok("approved-r")
    );
    assert_ne!(rustix::process::geteuid().as_raw(), 0);
    let inventory = Inventory::new(None, true, None);
    let sender = inventory.audio_writer().expect("observador indisponível");
    let before = ready(&inventory, AudioRole::Microphone);
    assert!(
        before.observed.gains.len() == 1
            && (before.observed.gains[0] - 0.99).abs() < 0.000_05
            && !before.observed.muted,
        "a autorização só vale para a fonte ainda em 99%, mono e com mute desligado"
    );
    let readback = sender
        .set(
            before,
            Effect::Gains(vec![1.0]),
            Instant::now() + Duration::from_millis(500),
            || true,
        )
        .expect("restauração sem confirmação; não repetir");
    assert!(same_gains(&[1.0], &readback.gains) && !readback.muted);
    assert_eq!(
        find(&inventory, AudioRole::Microphone).unwrap().observed,
        readback
    );
    println!("Restauração confirmada no microfone ASTRO, ganho unitário e mute original.");
}
