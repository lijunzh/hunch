# Security Policy

## Threat Model

`hunch` is a **filename parser**. It reads filename strings (and optional
parent-directory path context) and produces structured metadata. It does
**not**:

- Open, read, or write the contents of any media file
- Make network requests
- Execute external programs
- Persist any state to disk (the library is pure; the CLI only writes
  structured output to stdout)

The CLI does perform **directory traversal** (`hunch --batch --recursive`),
which is explicitly hardened: depth-bounded (`MAX_WALK_DEPTH = 32`)
and symlink-skipping. See the rustdoc on
[`walk_dir`](https://github.com/lijunzh/hunch/blob/main/src/main.rs) for the full threat-model rationale.

## Supported Versions

Security fixes are applied to the **latest minor release** on the
`2.x` line. Older minor releases (including the `1.x` line) are not
patched — please upgrade to `2.x`. The
[changelog](https://github.com/lijunzh/hunch/blob/main/CHANGELOG.md#200---2026-04-20) shows the two breaking changes in
2.0.0.

| Version | Supported          |
| ------- | ------------------ |
| Latest 2.x | :white_check_mark: |
| Older 2.x  | :x:                |
| 1.x and older | :x:             |

## Reporting a Vulnerability

**Please do not report security vulnerabilities through public GitHub
issues.**

Instead:

1. **GitHub private vulnerability reporting** (preferred):
   <https://github.com/lijunzh/hunch/security/advisories/new>
2. If you can't use that, open an issue tagged `security` that only asks
   for a private contact, without any details, and a maintainer will reach
   out.

Please include:

- A description of the vulnerability and its potential impact
- Steps to reproduce (a minimal filename / directory layout is ideal)
- The version of `hunch` affected (`hunch --version`)
- Your assessment of severity, if you have one

## Verifying a Download

Archives of releases after v2.1.2 carry a signed build provenance
attestation. To check that an archive was built by this repository's
release workflow:

```bash
gh attestation verify hunch-aarch64-apple-darwin.tar.gz --repo lijunzh/hunch
```

## Response Timeline

As an open-source project maintained by volunteers:

- **Initial acknowledgment**: within 7 days
- **Triage / severity assessment**: within 14 days
- **Fix or mitigation plan**: communicated within 30 days for
  high-severity issues; longer for low-severity / hardening items

We will credit reporters in the changelog unless they prefer to remain
anonymous.

## Scope

In-scope vulnerabilities include (but are not limited to):

- **Denial of service** via crafted filenames or directory layouts
  (panics, stack overflows, unbounded resource consumption, regex
  catastrophic backtracking)
- **Path traversal / sandbox escape** in the CLI's `--batch --recursive` mode
- **Vulnerabilities in dependencies** that are exploitable through
  `hunch`'s public API

Out-of-scope:

- Vulnerabilities requiring the attacker to already have write access
  to the parsed filenames AND to a directory the user explicitly chose
  to scan (this is a trust boundary, not a vulnerability)
- Issues in `dev-dependencies` not reachable from the published crate
- Style / hardening preferences without a concrete exploit scenario
  (please file these as regular issues)

## Security Hardening (non-CVE)

For non-CVE security hardening (e.g., adding a defense-in-depth check,
upgrading a yanked dev-dep), please open a regular GitHub issue. These
do not need the private reporting channel.
