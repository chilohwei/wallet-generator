// Chain-specific address derivation from HD seed.
use anyhow::{Context, Result};
use bech32::{encode, Bech32, Hrp};
use bitcoin::bip32::{DerivationPath, Xpriv};
use bitcoin::hashes::{sha256, Hash as HashTrait, ripemd160};
use bitcoin::secp256k1::{Keypair, PublicKey, Secp256k1, SecretKey};
use bitcoin::{
    address::NetworkChecked,
    Address, CompressedPublicKey, Network, PrivateKey as BtcPrivateKey,
};
use k256::ecdsa::SigningKey as K256SigningKey;
use sha2::{Digest as _, Sha256};
use sha3::Keccak256;
use zeroize::{Zeroize, Zeroizing};

use crate::slip0010;
use crate::types::{BtcAddressKind, Coin};

pub struct DerivedWallet {
    pub coin: String,
    pub address: String,
    pub private_key_display: Zeroizing<String>,
    pub private_key_hex: Option<Zeroizing<String>>,
    pub path: String,
    pub extra: Option<String>,
}

fn secp() -> Secp256k1<bitcoin::secp256k1::All> {
    Secp256k1::new()
}

fn xpriv_from_seed(seed: &[u8]) -> Result<Xpriv> {
    Xpriv::new_master(Network::Bitcoin, seed).context("BIP32 master key")
}

fn derive_secp_private_key(seed: &[u8], path: &str) -> Result<SecretKey> {
    let xp = xpriv_from_seed(seed)?;
    let secp = secp();
    let dp: DerivationPath = path
        .parse()
        .with_context(|| format!("invalid derivation path {path}"))?;
    let child = xp
        .derive_priv(&secp, &dp)
        .with_context(|| format!("derive {path}"))?;
    Ok(child.private_key)
}

fn keccak_eth_address(sk_bytes: &[u8; 32]) -> Result<[u8; 20]> {
    let signing_key =
        K256SigningKey::from_bytes(sk_bytes.into()).context("invalid secp256k1 secret key")?;
    let verifying_key = signing_key.verifying_key();
    let encoded = verifying_key.to_encoded_point(false);
    let pubkey_bytes = encoded.as_bytes();
    debug_assert_eq!(pubkey_bytes.len(), 65);
    debug_assert_eq!(pubkey_bytes[0], 0x04);
    let hash = Keccak256::digest(&pubkey_bytes[1..]);
    let mut addr = [0u8; 20];
    addr.copy_from_slice(&hash[12..]);
    Ok(addr)
}

fn keccak_tron_address(sk_bytes: &[u8; 32]) -> Result<[u8; 20]> {
    let signing_key =
        K256SigningKey::from_bytes(sk_bytes.into()).context("invalid secp256k1 secret key")?;
    let verifying_key = signing_key.verifying_key();
    let encoded = verifying_key.to_encoded_point(false);
    let pubkey_bytes = encoded.as_bytes();
    let xy = &pubkey_bytes[1..];
    debug_assert_eq!(xy.len(), 64);
    let hash = Keccak256::digest(xy);
    let mut addr = [0u8; 20];
    addr.copy_from_slice(&hash[12..]);
    Ok(addr)
}

fn eth_checksum_address(raw: &[u8; 20]) -> String {
    let lower = hex::encode(raw);
    let h = Keccak256::digest(lower.as_bytes());
    let hhex = hex::encode(h);
    let mut out = String::with_capacity(42);
    out.push_str("0x");
    for (i, c) in lower.chars().enumerate() {
        let hn = u8::from_str_radix(&hhex[i..i + 1], 16).unwrap_or(0);
        if c.is_alphabetic() && hn >= 8 {
            out.push(c.to_ascii_uppercase());
        } else {
            out.push(c);
        }
    }
    out
}

fn double_sha256(data: &[u8]) -> [u8; 32] {
    let first = Sha256::digest(data);
    let second = Sha256::digest(first);
    let mut out = [0u8; 32];
    out.copy_from_slice(&second);
    out
}

fn tron_base58check(payload_with_prefix: &[u8]) -> String {
    let checksum = &double_sha256(payload_with_prefix)[..4];
    let mut buf = Vec::with_capacity(payload_with_prefix.len() + 4);
    buf.extend_from_slice(payload_with_prefix);
    buf.extend_from_slice(checksum);
    bs58::encode(buf).into_string()
}

fn solana_derive(seed: &[u8], account: u32) -> Result<DerivedWallet> {
    let path_str = format!("m/44'/501'/{}'/0'", account);
    let mut ek = slip0010::derive_path(seed, &[44, 501, account, 0]);
    let signing_key = ed25519_dalek::SigningKey::from_bytes(&ek.key);
    let verifying_key = signing_key.verifying_key();
    let addr = bs58::encode(verifying_key.as_bytes()).into_string();

    let mut kp64 = Zeroizing::new([0u8; 64]);
    kp64[..32].copy_from_slice(signing_key.as_bytes());
    kp64[32..].copy_from_slice(verifying_key.as_bytes());
    let pk58 = Zeroizing::new(bs58::encode(&*kp64).into_string());

    ek.key.zeroize();
    ek.chain_code.zeroize();

    Ok(DerivedWallet {
        coin: "SOL".into(),
        address: addr,
        private_key_display: pk58,
        private_key_hex: None,
        path: path_str,
        extra: Some("SLIP-0010 Ed25519; Base58 64-byte keypair (Phantom-compatible)".into()),
    })
}

fn btc_segwit(seed: &[u8], account: u32, index: u32) -> Result<DerivedWallet> {
    let path = format!("m/84'/0'/{account}'/0/{index}");
    let sk = derive_secp_private_key(seed, &path)?;
    let mut sk_bytes = sk.secret_bytes();
    let secp = secp();
    let btc_priv = BtcPrivateKey::new(sk, Network::Bitcoin);
    let pk = CompressedPublicKey::from_private_key(&secp, &btc_priv)
        .context("BTC compressed pubkey")?;
    let addr = Address::p2wpkh(&pk, Network::Bitcoin);
    let addr_str = addr.to_string();
    let wif = Zeroizing::new(btc_priv.to_wif());
    let hex_key = Zeroizing::new(hex::encode(sk_bytes));
    sk_bytes.zeroize();

    Ok(DerivedWallet {
        coin: "BTC".into(),
        address: addr_str,
        private_key_display: wif,
        private_key_hex: Some(hex_key),
        path: path.clone(),
        extra: Some("Native SegWit (BIP84 P2WPKH)".into()),
    })
}

fn btc_taproot(seed: &[u8], account: u32, index: u32) -> Result<DerivedWallet> {
    let path = format!("m/86'/0'/{account}'/0/{index}");
    let sk = derive_secp_private_key(seed, &path)?;
    let mut sk_bytes = sk.secret_bytes();
    let secp = secp();
    let btc_priv = BtcPrivateKey::new(sk, Network::Bitcoin);
    let kp = Keypair::from_secret_key(&secp, &btc_priv.inner);
    let (xonly, _) = kp.x_only_public_key();
    let addr: Address<NetworkChecked> = Address::p2tr(&secp, xonly, None, Network::Bitcoin);
    let addr_str = addr.to_string();
    let wif = Zeroizing::new(btc_priv.to_wif());
    let hex_key = Zeroizing::new(hex::encode(sk_bytes));
    sk_bytes.zeroize();

    Ok(DerivedWallet {
        coin: "BTC (Taproot)".into(),
        address: addr_str,
        private_key_display: wif,
        private_key_hex: Some(hex_key),
        path: path.clone(),
        extra: Some("Taproot (BIP86 key-path only)".into()),
    })
}

fn eth_wallet(seed: &[u8], account: u32, index: u32) -> Result<DerivedWallet> {
    let path = format!("m/44'/60'/{account}'/0/{index}");
    let sk = derive_secp_private_key(seed, &path)?;
    let mut sk_bytes = sk.secret_bytes();
    let mut b32 = [0u8; 32];
    b32.copy_from_slice(&sk_bytes);
    let raw = keccak_eth_address(&b32)?;
    let addr = eth_checksum_address(&raw);
    let hex_key = Zeroizing::new(hex::encode(sk_bytes));
    b32.zeroize();
    sk_bytes.zeroize();
    Ok(DerivedWallet {
        coin: "ETH".into(),
        address: addr,
        private_key_display: hex_key.clone(),
        private_key_hex: Some(hex_key),
        path,
        extra: Some(
            "Same 0x on all EVM chains (ETH, BNB/BSC, Polygon, Arb, OP, Base, Avalanche C-Chain, …); USDT ERC-20/BEP-20"
                .into(),
        ),
    })
}

/// Cosmos Hub account address (Bech32 `cosmos...`).
/// Algorithm: Bech32(`cosmos`, ripemd160(sha256(compressed_pubkey))).
fn atom_wallet(seed: &[u8], account: u32, index: u32) -> Result<DerivedWallet> {
    let path = format!("m/44'/118'/{account}'/0/{index}");
    let sk = derive_secp_private_key(seed, &path)?;
    let mut sk_bytes = sk.secret_bytes();
    let secp = secp();
    let pk = PublicKey::from_secret_key(&secp, &sk);
    let compressed = pk.serialize();
    let sha = sha256::Hash::hash(&compressed);
    let rip = ripemd160::Hash::hash(sha.as_byte_array());
    let hrp = Hrp::parse("cosmos").context("cosmos hrp")?;
    let addr = encode::<Bech32>(hrp, rip.as_byte_array()).context("cosmos bech32 encode")?;
    let hex_key = Zeroizing::new(hex::encode(sk_bytes));
    sk_bytes.zeroize();
    Ok(DerivedWallet {
        coin: "ATOM (Cosmos Hub)".into(),
        address: addr,
        private_key_display: hex_key.clone(),
        private_key_hex: Some(hex_key),
        path,
        extra: Some("BIP44 coin type 118; Keplr/Cosmostation-style path".into()),
    })
}

fn trx_wallet(seed: &[u8], account: u32, index: u32) -> Result<DerivedWallet> {
    let path = format!("m/44'/195'/{account}'/0/{index}");
    let sk = derive_secp_private_key(seed, &path)?;
    let mut sk_bytes = sk.secret_bytes();
    let mut b32 = [0u8; 32];
    b32.copy_from_slice(&sk_bytes);
    let addr_body = keccak_tron_address(&b32)?;
    let mut payload = Vec::with_capacity(21);
    payload.push(0x41);
    payload.extend_from_slice(&addr_body);
    let addr = tron_base58check(&payload);
    let hex_key = Zeroizing::new(hex::encode(sk_bytes));
    b32.zeroize();
    sk_bytes.zeroize();
    Ok(DerivedWallet {
        coin: "TRX".into(),
        address: addr,
        private_key_display: hex_key.clone(),
        private_key_hex: Some(hex_key),
        path,
        extra: Some("USDT TRC-20".into()),
    })
}

fn verify_determinism(
    coin: Coin,
    seed: &[u8],
    btc_kind: BtcAddressKind,
    account: u32,
    index: u32,
    original: &DerivedWallet,
) -> Result<()> {
    let check = match coin {
        Coin::Btc => {
            match btc_kind {
                BtcAddressKind::Segwit => btc_segwit(seed, account, index)?.address,
                BtcAddressKind::Taproot => btc_taproot(seed, account, index)?.address,
                BtcAddressKind::Both => {
                    return Ok(());
                }
            }
        }
        Coin::Eth => eth_wallet(seed, account, index)?.address,
        Coin::Sol => solana_derive(seed, account)?.address,
        Coin::Trx => trx_wallet(seed, account, index)?.address,
        Coin::Atom => atom_wallet(seed, account, index)?.address,
    };
    if check != original.address {
        anyhow::bail!(
            "{} self-check FAILED: address mismatch on re-derive",
            original.coin
        );
    }
    Ok(())
}

pub fn derive_all(
    seed: &[u8],
    coins: &[Coin],
    btc_kind: BtcAddressKind,
    account: u32,
    index: u32,
    verify: bool,
) -> Result<Vec<DerivedWallet>> {
    let mut wallets = Vec::new();
    for c in coins {
        match c {
            Coin::Btc => match btc_kind {
                BtcAddressKind::Segwit => {
                    let w = btc_segwit(seed, account, index)?;
                    if verify {
                        verify_determinism(Coin::Btc, seed, BtcAddressKind::Segwit, account, index, &w)?;
                    }
                    wallets.push(w);
                }
                BtcAddressKind::Taproot => {
                    let w = btc_taproot(seed, account, index)?;
                    if verify {
                        verify_determinism(Coin::Btc, seed, BtcAddressKind::Taproot, account, index, &w)?;
                    }
                    wallets.push(w);
                }
                BtcAddressKind::Both => {
                    let w1 = btc_segwit(seed, account, index)?;
                    let w2 = btc_taproot(seed, account, index)?;
                    if verify {
                        verify_determinism(Coin::Btc, seed, BtcAddressKind::Segwit, account, index, &w1)?;
                        verify_determinism(Coin::Btc, seed, BtcAddressKind::Taproot, account, index, &w2)?;
                    }
                    wallets.push(w1);
                    wallets.push(w2);
                }
            },
            Coin::Eth => {
                let w = eth_wallet(seed, account, index)?;
                if verify {
                    verify_determinism(Coin::Eth, seed, btc_kind, account, index, &w)?;
                }
                wallets.push(w);
            }
            Coin::Sol => {
                let w = solana_derive(seed, account)?;
                if verify {
                    verify_determinism(Coin::Sol, seed, btc_kind, account, index, &w)?;
                }
                wallets.push(w);
            }
            Coin::Trx => {
                let w = trx_wallet(seed, account, index)?;
                if verify {
                    verify_determinism(Coin::Trx, seed, btc_kind, account, index, &w)?;
                }
                wallets.push(w);
            }
            Coin::Atom => {
                let w = atom_wallet(seed, account, index)?;
                if verify {
                    verify_determinism(Coin::Atom, seed, btc_kind, account, index, &w)?;
                }
                wallets.push(w);
            }
        }
    }
    Ok(wallets)
}
