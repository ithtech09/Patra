use patra_extension_host::{validate_sandbox_limits, ExtensionCapabilities, SandboxError};

#[test]
fn extension_cannot_escape_sandbox() {
    let fs_escape = ExtensionCapabilities {
        allow_filesystem: true,
        allow_network: false,
        allow_process_spawn: false,
    };
    assert_eq!(
        validate_sandbox_limits(&fs_escape, 16, 10),
        Err(SandboxError::FilesystemDenied)
    );

    let net_escape = ExtensionCapabilities {
        allow_filesystem: false,
        allow_network: true,
        allow_process_spawn: false,
    };
    assert_eq!(
        validate_sandbox_limits(&net_escape, 16, 10),
        Err(SandboxError::NetworkDenied)
    );

    let oom = ExtensionCapabilities::default();
    assert_eq!(
        validate_sandbox_limits(&oom, 128, 10),
        Err(SandboxError::MemoryLimitExceeded(128))
    );
}
