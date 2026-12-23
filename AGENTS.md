# AGENTS.md — SigmaOS-sum

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Rules

- No unsafe code (`#![forbid(unsafe_code)]`).
- No hardcoded secrets — env vars or secret manager only.
- GPL-3.0-or-later. SigmaOS identity only; no upstream project references.
- Single `main` branch; tests follow AAA pattern.
- Component manifest: `COMPONENT.toml`. Interconnect: `tools-sigmaos.sh`.
- NO DEMO & NO STUB — real working code only.
- Fidelity target: byte-identical observable behaviour vs the reference
  tool where applicable.

## Component notes

- sum(1)-compatible BSD/SysV checksum (GNU coreutils 9.4 digest.c
  HASH_ALGO_SUM + sum.c): -r BSD (1024-byte blocks, default),
  -s/--sysv System V (512-byte blocks), getopt_long "rs" emulation
  with POSIXLY_CORRECT/_POSIX_OPTION_ORDER non-permuting mode,
  glibc ambiguous-option "possibilities:" diagnostics, stdin "-"
  handling, and GNU-exact "%05d %5s" / "%d %s" output.
- Differential contract: stdout/stderr/exit byte-identical to GNU
  sum 9.4.

## Repository Skill

- Read `.agents/skills/sigmaos-sum-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
- Also load `~/.agents/skills/sigmaos-universal-component-maintenance/SKILL.md` (universal rules for all SigmaOS repos).
- Also load `~/.agents/skills/sigmaos-engineering-principles-extended/SKILL.md` (domain-specific rules).
- Also load `.agents/skills/sigmaos-debian-mint-parity/SKILL.md`, `.agents/skills/sigmaos-testing-and-verification/SKILL.md`, and `.agents/skills/sigmaos-docs-wiki-and-security/SKILL.md`.
