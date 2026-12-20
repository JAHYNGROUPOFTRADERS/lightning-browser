# Security Model

## Enforced Controls

1. **No `unsafe` Rust:** `[lints.rust] unsafe_code = "deny"` in `Cargo.toml`.
2. **Strict URL Scheme Filtering (`src/browser/navigation.rs`):** Allows `http`, `https`, and `about:`. Blocks `javascript:`, `vbscript:`, `data:`, `file:`, `shell:`, `cmd:`, and unknown schemes.
3. **TLS Verification:** Always enabled via WebKit2GTK defaults; invalid certificates are never bypassed.
4. **Default-Deny Permissions:** Camera, microphone, geolocation, and notification requests are denied until explicit user permission UI is added and granted.
5. **Safe Downloads (`src/browser/downloads.rs`):** Strips traversal characters, path separators, leading dots, and control characters; never auto-executes files.
6. **Zero Telemetry / Zero Plaintext Passwords:** All state stays local under XDG directories.
7. **Atomic Persistence:** Config and session saves write to a temporary file and atomically rename.
