//! Ambiente de execução do auxiliar, preparado antes de qualquer outra ação.
//!
//! - Não depurável e sem core dump (`PR_SET_DUMPABLE 0`, `RLIMIT_CORE 0`).
//! - `PR_SET_NO_NEW_PRIVS`: nada executado a partir daqui ganharia privilégios
//!   (o auxiliar não executa outros programas).
//! - Descritores 0–2 garantidos (abertos em `/dev/null` se faltarem) e todos
//!   os demais herdados fechados: nenhum descritor alheio é usado ou vaza.
//! - `umask 077`, diretório `/`, sinais de interrupção comuns bloqueados para
//!   não cortar uma transação ao meio (só `SIGKILL`/`SIGSTOP` permanecem).
//! - Limites herdados insuficientes recusam (o invocador poderia provocar uma
//!   falha no meio da transação); depois são reduzidos ao necessário.
//! - Identidade: UID real igual ao efetivo e diferente de root; GID efetivo
//!   diferente do real (o bit `setgid` está ativo).

const MIN_FILES: u64 = 16;
const MIN_MEMORY: u64 = 256 * 1024 * 1024;
const MIN_CPU_SECONDS: u64 = 5;
const MIN_FILE_SIZE: u64 = 1024 * 1024;

pub struct Identity {
    /// UID real de quem invocou.
    pub uid: u32,
    /// GID efetivo (`alloy-hid`).
    pub gid: u32,
}

fn limit(resource: libc::__rlimit_resource_t) -> Option<libc::rlimit> {
    let mut value = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: ponteiro válido.
    (unsafe { libc::getrlimit(resource, &mut value) } == 0).then_some(value)
}

fn enough(resource: libc::__rlimit_resource_t, minimum: u64) -> bool {
    limit(resource)
        .is_some_and(|value| value.rlim_cur == libc::RLIM_INFINITY || value.rlim_cur >= minimum)
}

fn set(resource: libc::__rlimit_resource_t, value: u64) -> bool {
    let value = libc::rlimit {
        rlim_cur: value,
        rlim_max: value,
    };
    // SAFETY: ponteiro válido.
    unsafe { libc::setrlimit(resource, &value) == 0 }
}

pub fn process() -> Result<Identity, ()> {
    // SAFETY: chamadas sem ponteiros ou com ponteiros válidos, em processo de
    // uma única thread neste ponto.
    unsafe {
        if libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0) != 0
            || libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0
        {
            return Err(());
        }
        // Descritores padrão: um 1 fechado faria a saída cair em outro arquivo.
        for fd in 0..3 {
            if libc::fcntl(fd, libc::F_GETFD) == -1 {
                let null = libc::open(c"/dev/null".as_ptr(), libc::O_RDWR | libc::O_NOCTTY);
                if null != fd {
                    return Err(());
                }
            }
        }
        if libc::syscall(libc::SYS_close_range, 3u32, u32::MAX, 0u32) != 0 {
            for fd in 3..1024 {
                libc::close(fd);
            }
        }
        libc::umask(0o077);
        if libc::chdir(c"/".as_ptr()) != 0 {
            return Err(());
        }
        let mut mask: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut mask);
        for signal in [
            libc::SIGINT,
            libc::SIGTERM,
            libc::SIGHUP,
            libc::SIGQUIT,
            libc::SIGTSTP,
            libc::SIGTTIN,
            libc::SIGTTOU,
            libc::SIGUSR1,
            libc::SIGUSR2,
            libc::SIGALRM,
            libc::SIGPIPE,
        ] {
            libc::sigaddset(&mut mask, signal);
        }
        if libc::pthread_sigmask(libc::SIG_BLOCK, &mask, std::ptr::null_mut()) != 0 {
            return Err(());
        }
    }
    if !(enough(libc::RLIMIT_NOFILE, MIN_FILES)
        && enough(libc::RLIMIT_AS, MIN_MEMORY)
        && enough(libc::RLIMIT_CPU, MIN_CPU_SECONDS)
        && enough(libc::RLIMIT_FSIZE, MIN_FILE_SIZE)
        && set(libc::RLIMIT_CORE, 0)
        && set(libc::RLIMIT_NOFILE, MIN_FILES)
        && set(libc::RLIMIT_CPU, MIN_CPU_SECONDS)
        && set(libc::RLIMIT_FSIZE, MIN_FILE_SIZE)
        && set(libc::RLIMIT_NPROC, 0))
    {
        return Err(());
    }
    let (mut ruid, mut euid, mut suid) = (0, 0, 0);
    let (mut rgid, mut egid, mut sgid) = (0, 0, 0);
    // SAFETY: ponteiros válidos.
    unsafe {
        if libc::getresuid(&mut ruid, &mut euid, &mut suid) != 0
            || libc::getresgid(&mut rgid, &mut egid, &mut sgid) != 0
        {
            return Err(());
        }
    }
    if ruid == 0 || euid != ruid || suid != ruid || egid == rgid || sgid != egid {
        return Err(());
    }
    Ok(Identity {
        uid: ruid,
        gid: egid,
    })
}
