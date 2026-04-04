# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.3.0] - 2026-04-04

### Added

- Rust CLI (`wallet-generator`) replacing the Python script: single release binary.
- Multi-chain HD derivation: **BTC** (BIP84 SegWit, BIP86 Taproot), **ETH**, **SOL** (SLIP-0010 Ed25519), **TRX** (USDT TRC-20 uses TRX address).
- Subcommands `new` / `restore`; interactive mode when no subcommand is given.
- Security-oriented defaults: `OsRng` entropy, `Zeroizing` secrets, optional `mlock` on seed (Unix), `0600` on backup markdown, mnemonic via stdin on restore, passphrase via `WALLET_BIP39_PASSPHRASE` only.
- `--json`, `--quiet-sensitive`, `--stdout-only`, `--verify` / `--no-verify`, `--account` / `--index`.

### Security

- Custom SLIP-0010 implementation to avoid transitive `curve25519-dalek` 3.x (CVE-2024-58262).
- No `--mnemonic` / passphrase CLI flags (shell history / `ps` leak surface).

### Changed

- Project layout: `Cargo.toml`, `src/`, tracked `Cargo.lock`; removed Python `wallet_generator.py` and `requirements.txt`.

[0.3.0]: https://github.com/chilohwei/wallet-generator/releases/tag/v0.3.0
