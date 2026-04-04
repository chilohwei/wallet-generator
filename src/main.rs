// Offline multi-chain wallet generator CLI.
mod chains;
mod deposit;
mod slip0010;
mod types;

use std::io::{self, IsTerminal, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result};
use bip39::{Language, Mnemonic};
use clap::{Parser, Subcommand};
use rand_core::{OsRng, RngCore};
use serde::Serialize;
use types::{BtcAddressKind, Coin};
use zeroize::Zeroize;

use crate::chains::derive_all;
use crate::deposit::{collect_deposit_hints, deposit_guide_markdown, DepositHints};

#[derive(Parser)]
#[command(
    name = "wallet-generator",
    version,
    about = "Offline HD wallet: BTC, ETH (all EVM), SOL, TRX, ATOM + USDT deposit guide"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Skip TCP probe against 8.8.8.8:53 (not a full air-gap guarantee).
    #[arg(long, global = true)]
    skip_network_check: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Generate a new mnemonic and derive addresses.
    New {
        /// BIP39 word count: 12, 15, 18, 21, or 24.
        #[arg(long, default_value_t = 24_u32)]
        words: u32,
        /// Comma-separated: btc,eth,sol,trx,atom (TRX=TRC-20 USDT; eth=BNB/BSC/Polygon… same 0x).
        #[arg(long, default_value = "btc,eth,sol,trx,atom")]
        coins: String,
        #[arg(long, default_value = "both")]
        btc_kind: String,
        #[arg(long, default_value_t = 0)]
        account: u32,
        #[arg(long, default_value_t = 0)]
        index: u32,
        #[arg(long, default_value = "wallet.md")]
        output: PathBuf,
        /// Do not echo private keys or mnemonic to stdout.
        #[arg(long)]
        quiet_sensitive: bool,
        /// Print JSON to stdout instead of human-readable tables.
        #[arg(long)]
        json: bool,
        /// Do not write a markdown file.
        #[arg(long)]
        stdout_only: bool,
        /// Re-derive once to verify determinism.
        #[arg(long, default_value_t = true)]
        verify: bool,
        #[arg(long, default_value_t = false, hide = true)]
        no_verify: bool,
    },
    /// Restore from an existing mnemonic (reads mnemonic from stdin).
    Restore {
        /// Comma-separated: btc,eth,sol,trx,atom (TRX=TRC-20 USDT; eth=BNB/BSC/Polygon… same 0x).
        #[arg(long, default_value = "btc,eth,sol,trx,atom")]
        coins: String,
        #[arg(long, default_value = "both")]
        btc_kind: String,
        #[arg(long, default_value_t = 0)]
        account: u32,
        #[arg(long, default_value_t = 0)]
        index: u32,
        #[arg(long, default_value = "wallet.md")]
        output: PathBuf,
        #[arg(long)]
        quiet_sensitive: bool,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        stdout_only: bool,
        #[arg(long, default_value_t = true)]
        verify: bool,
        #[arg(long, default_value_t = false, hide = true)]
        no_verify: bool,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    if !cli.skip_network_check {
        if probes_internet() {
            eprintln!("WARNING: this device can reach 8.8.8.8:53. Prefer a true air-gap for key generation.");
            if io::stdout().is_terminal() {
                eprint!("Type 'yes' to continue anyway: ");
                io::stderr().flush()?;
                let mut line = String::new();
                io::stdin().read_line(&mut line)?;
                if line.trim() != "yes" {
                    eprintln!("Exiting.");
                    std::process::exit(1);
                }
            } else {
                anyhow::bail!("network probe succeeded; rerun with --skip-network-check if intentional");
            }
        } else {
            eprintln!("No outbound TCP to 8.8.8.8:53 (quick probe). Proceeding.");
        }
    }

    let passphrase = read_passphrase()?;

    match cli.command {
        None => run_interactive(&cli, &passphrase)?,
        Some(Commands::New {
            words,
            coins,
            btc_kind,
            account,
            index,
            output,
            quiet_sensitive,
            json,
            stdout_only,
            verify,
            no_verify,
        }) => {
            if ![12u32, 15, 18, 21, 24].contains(&words) {
                anyhow::bail!("--words must be 12, 15, 18, 21, or 24");
            }
            let coin_list = Coin::parse_list(&coins)?;
            let btc = btc_kind.parse::<BtcAddressKind>()?;
            let entropy_bytes = (words / 3) * 4;
            let mut entropy = vec![0u8; entropy_bytes as usize];
            OsRng.fill_bytes(&mut entropy);
            let mnemonic = Mnemonic::from_entropy_in(Language::English, &entropy)
                .context("build mnemonic from entropy")?;
            entropy.zeroize();
            run_derive(
                mnemonic,
                &passphrase,
                &coin_list,
                btc,
                account,
                index,
                &output,
                quiet_sensitive,
                json,
                stdout_only,
                verify && !no_verify,
            )?
        }
        Some(Commands::Restore {
            coins,
            btc_kind,
            account,
            index,
            output,
            quiet_sensitive,
            json,
            stdout_only,
            verify,
            no_verify,
        }) => {
            eprintln!("Paste mnemonic phrase (single line), then press Enter:");
            let mut raw = String::new();
            io::stdin().read_line(&mut raw)?;
            let mnemonic = Mnemonic::parse_in(Language::English, raw.trim())
                .context("invalid mnemonic")?;
            raw.zeroize();

            let coin_list = Coin::parse_list(&coins)?;
            let btc = btc_kind.parse::<BtcAddressKind>()?;
            run_derive(
                mnemonic,
                &passphrase,
                &coin_list,
                btc,
                account,
                index,
                &output,
                quiet_sensitive,
                json,
                stdout_only,
                verify && !no_verify,
            )?
        }
    }
    Ok(())
}

/// Read BIP39 passphrase from env var (preferred) or return empty.
/// Never accepted as a CLI argument to avoid shell history leaks.
fn read_passphrase() -> Result<String> {
    Ok(std::env::var("WALLET_BIP39_PASSPHRASE").unwrap_or_default())
}

/// Lock memory pages on Unix so they won't be swapped to disk.
#[cfg(unix)]
fn mlock_slice(buf: &[u8]) {
    unsafe {
        libc::mlock(buf.as_ptr().cast(), buf.len());
    }
}

#[cfg(unix)]
fn munlock_slice(buf: &[u8]) {
    unsafe {
        libc::munlock(buf.as_ptr().cast(), buf.len());
    }
}

fn run_interactive(_cli: &Cli, passphrase: &str) -> Result<()> {
    print_banner();

    println!("\nOptions:\n  1. New wallet\n  2. Restore from mnemonic\n");
    eprint!("Enter 1 or 2: ");
    io::stderr().flush()?;
    let mut choice = String::new();
    io::stdin().read_line(&mut choice)?;

    let mnemonic = if choice.trim() == "2" {
        eprintln!("Paste mnemonic (single line):");
        let mut m = String::new();
        io::stdin().read_line(&mut m)?;
        let mnemo = Mnemonic::parse_in(Language::English, m.trim())
            .context("invalid mnemonic")?;
        m.zeroize();
        mnemo
    } else {
        let mut entropy = [0u8; 32];
        OsRng.fill_bytes(&mut entropy);
        let m = Mnemonic::from_entropy_in(Language::English, &entropy).context("mnemonic")?;
        entropy.zeroize();
        m
    };

    let pp = if passphrase.is_empty() {
        eprintln!("Optional BIP39 passphrase (Enter to skip):");
        let mut p = String::new();
        io::stdin().read_line(&mut p)?;
        let trimmed = p.trim().to_string();
        p.zeroize();
        trimmed
    } else {
        passphrase.to_string()
    };

    eprintln!("BTC address types: 1=SegWit only  2=Taproot only  3=Both [default 3]:");
    io::stderr().flush()?;
    let mut bk = String::new();
    io::stdin().read_line(&mut bk)?;
    let btc_kind = match bk.trim() {
        "1" => BtcAddressKind::Segwit,
        "2" => BtcAddressKind::Taproot,
        _ => BtcAddressKind::Both,
    };

    let coins = Coin::ALL.to_vec();
    let mut seed = mnemonic.to_seed(&pp);
    #[cfg(unix)]
    mlock_slice(&seed);
    let wallets = derive_all(&seed, &coins, btc_kind, 0, 0, true)?;
    #[cfg(unix)]
    munlock_slice(&seed);
    seed.zeroize();

    println!("\n{}", "═".repeat(60));
    println!("  MNEMONIC — write on paper; never store digitally");
    println!("{}", "═".repeat(60));
    println!("{}", mnemonic);
    println!("{}", "═".repeat(60));

    for w in &wallets {
        print_wallet(w);
    }
    let path = PathBuf::from("wallet.md");
    write_markdown_secure(&path, mnemonic.to_string(), &wallets)?;
    eprintln!("\nSaved: {}", path.display());
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn run_derive(
    mnemonic: Mnemonic,
    passphrase: &str,
    coins: &[Coin],
    btc_kind: BtcAddressKind,
    account: u32,
    index: u32,
    output: &PathBuf,
    quiet_sensitive: bool,
    json: bool,
    stdout_only: bool,
    verify: bool,
) -> Result<()> {
    let mut seed = mnemonic.to_seed(passphrase);
    #[cfg(unix)]
    mlock_slice(&seed);
    let wallets = derive_all(&seed, coins, btc_kind, account, index, verify)?;
    #[cfg(unix)]
    munlock_slice(&seed);
    seed.zeroize();

    if json {
        println!("{}", json_output(&mnemonic, &wallets, quiet_sensitive)?);
    } else if !quiet_sensitive {
        println!("\n{}", "═".repeat(60));
        println!("  MNEMONIC");
        println!("{}", "═".repeat(60));
        println!("{}", mnemonic);
        println!("{}", "═".repeat(60));
        for w in &wallets {
            print_wallet(w);
        }
    } else {
        eprintln!("Sensitive output suppressed (--quiet-sensitive).");
    }

    if !stdout_only {
        write_markdown_secure(output, mnemonic.to_string(), &wallets)?;
        eprintln!("Wrote {}", output.display());
    }
    Ok(())
}

#[derive(Serialize)]
struct JsonOut<'a> {
    mnemonic: Option<String>,
    deposit_hints: DepositHints,
    wallets: Vec<JsonWallet<'a>>,
}

#[derive(Serialize)]
struct JsonWallet<'a> {
    coin: &'a str,
    address: &'a str,
    private_key: Option<&'a str>,
    path: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<&'a str>,
}

fn json_output(
    mnemonic: &Mnemonic,
    wallets: &[chains::DerivedWallet],
    quiet: bool,
) -> Result<String> {
    let hints = collect_deposit_hints(wallets);
    let out = JsonOut {
        mnemonic: if quiet {
            None
        } else {
            Some(mnemonic.to_string())
        },
        deposit_hints: hints,
        wallets: wallets
            .iter()
            .map(|w| JsonWallet {
                coin: w.coin.as_str(),
                address: w.address.as_str(),
                private_key: if quiet {
                    None
                } else {
                    Some(w.private_key_display.as_str())
                },
                path: w.path.as_str(),
                note: w.extra.as_deref(),
            })
            .collect(),
    };
    Ok(serde_json::to_string_pretty(&out)?)
}

fn print_wallet(w: &chains::DerivedWallet) {
    println!("\n{}", "─".repeat(60));
    println!("  {}", w.coin);
    println!("{}", "─".repeat(60));
    println!("  Address:       {}", w.address);
    println!("  Private key:   {}", &*w.private_key_display);
    if let Some(h) = &w.private_key_hex {
        println!("  Private (hex): {}", &**h);
    }
    println!("  Path:          {}", w.path);
    if let Some(n) = &w.extra {
        println!("  Note:          {}", n);
    }
}

fn write_markdown_secure(path: &PathBuf, mnemonic: String, wallets: &[chains::DerivedWallet]) -> Result<()> {
    use std::fs::OpenOptions;
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(path)
            .with_context(|| format!("open {}", path.display()))?;
        file.write_all(build_markdown(&mnemonic, wallets).as_bytes())?;
        file.sync_all()?;
        Ok(())
    }
    #[cfg(not(unix))]
    {
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(path)
            .with_context(|| format!("open {}", path.display()))?;
        file.write_all(build_markdown(&mnemonic, wallets).as_bytes())?;
        file.sync_all()?;
        Ok(())
    }
}

fn build_markdown(mnemonic: &str, wallets: &[chains::DerivedWallet]) -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| format!("{}s since epoch", d.as_secs()))
        .unwrap_or_else(|_| "unknown".into());

    let mut out = String::new();
    out.push_str("# Wallet backup\n\n");
    out.push_str("> **SENSITIVE** — store offline only.\n\n");
    out.push_str(&format!(
        "Generated: {ts}\n\n## Mnemonic\n\n```text\n{mnemonic}\n```\n\n## Wallets\n\n"
    ));

    for w in wallets {
        out.push_str(&format!("### {}\n\n", w.coin));
        out.push_str(&format!("- Address: `{}`\n", w.address));
        out.push_str(&format!("- Private: `{}`\n", &*w.private_key_display));
        if let Some(h) = &w.private_key_hex {
            out.push_str(&format!("- Private hex: `{}`\n", &**h));
        }
        out.push_str(&format!("- Path: `{}`\n", w.path));
        if let Some(n) = &w.extra {
            out.push_str(&format!("- Note: {n}\n"));
        }
        out.push('\n');
    }
    let hints = collect_deposit_hints(wallets);
    out.push_str(&deposit_guide_markdown(&hints));
    out
}

fn print_banner() {
    eprintln!(
        r"
╔══════════════════════════════════════════════════════════════════╗
║  OFFLINE MULTI-CHAIN WALLET GENERATOR (Rust)                      ║
║  BTC | ETH+EVM | SOL | TRX | ATOM  +  USDT deposit notes         ║
╚══════════════════════════════════════════════════════════════════╝
"
    );
}

fn probes_internet() -> bool {
    let addr = SocketAddr::from((Ipv4Addr::new(8, 8, 8, 8), 53));
    TcpStream::connect_timeout(&addr, Duration::from_secs(1)).is_ok()
}
