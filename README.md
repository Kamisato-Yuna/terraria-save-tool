# terraria-save-tool

读取、盘点、校验 Terraria 1.4.6+ 角色存档（`.plr`）的命令行工具。

Terraria 从 1.4.6 起把角色存档的内部格式改了（存档版本号 319 → 329），
现存的第三方编辑器（如 `royalrizen/Terraria-Plr-Editor`，只支持到 1.4.5.6/319）
解析到 `read_spawn_points` 就会崩。本项目基于 [`RLGingerBiscuit/terra-rs`]
（MIT，`CURRENT_VERSION = 329`）的解析核心，封装成可直接使用的 CLI。

## 构建

需要 Rust ≥ 1.95。

```bash
cargo build --release
# 产物：target/release/plr
```

内网环境如果 crates.io 不可达，可用阿里云镜像（已在 10.99.40.230 实测）：

```toml
# ~/.cargo/config.toml
[source.crates-io]
replace-with = 'aliyun'

[source.aliyun]
registry = 'sparse+https://mirrors.aliyun.com/crates.io-index/'
```

## 用法

```bash
plr info    <角色.plr>          # 基本属性
plr dump    <角色.plr>          # 完整盘点：物品栏/装备/染料/收纳箱/增益
plr verify  <角色.plr>          # 读取→写回是否字节一致（改档安全前提）
plr decrypt <角色.plr> <输出>   # 导出解密后的原始数据

plr research <角色.plr>                    # 研究图鉴进度
plr fill-research <源> <输出> [--full]     # 补满研究（--full 含从未研究的）

plr tasks    <角色.plr>                    # 任务计数
plr set-tasks <源> <输出> [--angler N] [--tavernkeep N] [--golfer N]

plr loadouts <角色.plr>                    # 三个配装槽内容
plr apply-presets <源> <输出>              # 写入战士/召唤/射手三套预设

plr rename   <源> "新名字" <输出>           # 复制并改名
```

### 示例

```bash
plr verify "saves/兔子家的狗.plr"
# ✓ 读取→写回 完全一致（13632 字节）

plr dump "saves/兔子家的狗.plr"
```

## 格式要点

- 整个文件是 **AES-CBC**，密钥同时用作 IV：`h3y_gUyZ`（UTF-16LE，每字符后补 0 字节）。
- 解密后是 `"relogic"` 魔数 + 存档版本号 + 各字段。
- 1.4.6（v324+）在 `artisan_loaf` 之后新增了一个 bool，旧解析器会错位。
- 尾部 PKCS#7 对齐到 16 字节。

## 与上游的差异

`vendor/terra-core` 是 `terra-rs` v1.4.3 的快照，含一处修复：

`BoolByte::off()` 上游写成 `self.value &= (1 << index).swap_bits()`，
会清错位，导致部分角色回写时丢 bit。本仓库改为 `self.value &= !(1 << index)`。

## 注意

- **改档前先退出 Steam**，否则云同步会覆盖或再次产生冲突。
- 改完建议先 `plr verify` 确认可无损往返，再放回存档目录。
- 存档路径（macOS）：
  `~/Library/Application Support/Steam/userdata/<steamid>/105600/remote/players/`

## 许可

MIT。`vendor/terra-core` 版权归 Ginger Biscuit，见 `vendor/terra-core/LICENSE`。

[`RLGingerBiscuit/terra-rs`]: https://github.com/RLGingerBiscuit/terra-rs
