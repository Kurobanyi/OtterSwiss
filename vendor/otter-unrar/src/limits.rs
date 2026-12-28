// Cada invocación de la CLI procesa un archivo. Todos los trabajadores
// comparten el plazo y la causa de cancelación, incluso al cambiar de volumen.
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        OnceLock,
    },
    time::{Duration, Instant},
};

static DEADLINE: OnceLock<Instant> = OnceLock::new();
static EXCEEDED: AtomicBool = AtomicBool::new(false);

pub fn start(seconds: u64) -> Result<(), &'static str> {
    if seconds != 0 {
        let end = Instant::now()
            .checked_add(Duration::from_secs(seconds))
            .ok_or("Duración -limt fuera de rango")?;
        DEADLINE.set(end).map_err(|_| "Plazo ya establecido")?;
    }
    Ok(())
}

pub fn exceeded(message: &'static str) -> &'static str {
    EXCEEDED.store(true, Ordering::Relaxed);
    message
}

pub fn exit_code(status: i32) -> i32 {
    if EXCEEDED.load(Ordering::Relaxed) {
        15
    } else {
        status
    }
}

#[inline]
pub fn check_time() -> Result<(), &'static str> {
    if DEADLINE.get().is_some_and(|&end| Instant::now() >= end) {
        return Err(exceeded("Se excede el límite de tiempo -limt"));
    }
    Ok(())
}
