# 上游补丁记录

`vendor/terra-core` 是 [`RLGingerBiscuit/terra-rs`] v1.4.3 的快照，带一处修复。
上游 fork：[`Kamisato-Yuna/terra-rs`]

## BoolByte::off() 位清除错误

**文件**：`crates/terra-core/src/bool_byte.rs`
**分支**：`fix/boolbyte-off-bitmask`

上游实现：

```rust
pub fn off(&mut self, index: u8) -> anyhow::Result<(), BoolByteError> {
    self.check_index(index)?;
    self.value &= (1 << index).swap_bits();   // ← 错误
    Ok(())
}
```

`swap_bits()` 把 `1 << index` 的位序翻转，得到的是另一个掩码，清的不是 `index` 那一位。
例如 `index = 1` 时 `(1 << 1) = 0b0000_0010`，`swap_bits()` 得到 `0b0100_0000`，
清掉的是第 6 位而不是第 1 位。

实际影响：`Loadout::save_visuals()` 用 `set(i, false)` 写 `hide_visual` 的第二个标志字节时，
本来该清的位没清、不该清的位被清了，导致读入→写出后文件与原始不一致。

正确实现：

```rust
self.value &= !(1 << index);
```

## 验证方式

用三份真实的 Terraria 1.4.6 存档（版本号 329）做读入→写出字节比对：

| 存档 | 修复前 | 修复后 |
|---|---|---|
| 兔子家的狗.plr (13632 B) | 一致 | 一致 |
| Yuna.plr (96912 B) | 一致 | 一致 |
| 小猫咪.plr (3840 B) | **不一致（差 1 字节）** | 一致 |

差异位置在解密后偏移 51，正是 `hide_visual` 第二个标志字节，原值 `0x02`（第 1 位为 1）。

[`RLGingerBiscuit/terra-rs`]: https://github.com/RLGingerBiscuit/terra-rs
[`Kamisato-Yuna/terra-rs`]: https://github.com/Kamisato-Yuna/terra-rs/tree/fix/boolbyte-off-bitmask
