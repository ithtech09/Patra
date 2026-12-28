use thiserror::Error;

pub const MAX_MEMORY_MB: usize = 64;
pub const MAX_CPU_MS_PER_TICK: u64 = 50;

#[derive(Debug, Clone, Default)]
pub struct ExtensionCapabilities {
    pub allow_filesystem: bool,
    pub allow_network: bool,
    pub allow_process_spawn: bool,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SandboxError {
    #[error("akses filesystem langsung ditolak oleh WASM sandbox")]
    FilesystemDenied,
    #[error("akses jaringan langsung ditolak oleh WASM sandbox")]
    NetworkDenied,
    #[error("process spawn dilarang di WASM sandbox")]
    ProcessSpawnDenied,
    #[error("batas memori 64MB terlampaui ({0}MB)")]
    MemoryLimitExceeded(usize),
    #[error("batas CPU 50ms/tick terlampaui ({0}ms)")]
    CpuLimitExceeded(u64),
}

/// Enforcement Zero Trust sebelum ekstensi WASM dieksekusi oleh Wasmtime.
pub fn validate_sandbox_limits(
    caps: &ExtensionCapabilities,
    requested_memory_mb: usize,
    tick_cpu_ms: u64,
) -> Result<(), SandboxError> {
    if caps.allow_filesystem {
        return Err(SandboxError::FilesystemDenied);
    }
    if caps.allow_network {
        return Err(SandboxError::NetworkDenied);
    }
    if caps.allow_process_spawn {
        return Err(SandboxError::ProcessSpawnDenied);
    }
    if requested_memory_mb > MAX_MEMORY_MB {
        return Err(SandboxError::MemoryLimitExceeded(requested_memory_mb));
    }
    if tick_cpu_ms > MAX_CPU_MS_PER_TICK {
        return Err(SandboxError::CpuLimitExceeded(tick_cpu_ms));
    }
    Ok(())
}
