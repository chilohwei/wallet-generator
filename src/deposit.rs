// Human-facing deposit hints for stablecoins (USDT) across address families.
use serde::Serialize;

use crate::chains::DerivedWallet;

#[derive(Serialize, Default, Clone)]
pub struct DepositHints {
    /// Single 0x address valid on all EVM-compatible chains for the same key.
    pub evm_address: Option<String>,
    pub tron_address: Option<String>,
    pub solana_address: Option<String>,
    pub cosmos_hub_address: Option<String>,
    pub btc_native_segwit: Option<String>,
    pub btc_taproot: Option<String>,
}

pub fn collect_deposit_hints(wallets: &[DerivedWallet]) -> DepositHints {
    let mut h = DepositHints::default();
    for w in wallets {
        match w.coin.as_str() {
            "ETH" => h.evm_address = Some(w.address.clone()),
            "TRX" => h.tron_address = Some(w.address.clone()),
            "SOL" => h.solana_address = Some(w.address.clone()),
            "ATOM (Cosmos Hub)" => h.cosmos_hub_address = Some(w.address.clone()),
            "BTC" => h.btc_native_segwit = Some(w.address.clone()),
            "BTC (Taproot)" => h.btc_taproot = Some(w.address.clone()),
            _ => {}
        }
    }
    h
}

pub fn deposit_guide_markdown(h: &DepositHints) -> String {
    let mut s = String::from("\n---\n\n## How to share addresses for USDT / stablecoin deposits\n\n");
    s.push_str(
        "**There is no one string that works on every chain.** Wrong network = lost funds. \
Give payers **one row per address family** and tell them to pick the **exact network** in their wallet.\n\n",
    );
    s.push_str("### 1) All EVM networks (same `0x` address)\n\n");
    if let Some(ref addr) = h.evm_address {
        s.push_str(&format!("- **Your EVM address:** `{addr}`\n"));
        s.push_str(
            "- **USDT on any of these (non-exhaustive):** Ethereum, BNB Smart Chain, Polygon, Arbitrum, Optimism, Base, Avalanche C-Chain, zkSync Era, Linea, Scroll, opBNB, …\n",
        );
        s.push_str(
            "- **Rule for payers:** same hex address, but **the wallet must select the correct chain** before sending.\n\n",
        );
    } else {
        s.push_str("_Not generated in this export — add `eth` to `--coins`._\n\n");
    }

    s.push_str("### 2) TRON (different address)\n\n");
    if let Some(ref addr) = h.tron_address {
        s.push_str(&format!(
            "- **USDT TRC-20 only:** `{addr}`\n\n"
        ));
    } else {
        s.push_str("_Not generated — add `trx` to `--coins`._\n\n");
    }

    s.push_str("### 3) Solana (different address)\n\n");
    if let Some(ref addr) = h.solana_address {
        s.push_str(&format!(
            "- **USDT SPL (and other SPL tokens):** `{addr}`\n\n"
        ));
    } else {
        s.push_str("_Not generated — add `sol` to `--coins`._\n\n");
    }

    s.push_str("### 4) Cosmos Hub — ATOM / IBC\n\n");
    if let Some(ref addr) = h.cosmos_hub_address {
        s.push_str(&format!(
            "- **Cosmos Hub (`cosmos1…`):** `{addr}`\n",
        ));
        s.push_str(
            "- **USDT on Cosmos:** availability depends on the token/chain (e.g. bridged assets). **Verify in your wallet** before receiving.\n\n",
        );
    } else {
        s.push_str("_Not generated — add `atom` to `--coins`._\n\n");
    }

    s.push_str("### 5) Bitcoin (on-chain USDT is rare)\n\n");
    if h.btc_native_segwit.is_some() || h.btc_taproot.is_some() {
        if let Some(ref a) = h.btc_native_segwit {
            s.push_str(&format!("- **BTC (SegWit):** `{a}`\n"));
        }
        if let Some(ref a) = h.btc_taproot {
            s.push_str(&format!("- **BTC (Taproot):** `{a}`\n"));
        }
        s.push('\n');
    }

    s.push_str(
        "### Chains this tool does **not** generate\n\n\
TON, XRPL, Sui, Aptos, Starknet, etc. use different cryptography or paths — add support per-chain if needed.\n",
    );
    s
}
