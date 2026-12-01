//! terraria-save-tool — 读取与盘点 Terraria 1.4.6+ 角色存档（.plr）

use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use terra_core::{
    BuffMeta, ItemMeta, Player, PrefixMeta, ResearchItem, SharedString,
};

const ITEMS_JSON: &str = include_str!("../data/items.json");
const BUFFS_JSON: &str = include_str!("../data/buffs.json");
const PREFIXES_JSON: &str = include_str!("../data/prefixes.json");

#[derive(Parser)]
#[command(name = "plr", version, about = "Terraria 角色存档读取工具")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// 打印角色的基本属性
    Info {
        /// .plr 文件路径
        file: PathBuf,
    },
    /// 完整盘点：物品栏、装备、染料、收纳箱、增益
    Dump {
        /// .plr 文件路径
        file: PathBuf,
    },
    /// 校验读取→写回是否字节一致（改档安全性检查）
    Verify {
        /// .plr 文件路径
        file: PathBuf,
    },
    /// 把解密后的原始数据另存（用于取证）
    Decrypt {
        /// .plr 文件路径
        file: PathBuf,
        /// 输出路径
        out: PathBuf,
    },
    /// 复制一份存档并改名
    Rename {
        /// 源 .plr 文件
        file: PathBuf,
        /// 新角色名
        name: String,
        /// 输出 .plr 文件
        out: PathBuf,
    },
    /// 查看研究（研究图鉴）进度
    Research {
        /// .plr 文件路径
        file: PathBuf,
    },
    /// 把研究进度补满；不带 --full 时只补已开始但未满的条目
    FillResearch {
        /// 源 .plr 文件
        file: PathBuf,
        /// 输出 .plr 文件
        out: PathBuf,
        /// 补齐全部可研究物品（含从未研究过的）
        #[arg(long)]
        full: bool,
    },
    /// 查看任务计数（渔夫 / 酒馆 / 高尔夫）
    Tasks {
        /// .plr 文件路径
        file: PathBuf,
    },
    /// 列出三个配装槽 + 宠物/坐骑槽
    Loadouts {
        /// .plr 文件路径
        file: PathBuf,
    },
    /// 设置宠物 / 光源宠物 / 矿车 / 坐骑 / 钩爪槽
    SetPets {
        /// 源 .plr 文件
        file: PathBuf,
        /// 输出 .plr 文件
        out: PathBuf,
        #[arg(long)]
        pet: Option<i32>,
        #[arg(long)]
        light: Option<i32>,
        #[arg(long)]
        cart: Option<i32>,
        #[arg(long)]
        mount: Option<i32>,
        #[arg(long)]
        hook: Option<i32>,
    },
    /// 往物品栏空位追加物品
    AddItems {
        /// 源 .plr 文件
        file: PathBuf,
        /// 输出 .plr 文件
        out: PathBuf,
        /// 物品 ID，可重复
        #[arg(long = "id")]
        ids: Vec<i32>,
        /// 每个物品的数量
        #[arg(long, default_value_t = 1)]
        stack: i32,
    },
    /// 清空指定物品栏槽位
    ClearSlots {
        /// 源 .plr 文件
        file: PathBuf,
        /// 输出 .plr 文件
        out: PathBuf,
        /// 要清空的槽位编号，可重复
        #[arg(long = "slot")]
        slots: Vec<usize>,
    },
    /// 往收纳箱（虚空保险库等）空位追加物品
    AddBank {
        /// 源 .plr 文件
        file: PathBuf,
        /// 输出 .plr 文件
        out: PathBuf,
        /// 收纳箱：vault / piggy / safe / forge
        #[arg(long, default_value = "vault")]
        bank: String,
        /// 物品 ID，可重复
        #[arg(long = "id")]
        ids: Vec<i32>,
        /// 每个物品的数量
        #[arg(long, default_value_t = 1)]
        stack: i32,
    },
    /// 设置四个弹药槽
    SetAmmo {
        /// 源 .plr 文件
        file: PathBuf,
        /// 输出 .plr 文件
        out: PathBuf,
        /// 弹药槽 1..4 的物品 ID，按顺序填
        #[arg(long = "id")]
        ids: Vec<i32>,
    },
    /// 按预设写入三套职业配装（战士 / 召唤 / 射手）
    ApplyPresets {
        /// 源 .plr 文件
        file: PathBuf,
        /// 输出 .plr 文件
        out: PathBuf,
    },
    /// 设置任务计数
    SetTasks {
        /// 源 .plr 文件
        file: PathBuf,
        /// 输出 .plr 文件
        out: PathBuf,
        /// 渔夫任务完成数
        #[arg(long)]
        angler: Option<i32>,
        /// 酒馆任务完成数
        #[arg(long)]
        tavernkeep: Option<i32>,
        /// 高尔夫分数
        #[arg(long)]
        golfer: Option<i32>,
    },
}

struct Data {
    items: Vec<ItemMeta>,
    buffs: Vec<BuffMeta>,
    prefixes: Vec<PrefixMeta>,
}

impl Data {
    fn load() -> Result<Self> {
        Ok(Self {
            items: serde_json::from_str(ITEMS_JSON).context("解析 items.json 失败")?,
            buffs: serde_json::from_str(BUFFS_JSON).context("解析 buffs.json 失败")?,
            prefixes: serde_json::from_str(PREFIXES_JSON).context("解析 prefixes.json 失败")?,
        })
    }

    fn item_name(&self, id: i32) -> &str {
        if id <= 0 {
            return "";
        }
        self.items
            .get(id as usize)
            .map(|m| m.name.as_ref())
            .unwrap_or("<未知物品>")
    }

    fn buff_name(&self, id: i32) -> &str {
        if id <= 0 {
            return "";
        }
        self.buffs
            .get(id as usize)
            .map(|m| m.name.as_ref())
            .unwrap_or("<未知增益>")
    }

    fn prefix_name(&self, id: i32) -> Option<&str> {
        if id <= 0 {
            return None;
        }
        self.prefixes.get(id as usize).map(|m| m.name.as_ref())
    }
}

fn load_player(path: &PathBuf, data: &Data) -> Result<Player> {
    let raw = std::fs::read(path).with_context(|| format!("读取 {} 失败", path.display()))?;
    let mut plr = Player::default();
    plr.load(&data.items, &raw)
        .with_context(|| format!("解析 {} 失败", path.display()))?;
    Ok(plr)
}

fn fmt_item(data: &Data, it: &terra_core::Item) -> String {
    let mut s = format!("{:<38} x{:<6}", data.item_name(it.id), it.stack);
    if let Some(p) = data.prefix_name(i32::from(it.prefix.id)) {
        s.push_str(&format!(" [{p}]"));
    }
    if it.favourited {
        s.push_str(" ★收藏");
    }
    s
}

fn cmd_info(plr: &Player, data: &Data) {
    println!("角色名      : {}", plr.name);
    println!("存档版本    : {} ({})", plr.version, if plr.is_mobile { "移动版" } else { "PC" });
    println!("难度        : {:?}", plr.difficulty);
    println!("性别        : {}", if plr.male { "男" } else { "女" });
    println!("生命        : {} / {}", plr.life, plr.max_life);
    println!("魔力        : {} / {}", plr.mana, plr.max_mana);
    println!("游戏时长    : {}", humanize_minutes(plr.playtime / 10_000_000 / 60));
    println!("发型        : style={} dye={}", plr.hair_style, plr.hair_dye);
    println!("收藏标记    : {}", plr.favourited);
    println!("队伍        : {:?}", plr.team);

    let used = plr.inventory.iter().filter(|i| i.id != 0).count();
    println!();
    println!("物品栏      : {}/50 格有物", used);
    println!("钱包        : {}", plr.coins.iter().filter(|i| i.id != 0).map(|i| fmt_item(data, i)).collect::<Vec<_>>().join(", ") );
}

fn cmd_dump(plr: &Player, data: &Data) {
    println!("════ {} ════", plr.name);
    println!(
        "{} · 生命 {}/{} · 魔力 {}/{} · 游戏 {}",
        difficulty_cn(&plr.difficulty),
        plr.life,
        plr.max_life,
        plr.mana,
        plr.max_mana,
        humanize_minutes(plr.playtime / 10_000_000 / 60)
    );
    println!();

    section("物品栏 (50 格)", |out| {
        for (i, it) in plr.inventory.iter().enumerate() {
            if it.id != 0 {
                out.push(format!("[{:2}] {}", i, fmt_item(data, it)));
            }
        }
    });

    section("钱币", |out| {
        for it in plr.coins.iter().filter(|i| i.id != 0) {
            out.push(fmt_item(data, it));
        }
    });

    section("弹药", |out| {
        for it in plr.ammo.iter().filter(|i| i.id != 0) {
            out.push(fmt_item(data, it));
        }
    });

    section("装备栏", |out| {
        const L: [&str; 5] = ["头", "胸", "腿", "坐骑/宠物/钩爪?", "槽位"];
        for (i, it) in plr.equipment.iter().enumerate() {
            if it.id != 0 {
                out.push(format!("{:<6} {}", L.get(i).copied().unwrap_or(""), fmt_item(data, it)));
            }
        }
    });

    section("染料", |out| {
        for (i, it) in plr.equipment_dyes.iter().enumerate() {
            if it.id != 0 {
                out.push(format!("[{i}] {}", fmt_item(data, it)));
            }
        }
    });

    for (label, bank) in [
        ("猪猪储蓄罐", &plr.piggy_bank),
        ("保险箱", &plr.safe),
        ("护卫熔炉", &plr.defenders_forge),
        ("虚空保险库", &plr.void_vault),
    ] {
        let used: Vec<_> = bank.iter().filter(|i| i.id != 0).collect();
        section(&format!("{label} ({}/{} 格)", used.len(), bank.len()), |out| {
            for it in used {
                out.push(fmt_item(data, it));
            }
        });
    }

    section("增益 (Buffs)", |out| {
        for b in plr.buffs.iter().filter(|b| b.id != 0) {
            out.push(format!(
                "{:<28} 剩余 {:.1}s",
                data.buff_name(b.id.into()),
                b.time as f64 / 60.0
            ));
        }
    });

    println!("出生点记录  : {}", plr.spawnpoints.len());
    println!("死亡次数    : PvE {} · PvP {}", plr.pve_deaths, plr.pvp_deaths);
    println!("税金        : {}", plr.tax_money);
    println!("恶魔之心    : {} · 工匠面包 : {}", plr.demon_heart, plr.artisan_loaf);
}

fn section(title: &str, f: impl FnOnce(&mut Vec<String>)) {
    let mut out = Vec::new();
    f(&mut out);
    if out.is_empty() {
        return;
    }
    println!("── {title} ──");
    for line in out {
        println!("  {line}");
    }
    println!();
}

fn difficulty_cn(d: &terra_core::Difficulty) -> &'static str {
    use terra_core::Difficulty::*;
    match d {
        Journey => "旅途模式",
        Mediumcore => "中核",
        Hardcore => "硬核",
        Classic => "经典",
        Unknown => "未知",
    }
}

fn humanize_minutes(m: i64) -> String {
    let h = m / 60;
    let min = m % 60;
    if h > 0 {
        format!("{h} 小时 {min} 分")
    } else {
        format!("{min} 分")
    }
}

fn cmd_research(plr: &Player, data: &Data) {
    use std::collections::HashMap;

    let by_internal: HashMap<&str, &ItemMeta> = data
        .items
        .iter()
        .map(|i| (i.internal_name.as_ref(), i))
        .collect();

    let studyable: Vec<&ItemMeta> = data.items.iter().filter(|i| i.sacrifices > 0).collect();

    let have: std::collections::HashSet<&str> =
        plr.research.iter().map(|r| r.internal_name.as_ref()).collect();

    let full_count = studyable
        .iter()
        .filter(|i| {
            plr.research
                .iter()
                .any(|r| r.internal_name.as_ref() == i.internal_name.as_ref() && r.stack >= i.sacrifices)
        })
        .count();
    let partial = studyable
        .iter()
        .filter(|i| {
            plr.research
                .iter()
                .any(|r| r.internal_name.as_ref() == i.internal_name.as_ref() && r.stack < i.sacrifices)
        })
        .count();

    println!("研究图鉴进度");
    println!("  可研究物品总数 : {}", studyable.len());
    println!("  已研究满       : {} ({:.1}%)", full_count, full_count as f64 / studyable.len() as f64 * 100.0);
    println!("  研究了一半     : {}", partial);
    println!("  完全没碰过     : {}", studyable.len() - full_count - partial);
    println!("  存档里的条目数 : {}", plr.research.len());
    println!();

    let mut unknown = 0;
    for r in plr.research.iter() {
        if !by_internal.contains_key(r.internal_name.as_ref()) {
            unknown += 1;
        }
    }
    if unknown > 0 {
        println!("  ⚠ 有 {unknown} 条记录在物品库里找不到对应物品");
    }
}

fn cmd_fill_research(file: &PathBuf, out: &PathBuf, full: bool, data: &Data) -> Result<()> {
    use std::collections::{HashMap, HashSet};

    let mut plr = load_player(file, data)?;
    let before = plr.research.len();

    // 现有条目：internal_name -> 索引
    let mut index: HashMap<String, usize> = HashMap::new();
    for (i, r) in plr.research.iter().enumerate() {
        index.insert(r.internal_name.as_ref().to_string(), i);
    }

    let studyable: Vec<&ItemMeta> = data.items.iter().filter(|i| i.sacrifices > 0).collect();

    let mut topped_up = 0usize;
    let mut added = 0usize;

    for meta in studyable.iter().copied() {
        let key = meta.internal_name.as_ref().to_string();
        match index.get(&key) {
            Some(&i) => {
                if plr.research[i].stack < meta.sacrifices {
                    plr.research[i].stack = meta.sacrifices;
                    topped_up += 1;
                }
            }
            None => {
                if full {
                    plr.research.push(ResearchItem {
                        internal_name: SharedString::from(key.clone()),
                        stack: meta.sacrifices,
                    });
                    index.insert(key, plr.research.len() - 1);
                    added += 1;
                }
            }
        }
    }

    let bytes = plr.save(&data.items)?;

    // 回读校验
    let mut check = Player::default();
    check.load(&data.items, &bytes)?;

    let check_have: HashSet<&str> =
        check.research.iter().map(|r| r.internal_name.as_ref()).collect();
    let still_missing = studyable
        .iter()
        .filter(|i| !check_have.contains(i.internal_name.as_ref()))
        .count();
    let still_under = studyable
        .iter()
        .filter(|i| {
            check.research
                .iter()
                .any(|r| r.internal_name.as_ref() == i.internal_name.as_ref() && r.stack < i.sacrifices)
        })
        .count();

    if still_missing > 0 || still_under > 0 {
        bail!("回读校验失败：仍缺 {still_missing} 种、仍不满 {still_under} 种");
    }

    std::fs::write(out, &bytes)?;

    println!("研究图鉴已更新 → {}", out.display());
    println!("  条目数 {} → {}", before, check.research.len());
    println!("  提升到上限 : {topped_up} 条");
    println!("  新增条目   : {added} 条");
    println!("  回读校验   : 全部 {} 种已满 ✓", studyable.len());
    println!("  文件大小   : {} 字节", bytes.len());
    Ok(())
}

/// 造一件装备（非空格位）。stack 必须为 1：Terraria 读档时会把
/// id!=0 且 stack==0 的物品修正为 1，写出时若不写 1 就会与原件不一致。
fn item_by_id(data: &Data, id: i32) -> terra_core::Item {
    let mut it = terra_core::Item::default();
    it.id = id;
    it.stack = 1;
    let _ = data;
    it
}

/// 三套预设：装备 ID 均不重复
const PRESETS: [(&str, [i32; 3], [i32; 7]); 3] = [
    // 战士：日耀套 + 近战/通用饰品
    (
        "战士 (Solar Flare)",
        [2763, 2764, 2765],
        [3110, 1613, 5000, 3992, 1343, 935, 1301],
    ),
    // 召唤：星尘套 + 召唤专属饰品
    (
        "召唤 (Stardust)",
        [3381, 3382, 3383],
        [1864, 1845, 2998, 1158, 1167, 6162, 6182],
    ),
    // 射手：星云射手套 + 远程饰品
    (
        "射手 (Vortex)",
        [2757, 2758, 2759],
        [491, 984, 860, 3998, 936, 899, 6188],
    ),
];

/// 统一的写出 + 校验流程：回读、往返、输出
fn save_checked(
    plr: &Player,
    out: &PathBuf,
    data: &Data,
    guard: impl Fn(&Player) -> Result<()>,
) -> Result<Vec<u8>> {
    let bytes = plr.save(&data.items)?;

    let mut check = Player::default();
    check.load(&data.items, &bytes)?;

    if check.name != plr.name {
        bail!("回读校验失败：角色名变化");
    }
    if check.research.len() != plr.research.len() {
        bail!("回读校验失败：研究条目数变化");
    }
    guard(&check)?;

    let roundtrip = check.save(&data.items)?;
    if roundtrip != bytes {
        let diff = bytes.iter().zip(roundtrip.iter()).filter(|(a, b)| a != b).count();
        bail!("往返校验失败：再次写回产生 {diff} 字节差异，拒绝输出");
    }

    std::fs::write(out, &bytes)?;
    println!("往返校验 : 通过 ✓（字节级无损）");
    println!("输出     : {}（{} 字节）", out.display(), bytes.len());
    Ok(bytes)
}

fn cmd_set_pets(file: &PathBuf, out: &PathBuf, ids: [Option<i32>; 5], data: &Data) -> Result<()> {
    const LABELS: [&str; 5] = ["宠物", "光源宠物", "矿车", "坐骑", "钩爪"];
    if ids.iter().all(|v| v.is_none()) {
        bail!("至少指定一个槽：--pet / --light / --cart / --mount / --hook");
    }

    let mut plr = load_player(file, data)?;
    let before: [i32; 5] = std::array::from_fn(|i| plr.equipment[i].id);

    for (i, id) in ids.iter().enumerate() {
        if let Some(v) = id {
            if *v < 0 {
                bail!("{} 槽的 id 不能为负", LABELS[i]);
            }
            plr.equipment[i] = if *v == 0 {
                terra_core::Item::default()
            } else {
                item_by_id(data, *v)
            };
        }
    }

    let want: [i32; 5] = std::array::from_fn(|i| plr.equipment[i].id);
    println!("槽位调整：");
    for (i, l) in LABELS.iter().enumerate() {
        if ids[i].is_some() {
            println!("  {l:<8} {} → {}", before[i], want[i]);
        }
    }

    save_checked(&plr, out, data, |c| {
        for (i, w) in want.iter().enumerate() {
            if c.equipment[i].id != *w {
                bail!("回读校验失败：{} 槽应为 {}，读到 {}", LABELS[i], w, c.equipment[i].id);
            }
        }
        Ok(())
    })?;
    Ok(())
}

fn cmd_add_items(
    file: &PathBuf,
    out: &PathBuf,
    ids: &[i32],
    stack: i32,
    data: &Data,
) -> Result<()> {
    if ids.is_empty() {
        bail!("至少指定一个 --id");
    }

    let mut plr = load_player(file, data)?;
    let mut placed: Vec<(usize, i32)> = Vec::new();

    for id in ids {
        let slot = plr
            .inventory
            .iter()
            .position(|i| i.id == 0)
            .ok_or_else(|| anyhow::anyhow!("物品栏已满，放不下 id={id}"))?;
        let mut it = item_by_id(data, *id);
        it.stack = stack.max(1);
        plr.inventory[slot] = it;
        placed.push((slot, *id));
    }

    println!("放入物品栏：");
    for (slot, id) in &placed {
        println!("  [{slot:2}] {:<34} id={id} x{stack}", data.item_name(*id));
    }

    save_checked(&plr, out, data, |c| {
        for (slot, id) in &placed {
            if c.inventory[*slot].id != *id {
                bail!("回读校验失败：槽 {slot} 应为 {id}，读到 {}", c.inventory[*slot].id);
            }
        }
        Ok(())
    })?;
    Ok(())
}

fn cmd_clear_slots(
    file: &PathBuf,
    out: &PathBuf,
    slots: &[usize],
    data: &Data,
) -> Result<()> {
    if slots.is_empty() {
        bail!("至少指定一个 --slot");
    }

    let mut plr = load_player(file, data)?;

    let mut cleared: Vec<(usize, i32)> = Vec::new();
    for s in slots {
        if *s >= plr.inventory.len() {
            bail!("槽位 {s} 超出物品栏范围（0..{}）", plr.inventory.len() - 1);
        }
        if plr.inventory[*s].id == 0 {
            continue;
        }
        cleared.push((*s, plr.inventory[*s].id));
        plr.inventory[*s] = terra_core::Item::default();
    }

    if cleared.is_empty() {
        println!("指定槽位本来就是空的，无需改动");
        return Ok(());
    }

    println!("清空槽位：");
    for (slot, id) in &cleared {
        println!("  [{slot:2}] {:<34} id={id}", data.item_name(*id));
    }

    save_checked(&plr, out, data, |c| {
        for (slot, _) in &cleared {
            if c.inventory[*slot].id != 0 {
                bail!("回读校验失败：槽 {slot} 应为空，读到 {}", c.inventory[*slot].id);
            }
        }
        Ok(())
    })?;
    Ok(())
}

fn cmd_add_bank(
    file: &PathBuf,
    out: &PathBuf,
    bank: &str,
    ids: &[i32],
    stack: i32,
    data: &Data,
) -> Result<()> {
    if ids.is_empty() {
        bail!("至少指定一个 --id");
    }

    let label = match bank {
        "vault" => "虚空保险库",
        "piggy" => "猪猪储蓄罐",
        "safe" => "保险箱",
        "forge" => "护卫熔炉",
        _ => bail!("未知收纳箱：{bank}（可用 vault / piggy / safe / forge）"),
    };

    let mut plr = load_player(file, data)?;

    // 目标箱体长度（四个箱体都是定长）
    let cap = match bank {
        "vault" => plr.void_vault.len(),
        "piggy" => plr.piggy_bank.len(),
        "safe" => plr.safe.len(),
        "forge" => plr.defenders_forge.len(),
        _ => unreachable!(),
    };

    // 先算出要占用的空槽位，避免越界
    let mut free: Vec<usize> = Vec::new();
    for i in 0..cap {
        let occupied = match bank {
            "vault" => plr.void_vault[i].id != 0,
            "piggy" => plr.piggy_bank[i].id != 0,
            "safe" => plr.safe[i].id != 0,
            "forge" => plr.defenders_forge[i].id != 0,
            _ => unreachable!(),
        };
        if !occupied {
            free.push(i);
        }
    }

    if free.len() < ids.len() {
        bail!(
            "{label}只剩 {} 个空位，放不下 {} 件物品",
            free.len(),
            ids.len()
        );
    }

    let mut placed: Vec<(usize, i32)> = Vec::new();
    for (k, id) in ids.iter().enumerate() {
        let slot = free[k];
        let mut it = item_by_id(data, *id);
        it.stack = stack.max(1);

        match bank {
            "vault" => plr.void_vault[slot] = it,
            "piggy" => plr.piggy_bank[slot] = it,
            "safe" => plr.safe[slot] = it,
            "forge" => plr.defenders_forge[slot] = it,
            _ => unreachable!(),
        }
        placed.push((slot, *id));
    }

    println!("放入{label}：");
    for (slot, id) in &placed {
        println!("  [{slot:2}] {:<34} id={id}", data.item_name(*id));
    }

    save_checked(&plr, out, data, |c| {
        let arr: &[terra_core::Item] = match bank {
            "vault" => &c.void_vault,
            "piggy" => &c.piggy_bank,
            "safe" => &c.safe,
            "forge" => &c.defenders_forge,
            _ => unreachable!(),
        };
        for (slot, id) in &placed {
            if arr[*slot].id != *id {
                bail!("回读校验失败：槽 {slot} 应为 {id}，读到 {}", arr[*slot].id);
            }
        }
        Ok(())
    })?;
    Ok(())
}

fn cmd_set_ammo(file: &PathBuf, out: &PathBuf, ids: &[i32], data: &Data) -> Result<()> {
    if ids.is_empty() || ids.len() > 4 {
        bail!("--id 需要 1..=4 个");
    }

    let mut plr = load_player(file, data)?;
    let before: [i32; 4] = std::array::from_fn(|i| plr.ammo[i].id);

    for (i, id) in ids.iter().enumerate() {
        plr.ammo[i] = if *id == 0 {
            terra_core::Item::default()
        } else {
            let it = item_by_id(data, *id);
            it
        };
    }
    // 没指定的槽保持不变

    println!("弹药槽：");
    for i in 0..4 {
        let now = plr.ammo[i].id;
        let mark = if before[i] != now { " ←" } else { "" };
        let nm = if now == 0 { "(空)".to_string() } else { data.item_name(now).to_string() };
        println!("  [{i}] {nm:<34}{mark}");
    }

    save_checked(&plr, out, data, |c| {
        for (i, id) in ids.iter().enumerate() {
            if c.ammo[i].id != *id {
                bail!("回读校验失败：弹药槽 {i} 应为 {id}，读到 {}", c.ammo[i].id);
            }
        }
        Ok(())
    })?;
    Ok(())
}

fn cmd_loadouts(plr: &Player, data: &Data) {
    println!("当前生效配装槽: {}\n", plr.current_loadout_index);
    for (n, l) in plr.loadouts.iter().enumerate() {
        let used = l.armor.iter().filter(|i| i.id != 0).count()
            + l.accessories.iter().filter(|i| i.id != 0).count();
        println!("── 槽 {n} {} ──", if used == 0 { "(空)" } else { "" });
        for (i, it) in l.armor.iter().enumerate() {
            if it.id != 0 {
                println!("  护甲{}  {:<34} id={}", i, data.item_name(it.id), it.id);
            }
        }
        for (i, it) in l.accessories.iter().enumerate() {
            if it.id != 0 {
                println!("  饰品{}  {:<34} id={}", i, data.item_name(it.id), it.id);
            }
        }
        if l.vanity_armor.iter().any(|i| i.id != 0) {
            let v: Vec<_> = l.vanity_armor.iter().filter(|i| i.id != 0).map(|i| data.item_name(i.id)).collect();
            println!("  时装   {}", v.join(" / "));
        }
        println!();
    }
    const PET_LABELS: [&str; 5] = ["宠物", "光源宠物", "矿车", "坐骑", "钩爪"];
    println!("宠物/坐骑槽 equipment:");
    for (i, it) in plr.equipment.iter().enumerate() {
        let nm = if it.id == 0 { "(空)".to_string() } else { data.item_name(it.id).to_string() };
        println!("  [{i}] {:<8} {:<34} id={}", PET_LABELS[i], nm, it.id);
    }
    println!();
    println!("弹药槽:");
    for (i, it) in plr.ammo.iter().enumerate() {
        let nm = if it.id == 0 { "(空)".to_string() } else { data.item_name(it.id).to_string() };
        println!("  [{i}] {:<34} id={}", nm, it.id);
    }
}

fn cmd_apply_presets(file: &PathBuf, out: &PathBuf, data: &Data) -> Result<()> {
    use std::collections::HashMap;

    let mut plr = load_player(file, data)?;

    // 记录并守护宠物 / 光源宠物 / 矿车 / 坐骑 / 钩爪，这些不属于配装
    let pet_slots: [i32; 5] = std::array::from_fn(|i| plr.equipment[i].id);

    // 先把所有预设 ID 校验一遍，任何一个不存在就整体放弃
    let by_id: HashMap<i32, &ItemMeta> = data.items.iter().map(|i| (i.id, i)).collect();
    for (label, armor, acc) in PRESETS.iter() {
        for id in armor.iter().chain(acc.iter()) {
            if !by_id.contains_key(id) {
                bail!("预设「{label}」里的物品 id={id} 在物品库中不存在");
            }
        }
    }

    // 插槽占用检查（7 个饰品槽，恶魔之心后是 7 个）
    for (label, armor, acc) in PRESETS.iter() {
        if acc.len() != 7 {
            bail!("预设「{label}」饰品数 {} 不等于 7", acc.len());
        }
        if armor.len() != 3 {
            bail!("预设「{label}」护甲数 {} 不等于 3", armor.len());
        }
    }

    // ID 不重复检查
    let mut seen: HashMap<i32, &str> = HashMap::new();
    for (label, armor, acc) in PRESETS.iter() {
        for id in armor.iter().chain(acc.iter()) {
            if let Some(prev) = seen.insert(*id, label) {
                bail!("物品 id={id} 同时出现在「{prev}」和「{label}」");
            }
        }
    }

    // 写入三个配装槽
    for (n, (label, armor, acc)) in PRESETS.iter().enumerate() {
        let l = &mut plr.loadouts[n];
        for (i, id) in armor.iter().enumerate() {
            l.armor[i] = item_by_id(data, *id);
        }
        for (i, id) in acc.iter().enumerate() {
            l.accessories[i] = item_by_id(data, *id);
        }
        let _ = label;
    }

    // 当前生效槽设为槽 0（战士）。
    // 注意：顶层 equipment[5] 不是护甲槽，而是宠物 / 光源宠物 / 矿车 / 坐骑 / 钩爪，
    // 护甲与饰品只存在于 loadouts，这里绝不能碰 equipment。
    plr.current_loadout_index = 0;

    let bytes = plr.save(&data.items)?;

    // 回读校验
    let mut check = Player::default();
    check.load(&data.items, &bytes)?;

    for (n, (label, armor, acc)) in PRESETS.iter().enumerate() {
        for (i, id) in armor.iter().enumerate() {
            if check.loadouts[n].armor[i].id != *id {
                bail!("回读校验失败：槽 {n} 护甲 {i} 应为 {id}，读到 {}", check.loadouts[n].armor[i].id);
            }
        }
        for (i, id) in acc.iter().enumerate() {
            if check.loadouts[n].accessories[i].id != *id {
                bail!("回读校验失败：槽 {n} 饰品 {i} 应为 {id}，读到 {}", check.loadouts[n].accessories[i].id);
            }
        }
        let _ = label;
    }
    if check.current_loadout_index != 0 {
        bail!("回读校验失败：当前槽应为 0，读到 {}", check.current_loadout_index);
    }
    if check.name != plr.name || check.research.len() != plr.research.len() {
        bail!("回读校验失败：角色名或研究条目数被改动");
    }
    for (i, want) in pet_slots.iter().enumerate() {
        if check.equipment[i].id != *want {
            bail!(
                "回读校验失败：宠物/坐骑槽 {i} 被改动（{} → {}）",
                want,
                check.equipment[i].id
            );
        }
    }

    std::fs::write(out, &bytes)?;

    println!("三套配装已写入 → {}", out.display());
    println!();
    for (n, (label, armor, acc)) in PRESETS.iter().enumerate() {
        println!("── 槽 {n} · {label} ──");
        let a: Vec<_> = armor.iter().map(|id| data.item_name(*id)).collect();
        println!("  护甲  {}", a.join(" / "));
        for (i, id) in acc.iter().enumerate() {
            println!("  饰品{}  {}", i, data.item_name(*id));
        }
        println!();
    }
    // 严格往返：写出的字节必须能被自己无损再写一次
    let roundtrip = check.save(&data.items)?;
    if roundtrip != bytes {
        let diff = bytes
            .iter()
            .zip(roundtrip.iter())
            .filter(|(a, b)| a != b)
            .count();
        bail!("往返校验失败：再次写回产生 {diff} 字节差异，拒绝输出");
    }

    println!("当前生效槽 : 0（战士）");
    println!("回读校验   : 通过 ✓（角色名、研究 {} 条未变）", check.research.len());
    println!("往返校验   : 通过 ✓（字节级无损）");
    println!("文件大小   : {} 字节", bytes.len());
    Ok(())
}

fn cmd_tasks(plr: &Player) {
    println!("任务计数");
    println!("  渔夫任务完成数 : {}", plr.angler_quests);
    println!("  酒馆任务完成数 : {}", plr.tavernkeep_quests);
    println!("  高尔夫分数     : {}", plr.golfer_score);
    println!();

    // 渔夫奖励门槛
    println!("  渔夫门槛参考：");
    let a = plr.angler_quests;
    println!(
        "    10 任务 → 无尽水桶/无底水桶    {}",
        if a >= 10 { "✓ 已解锁" } else { "✗ 未解锁" }
    );
    println!(
        "    25 任务 → 无底水桶保底必掉    {}",
        if a >= 25 { "✓ 已解锁" } else { "✗ 未解锁" }
    );
    println!(
        "    150 任务 → 奖励品质不再降级   {}",
        if a >= 150 { "✓ 已解锁" } else { "✗ 未解锁" }
    );
}

fn cmd_set_tasks(
    file: &PathBuf,
    out: &PathBuf,
    angler: Option<i32>,
    tavernkeep: Option<i32>,
    golfer: Option<i32>,
    data: &Data,
) -> Result<()> {
    if angler.is_none() && tavernkeep.is_none() && golfer.is_none() {
        bail!("至少要指定 --angler / --tavernkeep / --golfer 之一");
    }

    let mut plr = load_player(file, data)?;
    let before = (plr.angler_quests, plr.tavernkeep_quests, plr.golfer_score);

    if let Some(v) = angler {
        if v < 0 {
            bail!("渔夫任务数不能为负");
        }
        plr.angler_quests = v;
    }
    if let Some(v) = tavernkeep {
        if v < 0 {
            bail!("酒馆任务数不能为负");
        }
        plr.tavernkeep_quests = v;
    }
    if let Some(v) = golfer {
        if v < 0 {
            bail!("高尔夫分数不能为负");
        }
        plr.golfer_score = v;
    }

    let bytes = plr.save(&data.items)?;

    // 回读校验：值必须生效，且其他关键字段不变
    let mut check = Player::default();
    check.load(&data.items, &bytes)?;

    if let Some(v) = angler {
        if check.angler_quests != v {
            bail!("回读校验失败：渔夫任务数写入 {} 读到 {}", v, check.angler_quests);
        }
    }
    if let Some(v) = tavernkeep {
        if check.tavernkeep_quests != v {
            bail!("回读校验失败：酒馆任务数写入 {} 读到 {}", v, check.tavernkeep_quests);
        }
    }
    if let Some(v) = golfer {
        if check.golfer_score != v {
            bail!("回读校验失败：高尔夫分数写入 {} 读到 {}", v, check.golfer_score);
        }
    }
    if check.name != plr.name {
        bail!("回读校验失败：角色名变成 {:?}", check.name);
    }
    if check.research.len() != plr.research.len() {
        bail!("回读校验失败：研究条目数 {} → {}", plr.research.len(), check.research.len());
    }
    let inv_before = plr.inventory.iter().filter(|i| i.id != 0).count();
    let inv_after = check.inventory.iter().filter(|i| i.id != 0).count();
    if inv_before != inv_after {
        bail!("回读校验失败：物品栏 {inv_before} → {inv_after}");
    }

    std::fs::write(out, &bytes)?;

    println!("任务计数已更新 → {}", out.display());
    println!(
        "  渔夫     {} → {}",
        before.0, check.angler_quests
    );
    println!(
        "  酒馆     {} → {}",
        before.1, check.tavernkeep_quests
    );
    println!(
        "  高尔夫   {} → {}",
        before.2, check.golfer_score
    );
    println!("  回读校验 : 通过 ✓（角色名、研究 {} 条、物品栏 {} 格均未变）",
        check.research.len(), inv_after);
    Ok(())
}

fn cmd_verify(path: &PathBuf, plr: &Player, data: &Data) -> Result<()> {
    let original = std::fs::read(path)?;
    let resaved = plr.save(&data.items)?;
    if original == resaved {
        println!("✓ 读取→写回 完全一致（{} 字节）", original.len());
        println!("  这个存档可以安全编辑。");
    } else {
        let diff = original
            .iter()
            .zip(resaved.iter())
            .filter(|(a, b)| a != b)
            .count();
        println!("✗ 读取→写回 不一致");
        println!("  原始 {} 字节，写回 {} 字节，差异字节 {}", original.len(), resaved.len(), diff);
        bail!("存档无法无损往返，禁止直接编辑");
    }
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let data = Data::load()?;

    match &cli.cmd {
        Cmd::Info { file } => {
            let plr = load_player(file, &data)?;
            cmd_info(&plr, &data);
        }
        Cmd::Dump { file } => {
            let plr = load_player(file, &data)?;
            cmd_dump(&plr, &data);
        }
        Cmd::Verify { file } => {
            let plr = load_player(file, &data)?;
            cmd_verify(file, &plr, &data)?;
        }
        Cmd::Decrypt { file, out } => {
            Player::decrypt_file(file, out)?;
            let size = std::fs::metadata(out)?.len();
            println!("已解密 → {}（{} 字节）", out.display(), size);
        }
        Cmd::Research { file } => {
            let plr = load_player(file, &data)?;
            cmd_research(&plr, &data);
        }
        Cmd::FillResearch { file, out, full } => {
            cmd_fill_research(file, out, *full, &data)?;
        }
        Cmd::Tasks { file } => {
            let plr = load_player(file, &data)?;
            cmd_tasks(&plr);
        }
        Cmd::Loadouts { file } => {
            let plr = load_player(file, &data)?;
            cmd_loadouts(&plr, &data);
        }
        Cmd::ApplyPresets { file, out } => {
            cmd_apply_presets(file, out, &data)?;
        }
        Cmd::SetPets { file, out, pet, light, cart, mount, hook } => {
            cmd_set_pets(file, out, [*pet, *light, *cart, *mount, *hook], &data)?;
        }
        Cmd::AddItems { file, out, ids, stack } => {
            cmd_add_items(file, out, ids, *stack, &data)?;
        }
        Cmd::SetAmmo { file, out, ids } => {
            cmd_set_ammo(file, out, ids, &data)?;
        }
        Cmd::AddBank { file, out, bank, ids, stack } => {
            cmd_add_bank(file, out, bank, ids, *stack, &data)?;
        }
        Cmd::ClearSlots { file, out, slots } => {
            cmd_clear_slots(file, out, slots, &data)?;
        }
        Cmd::SetTasks { file, out, angler, tavernkeep, golfer } => {
            cmd_set_tasks(file, out, *angler, *tavernkeep, *golfer, &data)?;
        }
        Cmd::Rename { file, name, out } => {
            let mut plr = load_player(file, &data)?;

            // Terraria 角色名上限 20 个字符
            let len = name.chars().count();
            if len == 0 || len > 20 {
                bail!("角色名长度必须在 1..=20 个字符之间，当前 {len}");
            }

            let old = plr.name.clone();
            plr.name = name.clone();

            let bytes = plr.save(&data.items)?;

            // 回读校验：确认改名生效且能重新解析
            let mut check = Player::default();
            check.load(&data.items, &bytes)?;
            if check.name != *name {
                bail!("回读校验失败：写入的名字是 {:?}", check.name);
            }

            std::fs::write(out, &bytes)?;
            println!("✓ {old} → {name}");
            println!("  输出 {}（{} 字节，已验证可解析）", out.display(), bytes.len());
        }
    }
    Ok(())
}
