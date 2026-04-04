# wallet-generator

离线多链 HD 钱包地址生成器。**Rust** 单二进制，支持 **BTC（BIP84 SegWit + BIP86 Taproot）**、**ETH**、**SOL（SLIP-0010 Ed25519）**、**TRX**。

## 安全设计

| 措施 | 说明 |
|------|------|
| **OS 熵源** | 熵直接来自 `OsRng`（`getrandom` → `/dev/urandom` / `BCryptGenRandom`），不经 userspace PRNG |
| **无 CVE 依赖** | 自实现 SLIP-0010 Ed25519 派生，不依赖 `slip10` crate（其传递依赖 `curve25519-dalek 3.x` 存在 CVE-2024-58262 时序侧信道） |
| **`Zeroizing<T>`** | 私钥、seed、entropy 在 drop 时自动覆写清零（`zeroize` crate） |
| **`mlock`** | Unix 上对 seed 调用 `mlock()` 防止交换到磁盘 |
| **无 CLI 敏感参数** | 助记词和 passphrase **不接受命令行参数**，防止泄露到 shell history / `ps`；passphrase 仅从 `WALLET_BIP39_PASSPHRASE` 环境变量读取 |
| **文件权限 `0600`** | Unix 上输出 markdown 仅 owner 可读写 |
| **断网检测** | 尝试 TCP 连接 `8.8.8.8:53`，联网时警告并要求确认（不能替代物理隔离） |
| **二次派生自检** | 默认开启 `--verify`：地址生成后再派生一次比对，排除瞬态故障 |

### 依赖审计

所有密码学操作使用的库：

| 库 | 版本 | 用途 |
|----|------|------|
| `bitcoin` (rust-bitcoin) | 0.32 | BIP32 HD 派生 + secp256k1 + Bech32 编址 |
| `k256` (RustCrypto) | 0.13 | ETH/TRX 的 secp256k1 公钥推导 |
| `ed25519-dalek` | 2.2 → `curve25519-dalek 4.1.3` | SOL Ed25519 签名密钥对 |
| `sha2` / `sha3` / `hmac` (RustCrypto) | 0.10 / 0.10 / 0.12 | SHA-256、Keccak-256、HMAC-SHA512 |
| `bip39` | 2.2 | BIP39 助记词编解码 |
| `getrandom` + `rand_core` | 0.2 / 0.6 | OS 级 CSPRNG |
| `zeroize` | 1.8 | 内存清零 |

**不含**：`rand`（userspace PRNG）、`slip10`、`curve25519-dalek 3.x`、任何网络库。

## 构建

```bash
cargo build --release
# 产物：target/release/wallet-generator
```

## 用法

### 全局选项

| 选项 | 说明 |
|------|------|
| `--skip-network-check` | 不探测 `8.8.8.8:53`；脚本/CI 或已确认离线时使用 |
| `-h` / `--help` | 帮助；子命令帮助：`new --help`、`restore --help` |
| `-V` / `--version` | 版本号 |

链名称与稳定币（本工具不单独列 `usdt`，按网络用 ETH/TRX）：

| 资产 | `--coins` 里写什么 | 收款地址 |
|------|-------------------|----------|
| BTC | `btc` | `bc1…`（SegWit）或 `bc1p…`（Taproot） |
| ETH / **USDT ERC-20** | `eth` | 同一 `0x…` 地址 |
| SOL | `sol` | Base58 公钥地址 |
| TRX / **USDT TRC-20** | `trx` | 同一 `T…` 地址 |

`--coins` 为**一个逗号分隔字符串**，例如 `btc,eth,sol,trx`（默认即四链；不要拆成多个 `--coins` 重复传参）。

### 交互模式（无子命令）

```bash
./target/release/wallet-generator
# 已离线或自动化时：
./target/release/wallet-generator --skip-network-check
```

### 子命令：`new`（新建助记词并派生）

```text
wallet-generator new [OPTIONS]
```

```bash
# 示例：BTC + ETH（含 ERC-20 USDT）+ SOL + TRX（含 TRC-20 USDT），SegWit + Taproot 两种 BTC
./target/release/wallet-generator new \
  --skip-network-check \
  --words 24 \
  --coins btc,eth,sol,trx \
  --btc-kind both \
  --account 0 \
  --index 0 \
  --output wallet.md

# 只要一种 BTC 地址（省输出）
./target/release/wallet-generator new \
  --skip-network-check \
  --coins btc,eth,sol,trx \
  --btc-kind segwit \
  --output wallet.md

# 仅打印 JSON，不落盘
./target/release/wallet-generator new \
  --skip-network-check \
  --coins btc,eth,sol,trx \
  --btc-kind segwit \
  --json \
  --stdout-only

# 助记词/私钥不打印到终端（仍会写 --output，除非再加 --stdout-only）
./target/release/wallet-generator new \
  --skip-network-check \
  --coins btc,eth,sol,trx \
  --quiet-sensitive \
  --output wallet.md
```

| 选项 | 默认值 | 说明 |
|------|--------|------|
| `--words` | `24` | `12` / `15` / `18` / `21` / `24` |
| `--coins` | `btc,eth,sol,trx` | 逗号分隔：`btc`,`eth`,`sol`,`trx` |
| `--btc-kind` | `both` | `segwit`（BIP84）/ `taproot`（BIP86）/ `both`（各一条 BTC） |
| `--account` | `0` | HD `account` 下标（各协议路径中 `{account}'`） |
| `--index` | `0` | 仅 **BTC/ETH/TRX** 的地址序号（路径末段）；**SOL** 仍用 SLIP 路径中的固定 `0'` |
| `--output` | `wallet.md` | 备份 markdown；Unix 上 `0600` |
| `--quiet-sensitive` | 关 | 不向 stdout 打印助记词与私钥 |
| `--json` | 关 | stdout 输出 JSON |
| `--stdout-only` | 关 | 不写文件 |
| `--verify` | 开 | 再派生一遍做一致性校验 |
| `--no-verify` | 关 | 关闭自检（不推荐） |

### 子命令：`restore`（从已有助记词恢复）

助记词**只从标准输入读一行**（不要用 `--mnemonic`，避免进 shell 历史）。

```text
wallet-generator restore [OPTIONS]
```

```bash
# 单行助记词可用管道（注意不要多行、不要多余空格）
printf '%s\n' "word1 word2 ... word24" | ./target/release/wallet-generator restore \
  --skip-network-check \
  --coins btc,eth,sol,trx \
  --btc-kind segwit \
  --output restored.md

# 多词、防历史：在终端里直接跑 restore，按提示粘贴一行后回车
./target/release/wallet-generator restore --skip-network-check --coins eth,trx
```

### BIP39 扩展密码（passphrase）

仅通过环境变量传入（**不要**放进命令行参数）：

```bash
export WALLET_BIP39_PASSPHRASE='your_optional_secret'
./target/release/wallet-generator new --skip-network-check --output wallet.md
printf '%s\n' "word1 ... word24" | ./target/release/wallet-generator restore --skip-network-check
```

## 派生路径

`--account`、`--index` 会替换下表中对应数字（**SOL** 仅 `account` 参与路径：`m/44'/501'/{account}'/0'`）。

| 链 | 路径（默认 account=0, index=0） | 标准 |
|----|----------------------------------|------|
| BTC SegWit | `m/84'/0'/{account}'/0/{index}` | BIP84 P2WPKH |
| BTC Taproot | `m/86'/0'/{account}'/0/{index}` | BIP86 |
| ETH | `m/44'/60'/{account}'/0/{index}` | BIP44 |
| SOL | `m/44'/501'/{account}'/0'` | SLIP-0010 Ed25519 |
| TRX | `m/44'/195'/{account}'/0/{index}` | BIP44 |

## 许可证

MIT
