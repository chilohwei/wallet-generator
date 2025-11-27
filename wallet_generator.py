#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Offline Cryptocurrency Wallet Generator
========================================
Securely generate BTC, ETH, SOL, and USDT (TRC20) wallet addresses offline.

IMPORTANT SECURITY NOTES:
1. Run this script ONLY on an air-gapped (never connected to internet) computer
2. Never share your mnemonic phrase or private keys with anyone
3. Store your mnemonic phrase on paper, not digitally
4. Make multiple backups and store them in different secure locations

Author: Chiloh
Date: 2025-11-27
License: MIT
"""

import os
import sys
import hashlib
import secrets
from typing import Tuple, Optional
from datetime import datetime

# BIP39 Mnemonic
from mnemonic import Mnemonic

# ECDSA for key generation
from ecdsa import SECP256k1, SigningKey

# Base58 encoding
import base58

# Ethereum
from eth_keys import keys as eth_keys

# Keccak256 hash (for Ethereum and Tron)
from Crypto.Hash import keccak


class WalletGenerator:
    """Offline wallet generator for multiple cryptocurrencies."""
    
    # BIP44 coin types
    COIN_TYPE_BTC = 0
    COIN_TYPE_ETH = 60
    COIN_TYPE_SOL = 501
    COIN_TYPE_TRX = 195
    
    def __init__(self, mnemonic: Optional[str] = None, passphrase: str = ""):
        """
        Initialize the wallet generator.
        
        Args:
            mnemonic: Optional existing mnemonic phrase. If None, generates a new one.
            passphrase: Optional BIP39 passphrase for extra security.
        """
        self.mnemo = Mnemonic("english")
        self.passphrase = passphrase
        
        if mnemonic:
            if not self.mnemo.check(mnemonic):
                raise ValueError("Invalid mnemonic phrase!")
            self.mnemonic = mnemonic
        else:
            # Generate a new 24-word mnemonic (256 bits of entropy)
            self.mnemonic = self.mnemo.generate(strength=256)
        
        # Generate seed from mnemonic
        self.seed = self.mnemo.to_seed(self.mnemonic, passphrase=self.passphrase)
    
    def _hmac_sha512(self, key: bytes, data: bytes) -> bytes:
        """HMAC-SHA512 hash function."""
        import hmac
        return hmac.new(key, data, hashlib.sha512).digest()
    
    def _derive_master_key(self) -> Tuple[bytes, bytes]:
        """Derive master private key and chain code from seed (BIP32)."""
        I = self._hmac_sha512(b"Bitcoin seed", self.seed)
        return I[:32], I[32:]  # private_key, chain_code
    
    def _derive_child_key(self, parent_key: bytes, parent_chain: bytes, 
                          index: int, hardened: bool = False) -> Tuple[bytes, bytes]:
        """Derive child key using BIP32."""
        if hardened:
            index += 0x80000000
            data = b'\x00' + parent_key + index.to_bytes(4, 'big')
        else:
            # Get public key from private key
            sk = SigningKey.from_string(parent_key, curve=SECP256k1)
            vk = sk.get_verifying_key()
            public_key = b'\x02' + vk.to_string()[:32] if vk.to_string()[32] % 2 == 0 else b'\x03' + vk.to_string()[:32]
            data = public_key + index.to_bytes(4, 'big')
        
        I = self._hmac_sha512(parent_chain, data)
        child_key = (int.from_bytes(I[:32], 'big') + int.from_bytes(parent_key, 'big')) % SECP256k1.order
        return child_key.to_bytes(32, 'big'), I[32:]
    
    def _derive_path(self, path: str) -> bytes:
        """
        Derive private key from BIP44 path.
        
        Args:
            path: BIP44 path like "m/44'/0'/0'/0/0"
        
        Returns:
            Private key bytes
        """
        parts = path.split('/')
        if parts[0] != 'm':
            raise ValueError("Path must start with 'm'")
        
        key, chain = self._derive_master_key()
        
        for part in parts[1:]:
            hardened = part.endswith("'")
            index = int(part.rstrip("'"))
            key, chain = self._derive_child_key(key, chain, index, hardened)
        
        return key
    
    def _sha256(self, data: bytes) -> bytes:
        """SHA256 hash."""
        return hashlib.sha256(data).digest()
    
    def _ripemd160(self, data: bytes) -> bytes:
        """RIPEMD160 hash."""
        h = hashlib.new('ripemd160')
        h.update(data)
        return h.digest()
    
    def _keccak256(self, data: bytes) -> bytes:
        """Keccak256 hash (used by Ethereum and Tron)."""
        k = keccak.new(digest_bits=256)
        k.update(data)
        return k.digest()
    
    # ==================== Bitcoin (BTC) ====================
    
    def generate_btc_address(self, account: int = 0, index: int = 0) -> dict:
        """
        Generate Bitcoin address (Native SegWit - bc1 prefix).
        
        Args:
            account: Account index (default 0)
            index: Address index (default 0)
        
        Returns:
            Dict with address, private_key (WIF), and public_key
        """
        # BIP84 path for Native SegWit: m/84'/0'/account'/0/index
        path = f"m/84'/0'/{account}'/0/{index}"
        private_key = self._derive_path(path)
        
        # Get public key
        sk = SigningKey.from_string(private_key, curve=SECP256k1)
        vk = sk.get_verifying_key()
        
        # Compressed public key
        prefix = b'\x02' if vk.to_string()[32] % 2 == 0 else b'\x03'
        public_key = prefix + vk.to_string()[:32]
        
        # Native SegWit address (Bech32)
        pubkey_hash = self._ripemd160(self._sha256(public_key))
        address = self._bech32_encode("bc", 0, pubkey_hash)
        
        # WIF (Wallet Import Format) for private key
        wif = self._private_key_to_wif(private_key, compressed=True)
        
        return {
            "coin": "BTC",
            "address": address,
            "private_key_wif": wif,
            "private_key_hex": private_key.hex(),
            "public_key": public_key.hex(),
            "path": path,
            "type": "Native SegWit (P2WPKH)"
        }
    
    def _private_key_to_wif(self, private_key: bytes, compressed: bool = True) -> str:
        """Convert private key to WIF format."""
        # Mainnet prefix
        prefix = b'\x80'
        suffix = b'\x01' if compressed else b''
        
        extended = prefix + private_key + suffix
        checksum = self._sha256(self._sha256(extended))[:4]
        
        return base58.b58encode(extended + checksum).decode()
    
    def _bech32_encode(self, hrp: str, witver: int, witprog: bytes) -> str:
        """Encode a Bech32 address."""
        CHARSET = "qpzry9x8gf2tvdw0s3jn54khce6mua7l"
        
        def bech32_polymod(values):
            GEN = [0x3b6a57b2, 0x26508e6d, 0x1ea119fa, 0x3d4233dd, 0x2a1462b3]
            chk = 1
            for v in values:
                b = chk >> 25
                chk = ((chk & 0x1ffffff) << 5) ^ v
                for i in range(5):
                    chk ^= GEN[i] if ((b >> i) & 1) else 0
            return chk
        
        def bech32_hrp_expand(hrp):
            return [ord(x) >> 5 for x in hrp] + [0] + [ord(x) & 31 for x in hrp]
        
        def bech32_create_checksum(hrp, data):
            values = bech32_hrp_expand(hrp) + data
            polymod = bech32_polymod(values + [0, 0, 0, 0, 0, 0]) ^ 1
            return [(polymod >> 5 * (5 - i)) & 31 for i in range(6)]
        
        def convertbits(data, frombits, tobits, pad=True):
            acc = 0
            bits = 0
            ret = []
            maxv = (1 << tobits) - 1
            for value in data:
                acc = (acc << frombits) | value
                bits += frombits
                while bits >= tobits:
                    bits -= tobits
                    ret.append((acc >> bits) & maxv)
            if pad and bits:
                ret.append((acc << (tobits - bits)) & maxv)
            return ret
        
        data = [witver] + convertbits(witprog, 8, 5)
        combined = data + bech32_create_checksum(hrp, data)
        return hrp + "1" + "".join([CHARSET[d] for d in combined])
    
    # ==================== Ethereum (ETH) ====================
    
    def generate_eth_address(self, account: int = 0, index: int = 0) -> dict:
        """
        Generate Ethereum address.
        
        Args:
            account: Account index (default 0)
            index: Address index (default 0)
        
        Returns:
            Dict with address, private_key, and public_key
        """
        # BIP44 path for Ethereum: m/44'/60'/account'/0/index
        path = f"m/44'/60'/{account}'/0/{index}"
        private_key = self._derive_path(path)
        
        # Generate Ethereum address using eth-keys
        pk = eth_keys.PrivateKey(private_key)
        public_key = pk.public_key
        address = public_key.to_checksum_address()
        
        return {
            "coin": "ETH",
            "address": address,
            "private_key": private_key.hex(),
            "public_key": public_key.to_hex(),
            "path": path,
            "note": "This address also works for USDT (ERC-20)"
        }
    
    # ==================== Solana (SOL) ====================
    
    def generate_sol_address(self, account: int = 0) -> dict:
        """
        Generate Solana address.
        
        Args:
            account: Account index (default 0)
        
        Returns:
            Dict with address and private_key
        """
        try:
            from solders.keypair import Keypair
            
            # BIP44 path for Solana: m/44'/501'/account'/0'
            path = f"m/44'/501'/{account}'/0'"
            private_key = self._derive_path(path)
            
            # Solana uses Ed25519, need to derive from seed
            # For simplicity, we use the derived key as seed for Ed25519
            keypair = Keypair.from_seed(private_key)
            
            return {
                "coin": "SOL",
                "address": str(keypair.pubkey()),
                "private_key": base58.b58encode(bytes(keypair)).decode(),
                "path": path,
                "note": "Private key is in Base58 format"
            }
        except ImportError:
            # Fallback: manual Ed25519 implementation
            return self._generate_sol_address_fallback(account)
    
    def _generate_sol_address_fallback(self, account: int = 0) -> dict:
        """Fallback Solana address generation without solders library."""
        import nacl.signing
        
        path = f"m/44'/501'/{account}'/0'"
        seed = self._derive_path(path)
        
        # Generate Ed25519 keypair
        signing_key = nacl.signing.SigningKey(seed)
        verify_key = signing_key.verify_key
        
        # Solana address is the public key in Base58
        address = base58.b58encode(bytes(verify_key)).decode()
        
        # Full keypair (64 bytes: 32 private + 32 public)
        full_keypair = bytes(signing_key) + bytes(verify_key)
        private_key = base58.b58encode(full_keypair).decode()
        
        return {
            "coin": "SOL",
            "address": address,
            "private_key": private_key,
            "path": path,
            "note": "Private key is in Base58 format (64 bytes keypair)"
        }
    
    # ==================== Tron / USDT TRC20 ====================
    
    def generate_trx_address(self, account: int = 0, index: int = 0) -> dict:
        """
        Generate Tron (TRX) address for USDT TRC-20.
        
        Args:
            account: Account index (default 0)
            index: Address index (default 0)
        
        Returns:
            Dict with address and private_key
        """
        # BIP44 path for Tron: m/44'/195'/account'/0/index
        path = f"m/44'/195'/{account}'/0/{index}"
        private_key = self._derive_path(path)
        
        # Get public key (uncompressed)
        sk = SigningKey.from_string(private_key, curve=SECP256k1)
        vk = sk.get_verifying_key()
        public_key = vk.to_string()  # 64 bytes (x + y coordinates)
        
        # Tron address: Keccak256(public_key)[12:] with 0x41 prefix
        address_bytes = self._keccak256(public_key)[12:]
        address_with_prefix = b'\x41' + address_bytes
        
        # Add checksum (double SHA256)
        checksum = self._sha256(self._sha256(address_with_prefix))[:4]
        address = base58.b58encode(address_with_prefix + checksum).decode()
        
        return {
            "coin": "TRX",
            "address": address,
            "private_key": private_key.hex(),
            "path": path,
            "note": "Use this address for USDT (TRC-20) - Lowest gas fees!"
        }


def print_banner():
    """Print the application banner."""
    banner = """
╔══════════════════════════════════════════════════════════════════╗
║                                                                  ║
║     OFFLINE CRYPTOCURRENCY WALLET GENERATOR                      ║
║     ─────────────────────────────────────────                    ║
║     Supports: BTC | ETH | SOL | USDT (TRC-20)                   ║
║                                                                  ║
║     ⚠️  SECURITY WARNING:                                        ║
║     • Run this ONLY on an air-gapped computer                   ║
║     • NEVER share your mnemonic or private keys                 ║
║     • Store backups on paper, not digitally                     ║
║                                                                  ║
╚══════════════════════════════════════════════════════════════════╝
    """
    print(banner)


def print_wallet_info(wallet: dict):
    """Pretty print wallet information."""
    print(f"\n{'─' * 60}")
    print(f"  {wallet['coin']} Wallet")
    print(f"{'─' * 60}")
    print(f"  Address:     {wallet['address']}")
    print(f"  Private Key: {wallet.get('private_key_wif') or wallet.get('private_key')}")
    if wallet.get('private_key_hex'):
        print(f"  Private Key (Hex): {wallet['private_key_hex']}")
    print(f"  Path:        {wallet['path']}")
    if wallet.get('type'):
        print(f"  Type:        {wallet['type']}")
    if wallet.get('note'):
        print(f"  Note:        {wallet['note']}")


def save_to_markdown(mnemonic: str, wallets: list, filename: str = "wallet.md"):
    """
    Save wallet information to a markdown file.
    
    Args:
        mnemonic: The mnemonic phrase
        wallets: List of wallet dictionaries
        filename: Output filename (default: wallet.md)
    """
    timestamp = datetime.now().strftime("%Y-%m-%d %H:%M:%S")
    
    content = f"""# Cryptocurrency Wallet Backup

> Generated: {timestamp}
> 
> **SECURITY WARNING**: Keep this file secure and never share it with anyone!

---

## Mnemonic Phrase

> **IMPORTANT**: Write this down on paper and store securely!

"""
    
    words = mnemonic.split()
    content += "| # | Word | # | Word | # | Word | # | Word |\n"
    content += "|---|------|---|------|---|------|---|------|\n"
    
    for i in range(0, len(words), 4):
        row = "|"
        for j in range(4):
            if i + j < len(words):
                row += f" {i + j + 1} | {words[i + j]} |"
            else:
                row += " | |"
        content += row + "\n"
    
    content += "\n---\n\n## Wallet Addresses\n"
    
    for wallet in wallets:
        coin = wallet['coin']
        content += f"\n### {coin} Wallet\n\n"
        content += f"- **Address**: `{wallet['address']}`\n"
        
        private_key = wallet.get('private_key_wif') or wallet.get('private_key')
        content += f"- **Private Key**: `{private_key}`\n"
        
        if wallet.get('private_key_hex'):
            content += f"- **Private Key (Hex)**: `{wallet['private_key_hex']}`\n"
        
        content += f"- **Path**: `{wallet['path']}`\n"
        
        if wallet.get('type'):
            content += f"- **Type**: {wallet['type']}\n"
        
        if wallet.get('note'):
            content += f"- **Note**: {wallet['note']}\n"
    
    content += "\n---\n\n"
    content += "> This file was generated by Offline Cryptocurrency Wallet Generator\n"
    
    with open(filename, 'w', encoding='utf-8') as f:
        f.write(content)
    
    print(f"\n  Wallet info saved to: {filename}")


def main():
    """Main entry point."""
    print_banner()
    
    # Check if running offline (optional warning)
    try:
        import socket
        socket.create_connection(("8.8.8.8", 53), timeout=1)
        print("\n⚠️  WARNING: Internet connection detected!")
        print("   For maximum security, disconnect from the internet before generating wallets.\n")
        response = input("Continue anyway? (yes/no): ").strip().lower()
        if response != 'yes':
            print("Exiting. Please disconnect from the internet and try again.")
            sys.exit(0)
    except OSError:
        print("\n✅ No internet connection detected. Safe to proceed.\n")
    
    # Ask user for options
    print("\nOptions:")
    print("  1. Generate NEW wallet (new mnemonic)")
    print("  2. Restore wallet from existing mnemonic")
    
    choice = input("\nEnter choice (1 or 2): ").strip()
    
    mnemonic = None
    passphrase = ""
    
    if choice == "2":
        print("\nEnter your 12 or 24 word mnemonic phrase:")
        mnemonic = input().strip()
        print("\nEnter passphrase (optional, press Enter to skip):")
        passphrase = input()
    
    # Generate wallets
    try:
        generator = WalletGenerator(mnemonic=mnemonic, passphrase=passphrase)
    except ValueError as e:
        print(f"\n❌ Error: {e}")
        sys.exit(1)
    
    # Display mnemonic
    print("\n" + "═" * 60)
    print("  🔐 YOUR MNEMONIC PHRASE (WRITE THIS DOWN!)")
    print("═" * 60)
    
    words = generator.mnemonic.split()
    for i in range(0, len(words), 4):
        line = "  "
        for j in range(4):
            if i + j < len(words):
                line += f"{i + j + 1:2}. {words[i + j]:<12}"
        print(line)
    
    print("═" * 60)
    print("  ⚠️  NEVER share this phrase with anyone!")
    print("  ⚠️  Write it down on paper and store securely!")
    print("═" * 60)
    
    # Generate all addresses
    print("\n\n📬 GENERATED WALLET ADDRESSES")
    print("═" * 60)
    
    wallets = []
    
    # BTC
    btc_wallet = generator.generate_btc_address()
    print_wallet_info(btc_wallet)
    wallets.append(btc_wallet)
    
    # ETH
    eth_wallet = generator.generate_eth_address()
    print_wallet_info(eth_wallet)
    wallets.append(eth_wallet)
    
    # SOL
    try:
        sol_wallet = generator.generate_sol_address()
        print_wallet_info(sol_wallet)
        wallets.append(sol_wallet)
    except Exception as e:
        print(f"\n  SOL generation failed: {e}")
        print("   Install 'pynacl' package: pip install pynacl")
    
    # TRX (USDT TRC-20)
    trx_wallet = generator.generate_trx_address()
    print_wallet_info(trx_wallet)
    wallets.append(trx_wallet)
    
    # Save to markdown file
    save_to_markdown(generator.mnemonic, wallets)
    
    print("\n" + "=" * 60)
    print("  All wallets generated successfully!")
    print("  Remember to backup your mnemonic phrase securely!")
    print("=" * 60 + "\n")


if __name__ == "__main__":
    main()

