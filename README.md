# wallet-generator

离线多链 HD 钱包地址生成器。**Rust** 单二进制，支持 **BTC**（BIP84 / BIP86）、**ETH 及全部 EVM 同款 `0x` 地址**（含 BNB/BSC、Polygon 等）、**SOL**（SLIP-0010）、**TRX**、**Cosmos Hub ATOM**（`cosmos1…` Bech32）。导出的 `wallet.md` / `--json` 含 **USDT 等多链收款说明**（英文段落，便于直接给付款方看）。

**无法**在单一工具里覆盖「全世界每一条公链」的不同编码（如 TON、XRPL、Sui 等）；未列出的链需要各链专用钱包或另行实现派生。

## 安全设计

| 措施                | 说明                                                                                                                              |
| ------------------- | --------------------------------------------------------------------------------------------------------------------------------- |
| **OS 熵源**         | 熵直接来自 `OsRng`（`getrandom` → `/dev/urandom` / `BCryptGenRandom`），不经 userspace PRNG                                       |
| **无 CVE 依赖**     | 自实现 SLIP-0010 Ed25519 派生，不依赖 `slip10` crate（其传递依赖 `curve25519-dalek 3.x` 存在 CVE-2024-58262 时序侧信道）          |
| **`Zeroizing<T>`**  | 私钥、seed、entropy 在 drop 时自动覆写清零（`zeroize` crate）                                                                     |
| **`mlock`**         | Unix 上对 seed 调用 `mlock()` 防止交换到磁盘                                                                                      |
| **无 CLI 敏感参数** | 助记词和 passphrase **不接受命令行参数**，防止泄露到 shell history / `ps`；passphrase 仅从 `WALLET_BIP39_PASSPHRASE` 环境变量读取 |
| **文件权限 `0600`** | Unix 上输出 markdown 仅 owner 可读写                                                                                              |
| **断网检测**        | 尝试 TCP 连接 `8.8.8.8:53`，联网时警告并要求确认（不能替代物理隔离）                                                              |
| **二次派生自检**    | 默认开启 `--verify`：地址生成后再派生一次比对，排除瞬态故障                                                                       |

### 依赖审计

所有密码学操作使用的库：

| 库                                    | 版本                           | 用途                                    |
| ------------------------------------- | ------------------------------ | --------------------------------------- |
| `bitcoin` (rust-bitcoin)              | 0.32                           | BIP32 HD 派生 + secp256k1 + Bech32 编址 |
| `k256` (RustCrypto)                   | 0.13                           | ETH/TRX 的 secp256k1 公钥推导           |
| `ed25519-dalek`                       | 2.2 → `curve25519-dalek 4.1.3` | SOL Ed25519 签名密钥对                  |
| `sha2` / `sha3` / `hmac` (RustCrypto) | 0.10 / 0.10 / 0.12             | SHA-256、Keccak-256、HMAC-SHA512        |
| `bip39`                               | 2.2                            | BIP39 助记词编解码                      |
| `getrandom` + `rand_core`             | 0.2 / 0.6                      | OS 级 CSPRNG                            |
| `zeroize`                             | 1.8                            | 内存清零                                |
| `bech32`                              | 0.11                           | Cosmos Hub 地址编码                     |

**不含**：`rand`（userspace PRNG）、`slip10`、`curve25519-dalek 3.x`、任何网络库。

## 构建

```bash
cargo build --release
# 产物：target/release/wallet-generator
```

## 用法

### 全局选项

| 选项                   | 说明                                             |
| ---------------------- | ------------------------------------------------ |
| `--skip-network-check` | 不探测 `8.8.8.8:53`；脚本/CI 或已确认离线时使用  |
| `-h` / `--help`        | 帮助；子命令帮助：`new --help`、`restore --help` |
| `-V` / `--version`     | 版本号                                           |

链名称与稳定币（工具不单独写 `usdt` 关键字，按网络选币）：

| 资产 / 网络族                                                                           | `--coins`               | 收款地址         | 说明                                                                    |
| --------------------------------------------------------------------------------------- | ----------------------- | ---------------- | ----------------------------------------------------------------------- |
| BTC                                                                                     | `btc`                   | `bc1…` / `bc1p…` | 链上 USDT 极少，一般不用于收 USDT                                       |
| **EVM 全族**（ETH、**BNB/BSC**、Polygon、Arbitrum、Optimism、Base、Avalanche C-Chain…） | `eth`（别名 `evm`）     | **同一个** `0x…` | **USDT ERC-20 / BEP-20 等都是这个地址**；付款方必须在钱包里**选对接链** |
| SOL / **USDT SPL**                                                                      | `sol`                   | Base58           | 与 `0x`、`T…` **不同**                                                  |
| TRX / **USDT TRC-20**                                                                   | `trx`                   | `T…`             | 仅波场                                                                  |
| Cosmos Hub / **ATOM**                                                                   | `atom`（别名 `cosmos`） | `cosmos1…`       | 链上 USDT 依赖具体代币/桥，到账前请自行核对                             |

`--coins` 为**一个逗号分隔字符串**，默认 `btc,eth,sol,trx,atom`。不要拆成多个 `--coins` 重复传参（会导致解析异常）。

### 对外怎么给「USDT 地址」

- **没有**一行文字能让付款方在任意链上随便选网络都打进来；选错网络通常会**丢币**。
- **可以给一张小表**（生成的 `wallet.md` 末尾与 `--json` 的说明一致）：
  1. **一行 `0x…`**：写明「所有 EVM（以太坊、BSC、Polygon…）**地址相同**；转 USDT 时**必须选对网络**」。
  2. **一行 `T…`**：仅 TRC-20。
  3. **一行 Solana Base58**：仅 SPL。
  4. **一行 `cosmos1…`**：仅 Cosmos Hub / 你确认过的 IBC 场景。
- `--json` 里的 `deposit_hints` 字段把这些地址拆好，便于收银台或文档复用。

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
# 示例：BTC + 全 EVM 共用 0x + SOL + TRX + Cosmos Hub（默认即此组合）
./target/release/wallet-generator new \
  --skip-network-check \
  --words 24 \
  --coins btc,eth,sol,trx,atom \
  --btc-kind both \
  --account 0 \
  --index 0 \
  --output wallet.md

# 只要一种 BTC 地址（省输出）
./target/release/wallet-generator new \
  --skip-network-check \
  --coins btc,eth,sol,trx,atom \
  --btc-kind segwit \
  --output wallet.md

# 仅打印 JSON，不落盘（含 deposit_hints）
./target/release/wallet-generator new \
  --skip-network-check \
  --coins btc,eth,sol,trx,atom \
  --btc-kind segwit \
  --json \
  --stdout-only

# 助记词/私钥不打印到终端（仍会写 --output，除非再加 --stdout-only）
./target/release/wallet-generator new \
  --skip-network-check \
  --coins btc,eth,sol,trx,atom \
  --quiet-sensitive \
  --output wallet.md
```

| 选项                | 默认值                 | 说明                                                                           |
| ------------------- | ---------------------- | ------------------------------------------------------------------------------ |
| `--words`           | `24`                   | `12` / `15` / `18` / `21` / `24`                                               |
| `--coins`           | `btc,eth,sol,trx,atom` | 逗号分隔：`btc`，`eth`/`evm`，`sol`，`trx`，`atom`/`cosmos`                    |
| `--btc-kind`        | `both`                 | `segwit`（BIP84）/ `taproot`（BIP86）/ `both`（各一条 BTC）                    |
| `--account`         | `0`                    | HD `account` 下标（各协议路径中 `{account}'`）                                 |
| `--index`           | `0`                    | 仅 **BTC/ETH/TRX** 的地址序号（路径末段）；**SOL** 仍用 SLIP 路径中的固定 `0'` |
| `--output`          | `wallet.md`            | 备份 markdown；Unix 上 `0600`                                                  |
| `--quiet-sensitive` | 关                     | 不向 stdout 打印助记词与私钥                                                   |
| `--json`            | 关                     | stdout 输出 JSON                                                               |
| `--stdout-only`     | 关                     | 不写文件                                                                       |
| `--verify`          | 开                     | 再派生一遍做一致性校验                                                         |
| `--no-verify`       | 关                     | 关闭自检（不推荐）                                                             |

### 子命令：`restore`（从已有助记词恢复）

助记词**只从标准输入读一行**（不要用 `--mnemonic`，避免进 shell 历史）。

```text
wallet-generator restore [OPTIONS]
```

```bash
# 单行助记词可用管道（注意不要多行、不要多余空格）
printf '%s\n' "word1 word2 ... word24" | ./target/release/wallet-generator restore \
  --skip-network-check \
  --coins btc,eth,sol,trx,atom \
  --btc-kind segwit \
  --output restored.md

# 多词、防历史：在终端里直接跑 restore，按提示粘贴一行后回车
./target/release/wallet-generator restore --skip-network-check --coins eth,trx,atom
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

| 链                | 路径（默认 account=0, index=0）   | 标准                    |
| ----------------- | --------------------------------- | ----------------------- |
| BTC SegWit        | `m/84'/0'/{account}'/0/{index}`   | BIP84 P2WPKH            |
| BTC Taproot       | `m/86'/0'/{account}'/0/{index}`   | BIP86                   |
| ETH               | `m/44'/60'/{account}'/0/{index}`  | BIP44                   |
| SOL               | `m/44'/501'/{account}'/0'`        | SLIP-0010 Ed25519       |
| TRX               | `m/44'/195'/{account}'/0/{index}` | BIP44                   |
| ATOM (Cosmos Hub) | `m/44'/118'/{account}'/0/{index}` | BIP44 + Bech32 `cosmos` |

## 捐赠

如果这个项目对你有帮助，欢迎请我喝杯咖啡 ☕

👉 [捐赠页面](https://donate.chiloh.com)

### 扫码支付

<table>
  <tr>
    <td align="center"><b>微信支付</b></td>
    <td align="center"><b>支付宝</b></td>
    <td align="center"><b>PayPal</b></td>
  </tr>
  <tr>
    <td align="center"><img src="https://donate.chiloh.com/img/wechat.webp" width="200" alt="WeChat Pay" /></td>
    <td align="center"><img src="https://donate.chiloh.com/img/alipay.webp" width="200" alt="Alipay" /></td>
    <td align="center"><img src="https://donate.chiloh.com/img/paypal.webp" width="200" alt="PayPal" /></td>
  </tr>
</table>

### 加密货币

| 币种 | 网络 | 地址 |
|------|------|------|
| **BTC** | Bitcoin SegWit | `bc1qpqchzes0wrhtg5h2rwvh3f6tf5weljetx2adun` |
| **EVM** | ETH / BSC / Polygon / Arb / OP / Base | `0x797A13aB0398eef748cF6D8C518b0803a14918b1` |
| **USDT** | TRC-20 (Tron) | `TQeEKzMRvAUXEU5tsiPR1GX8WUHdhKUhwg` |
| **SOL** | Solana (SOL & USDT SPL) | `GXTtMhJvbpmdrqSz5x65Hzd6wia5YYwaHdnxCB3PC1HY` |

## 许可证

本项目采用 [MIT License](LICENSE)（与 `Cargo.toml` 中声明一致）。
