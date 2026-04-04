# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.4.0] - 2026-04-04

### Added

- **Cosmos Hub** (`atom` / `cosmos`): `cosmos1…` via `ripemd160(sha256(compressed_pubkey))` + Bech32, path `m/44'/118'/…`.
- **`deposit_hints`** in JSON and English **USDT / stablecoin deposit guide** appendix in `wallet.md`.
- CLI aliases: `evm` → ETH, `cosmos` → ATOM.

### Changed

- Default `--coins`: `btc,eth,sol,trx,atom`.
- ETH note clarifies same `0x` on BNB/BSC, Polygon, L2s, etc.

### Fixed

- BTC SegWit/Taproot derivation: removed unused extra secret return value so a 32-byte key copy is not left on the stack uncleared.

[0.4.0]: https://github.com/chilohwei/wallet-generator/compare/v0.3.0...v0.4.0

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
