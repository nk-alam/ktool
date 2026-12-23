# Security Policy

## Credential Handling & Privacy

- **Zero Telemetry:** kTool does not send analytics, crash reports, or Apple credentials to any third-party server. Apple ID requests go directly to Apple (with Anisette headers from your selected Anisette v3 server).
- **OS Keyring Storage:** Passwords, private keys, and session tokens are stored in the operating system's encrypted credential store (Secret Service on Linux, Keychain on macOS, Credential Manager on Windows).
- **Loopback Browser Auth:** The local sign-in server binds exclusively to `127.0.0.1` on an ephemeral port, enforces a per-session cryptographic CSRF `state` token on all mutating endpoints and SSE streams, validates filenames against path traversal, and shuts down immediately on completion or cancellation.
- **Apps Store Safety:** Dynamic repositories require `https://`, enforce JSON schema checks, validate SHA-256 digests when declared by a feed, and never include piracy/cracked app sources by default.

## Supported Versions

| Version | Supported |
| --- | :---: |
| `2.x` (`main`) | Yes |
| `< 2.0` (legacy forks) | No |

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities. Instead:
- Open a private **Security Advisory** on GitHub: https://github.com/nk-alam/ktool/security/advisories/new
- Include reproduction steps, affected OS/version, and impact. We will acknowledge reports promptly and coordinate a fix before public disclosure.
