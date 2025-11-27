# Offline Cryptocurrency Wallet Generator

一个安全的离线加密货币钱包生成器，支持 BTC、ETH、SOL 和 USDT (TRC-20)。

## 🔐 安全须知

**重要：请务必遵循以下安全准则！**

1. **断网运行**：在完全断开网络的电脑上运行此程序
2. **保密助记词**：永远不要与任何人分享你的助记词或私钥
3. **纸质备份**：将助记词写在纸上，不要保存在任何电子设备中
4. **多重备份**：制作 2-3 份备份，存放在不同的安全位置
5. **验证地址**：使用前先用小额测试转账验证地址正确性

## 📦 安装依赖

在联网状态下安装依赖（安装完成后断网）：

```bash
# 创建虚拟环境（推荐）
python3 -m venv venv
source venv/bin/activate  # macOS/Linux
# 或 venv\Scripts\activate  # Windows

# 安装依赖
pip install -r requirements.txt

# 可选：安装 SOL 支持
pip install pynacl
```

## 🚀 使用方法

### 1. 断开网络连接

```bash
# macOS
networksetup -setairportpower en0 off

# 或手动关闭 WiFi / 拔掉网线
```

### 2. 运行程序

```bash
python wallet_generator.py
```

### 3. 选择操作

- **选项 1**：生成新钱包（创建新的助记词）
- **选项 2**：从现有助记词恢复钱包

### 4. 记录信息

程序会显示：
- 24 个助记词（**必须手写记录！**）
- BTC 地址（Native SegWit，bc1 开头）
- ETH 地址（0x 开头，同时支持 USDT ERC-20）
- SOL 地址
- TRX 地址（用于 USDT TRC-20，手续费最低）

## 📋 输出示例

```
═══════════════════════════════════════════════════════════
  🔐 YOUR MNEMONIC PHRASE (WRITE THIS DOWN!)
═══════════════════════════════════════════════════════════
   1. abandon      2. ability      3. able         4. about
   5. above        6. absent       7. absorb       8. abstract
   ... (共 24 个单词)
═══════════════════════════════════════════════════════════

────────────────────────────────────────────────────────────
  BTC Wallet
────────────────────────────────────────────────────────────
  Address:     bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh
  Private Key: L5EZftvrYaSu...
  Path:        m/84'/0'/0'/0/0
  Type:        Native SegWit (P2WPKH)

────────────────────────────────────────────────────────────
  ETH Wallet
────────────────────────────────────────────────────────────
  Address:     0x1234567890abcdef1234567890abcdef12345678
  Private Key: abc123...
  Path:        m/44'/60'/0'/0/0
  Note:        This address also works for USDT (ERC-20)

... (SOL, TRX 地址)
```

## 🪙 支持的币种

| 币种 | 地址格式 | 用途 |
|------|---------|------|
| **BTC** | bc1... (Native SegWit) | 比特币 |
| **ETH** | 0x... | 以太坊 / USDT ERC-20 |
| **SOL** | Base58 | Solana |
| **TRX** | T... | 波场 / USDT TRC-20 (推荐) |

## 💡 USDT 收款建议

USDT 有多种网络版本，推荐使用 **TRC-20**：

| 网络 | 地址 | 手续费 | 推荐 |
|------|------|--------|------|
| TRC-20 (Tron) | T 开头 | ~$1 | ⭐ 推荐 |
| ERC-20 (Ethereum) | 0x 开头 | $5-50 | |
| BEP-20 (BSC) | 0x 开头 | ~$0.5 | |

## 🔧 技术细节

### 派生路径 (BIP44/BIP84)

| 币种 | 派生路径 | 标准 |
|------|---------|------|
| BTC | m/84'/0'/0'/0/0 | BIP84 (Native SegWit) |
| ETH | m/44'/60'/0'/0/0 | BIP44 |
| SOL | m/44'/501'/0'/0' | BIP44 |
| TRX | m/44'/195'/0'/0/0 | BIP44 |

### 使用的库

- `mnemonic`: BIP39 助记词生成
- `ecdsa`: ECDSA 签名算法
- `eth-keys`: 以太坊密钥处理
- `base58`: Base58 编码
- `pycryptodome`: 加密算法

## ⚠️ 免责声明

- 本工具仅供学习和个人使用
- 使用本工具生成的钱包，风险自负
- 请确保在安全的离线环境中使用
- 作者不对任何资产损失负责

## 📄 许可证

MIT License

