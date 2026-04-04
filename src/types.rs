// Public types and coin selection for CLI / library boundary.
use std::str::FromStr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coin {
    Btc,
    Eth,
    Sol,
    Trx,
    Atom,
}

impl Coin {
    pub const ALL: [Coin; 5] = [
        Coin::Btc,
        Coin::Eth,
        Coin::Sol,
        Coin::Trx,
        Coin::Atom,
    ];

    pub fn parse_list(s: &str) -> anyhow::Result<Vec<Coin>> {
        let mut out = Vec::new();
        for part in s.split(',') {
            let p = part.trim().to_lowercase();
            if p.is_empty() {
                continue;
            }
            out.push(Coin::from_str(&p)?);
        }
        if out.is_empty() {
            anyhow::bail!("--coins must list at least one of: btc,eth,sol,trx,atom");
        }
        Ok(out)
    }
}

impl FromStr for Coin {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "btc" | "bitcoin" => Ok(Coin::Btc),
            "eth" | "ethereum" | "evm" => Ok(Coin::Eth),
            "sol" | "solana" => Ok(Coin::Sol),
            "trx" | "tron" => Ok(Coin::Trx),
            "atom" | "cosmos" | "cosmoshub" => Ok(Coin::Atom),
            _ => anyhow::bail!(
                "unknown coin {s:?}; use btc, eth, sol, trx, atom (aliases: evm, cosmos)"
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BtcAddressKind {
    #[default]
    Segwit,
    Taproot,
    Both,
}

impl FromStr for BtcAddressKind {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "segwit" | "native-segwit" | "bc1" => Ok(BtcAddressKind::Segwit),
            "taproot" | "p2tr" | "tr" => Ok(BtcAddressKind::Taproot),
            "both" => Ok(BtcAddressKind::Both),
            _ => anyhow::bail!("unknown --btc-kind {s:?}; use segwit, taproot, both"),
        }
    }
}
