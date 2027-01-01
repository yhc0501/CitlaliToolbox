//! 祈愿统计计算，算法对齐 C# 版 `GachaStatisticsFactory` / `TypedWishSummaryBuilder`。

use std::collections::HashMap;

use chrono::{DateTime, Utc};

use crate::gacha::db::GachaItem;
use crate::gacha::metadata::Metadata;

#[derive(Debug, Clone)]
pub struct SummaryItem {
    pub item_id: u32,
    pub name: String,
    /// 元数据中的图标名（如 `UI_AvatarIcon_Ayaka`）
    pub icon: String,
    pub quality: u8,
    pub is_up: bool,
    /// 距上一次五星的抽数
    pub last_pull: i32,
    /// 距上一次 UP 五星的抽数（仅 UP 五星有效）
    pub total_cycle_pull: i32,
    pub time: DateTime<Utc>,
}

#[derive(Debug, Clone, Default)]
pub struct WishSummary {
    pub label: String,
    pub gacha_type: i32,
    pub total: i32,
    pub orange: i32,
    pub purple: i32,
    pub blue: i32,
    pub orange_percent: f64,
    pub purple_percent: f64,
    pub blue_percent: f64,
    pub min_orange: i32,
    pub max_orange: i32,
    pub last_orange: i32,
    pub last_purple: i32,
    pub last_blue: i32,
    pub guarantee_orange: i32,
    pub guarantee_purple: i32,
    pub avg_orange: f64,
    pub avg_up_orange: f64,
    pub avg_purple: f64,
    /// 五星记录（最新在前）
    pub summaries: Vec<SummaryItem>,
    /// 四星记录（最新在前），在柱状图视图中按开关展示
    pub four_stars: Vec<SummaryItem>,
    /// 该卡池最早 / 最晚一条记录的时间
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
}

impl WishSummary {
    pub fn has_data(&self) -> bool {
        self.total > 0
    }

    /// 当期 UP 五星数量。
    pub fn up_count(&self) -> i32 {
        self.summaries.iter().filter(|item| item.is_up).count() as i32
    }

    pub fn period(&self) -> String {
        match self.from.zip(self.to) {
            Some((from, to)) => format!(
                "{} ~ {}",
                from.with_timezone(&chrono::Local).format("%Y-%m-%d"),
                to.with_timezone(&chrono::Local).format("%Y-%m-%d")
            ),
            None => String::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct CountItem {
    pub id: u32,
    pub name: String,
    pub quality: u8,
    pub count: i32,
}

#[derive(Debug, Clone)]
pub struct HistoryWish {
    pub name: String,
    pub version: String,
    pub gacha_type: i32,
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    pub total_count: i32,
    pub orange_up: Vec<CountItem>,
    pub purple_up: Vec<CountItem>,
    pub orange_counts: Vec<CountItem>,
    pub purple_counts: Vec<CountItem>,
    pub blue_counts: Vec<CountItem>,
}

#[derive(Debug, Clone, Default)]
pub struct Statistics {
    pub avatar: WishSummary,
    pub weapon: WishSummary,
    pub standard: WishSummary,
    pub chronicled: WishSummary,
    pub novice: WishSummary,
    pub history: Vec<HistoryWish>,
    pub orange_avatars: Vec<CountItem>,
    pub purple_avatars: Vec<CountItem>,
    pub orange_weapons: Vec<CountItem>,
    pub purple_weapons: Vec<CountItem>,
    pub blue_weapons: Vec<CountItem>,
    pub total_pulls: i32,
    pub total_orange: i32,
    pub total_purple: i32,
    pub total_blue: i32,
}

pub fn compute(metadata: &Metadata, items: &[GachaItem]) -> Statistics {
    let mut items = items.to_vec();
    items.sort_by(|a, b| a.time.cmp(&b.time).then(a.id.cmp(&b.id)));

    let avatar = summarize(&items, metadata, 301, "角色活动祈愿", 90, 10);
    let weapon = summarize(&items, metadata, 302, "武器活动祈愿", 80, 10);
    let standard = summarize(&items, metadata, 200, "常驻祈愿", 90, 10);
    let chronicled = summarize(&items, metadata, 500, "集录祈愿", 90, 10);
    let novice = summarize(&items, metadata, 100, "新手祈愿", 90, 10);

    let mut orange_avatar_counts: HashMap<u32, i32> = HashMap::new();
    let mut purple_avatar_counts: HashMap<u32, i32> = HashMap::new();
    let mut orange_weapon_counts: HashMap<u32, i32> = HashMap::new();
    let mut purple_weapon_counts: HashMap<u32, i32> = HashMap::new();
    let mut blue_weapon_counts: HashMap<u32, i32> = HashMap::new();

    let mut total_pulls = 0;
    let mut total_orange = 0;
    let mut total_purple = 0;
    let mut total_blue = 0;

    for item in &items {
        let Some(info) = metadata.item(item.item_id) else {
            continue;
        };
        total_pulls += 1;
        match (info.is_avatar, info.quality) {
            (true, 5) => {
                total_orange += 1;
                *orange_avatar_counts.entry(item.item_id).or_insert(0) += 1;
            }
            (true, 4) => {
                total_purple += 1;
                *purple_avatar_counts.entry(item.item_id).or_insert(0) += 1;
            }
            (false, 5) => {
                total_orange += 1;
                *orange_weapon_counts.entry(item.item_id).or_insert(0) += 1;
            }
            (false, 4) => {
                total_purple += 1;
                *purple_weapon_counts.entry(item.item_id).or_insert(0) += 1;
            }
            (false, 3) => {
                total_blue += 1;
                *blue_weapon_counts.entry(item.item_id).or_insert(0) += 1;
            }
            _ => {}
        }
    }

    let history = build_history(&items, metadata);

    Statistics {
        avatar,
        weapon,
        standard,
        chronicled,
        novice,
        history,
        orange_avatars: to_count_items(orange_avatar_counts, metadata),
        purple_avatars: to_count_items(purple_avatar_counts, metadata),
        orange_weapons: to_count_items(orange_weapon_counts, metadata),
        purple_weapons: to_count_items(purple_weapon_counts, metadata),
        blue_weapons: to_count_items(blue_weapon_counts, metadata),
        total_pulls,
        total_orange,
        total_purple,
        total_blue,
    }
}

fn to_count_items(counts: HashMap<u32, i32>, metadata: &Metadata) -> Vec<CountItem> {
    let mut result: Vec<CountItem> = counts
        .into_iter()
        .filter_map(|(id, count)| {
            metadata.item(id).map(|info| CountItem {
                id,
                name: info.name.clone(),
                quality: info.quality,
                count,
            })
        })
        .collect();
    result.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.id.cmp(&b.id)));
    result
}

fn summarize(
    items: &[GachaItem],
    metadata: &Metadata,
    query_type: i32,
    label: &str,
    guarantee_orange: i32,
    guarantee_purple: i32,
) -> WishSummary {
    let mut summary = WishSummary {
        label: label.to_owned(),
        gacha_type: query_type,
        guarantee_orange,
        guarantee_purple,
        ..Default::default()
    };

    let mut last_orange = 0;
    let mut last_purple = 0;
    let mut last_blue = 0;
    let mut last_up_orange = 0;

    let mut orange_pulls: Vec<i32> = Vec::new();
    let mut up_pulls: Vec<i32> = Vec::new();
    let mut purple_pulls: Vec<i32> = Vec::new();

    let is_event_wish = query_type != 100 && query_type != 200;

    for item in items {
        if item.query_type != query_type {
            continue;
        }
        let Some(info) = metadata.item(item.item_id) else {
            continue;
        };

        if summary.from.is_none() {
            summary.from = Some(item.time);
        }
        summary.to = Some(item.time);

        last_orange += 1;
        last_purple += 1;
        last_blue += 1;
        last_up_orange += 1;
        summary.total += 1;

        match info.quality {
            5 => {
                if summary.min_orange == 0 || last_orange < summary.min_orange {
                    summary.min_orange = last_orange;
                }
                if last_orange > summary.max_orange {
                    summary.max_orange = last_orange;
                }
                orange_pulls.push(last_orange);

                let is_up = if is_event_wish {
                    metadata
                        .is_up_orange(item.gacha_type as u32, item.time, item.item_id)
                        .unwrap_or(false)
                } else {
                    false
                };

                let cycle = if is_up {
                    up_pulls.push(last_up_orange);
                    let cycle = last_up_orange;
                    last_up_orange = 0;
                    cycle
                } else {
                    0
                };

                summary.summaries.push(SummaryItem {
                    item_id: item.item_id,
                    name: info.name.clone(),
                    icon: info.icon.clone(),
                    quality: info.quality,
                    is_up,
                    last_pull: last_orange,
                    total_cycle_pull: cycle,
                    time: item.time,
                });

                last_orange = 0;
                // 五星同样会重置四星保底计数，否则后续四星的实际抽数会多算 1 抽。
                last_purple = 0;
                summary.orange += 1;
            }
            4 => {
                purple_pulls.push(last_purple);
                summary.four_stars.push(SummaryItem {
                    item_id: item.item_id,
                    name: info.name.clone(),
                    icon: info.icon.clone(),
                    quality: info.quality,
                    is_up: false,
                    last_pull: last_purple,
                    total_cycle_pull: 0,
                    time: item.time,
                });
                last_purple = 0;
                summary.purple += 1;
            }
            3 => {
                last_blue = 0;
                summary.blue += 1;
            }
            _ => {}
        }
    }

    summary.last_orange = last_orange;
    summary.last_purple = last_purple;
    summary.last_blue = last_blue;

    if summary.total > 0 {
        let total = summary.total as f64;
        summary.orange_percent = summary.orange as f64 / total;
        summary.purple_percent = summary.purple as f64 / total;
        summary.blue_percent = summary.blue as f64 / total;
    }
    if !orange_pulls.is_empty() {
        summary.avg_orange = orange_pulls.iter().sum::<i32>() as f64 / orange_pulls.len() as f64;
    }
    if !up_pulls.is_empty() {
        summary.avg_up_orange = up_pulls.iter().sum::<i32>() as f64 / up_pulls.len() as f64;
    }
    if !purple_pulls.is_empty() {
        summary.avg_purple = purple_pulls.iter().sum::<i32>() as f64 / purple_pulls.len() as f64;
    }

    summary.summaries.reverse();
    summary.four_stars.reverse();
    summary
}

fn build_history(items: &[GachaItem], metadata: &Metadata) -> Vec<HistoryWish> {
    use crate::gacha::metadata::{event_pool, EVENT_TIME_TOLERANCE_HOURS};

    #[derive(Default)]
    struct Acc {
        total_count: i32,
        orange_up: HashMap<u32, i32>,
        purple_up: HashMap<u32, i32>,
        orange_counts: HashMap<u32, i32>,
        purple_counts: HashMap<u32, i32>,
        blue_counts: HashMap<u32, i32>,
    }

    let events: Vec<&crate::gacha::metadata::GachaEvent> = metadata
        .gacha_events
        .iter()
        .filter(|event| matches!(event.gacha_type, 301 | 400 | 302 | 500))
        .collect();
    let mut accumulators: Vec<Acc> = (0..events.len()).map(|_| Acc::default()).collect();
    let tolerance = chrono::Duration::hours(EVENT_TIME_TOLERANCE_HOURS);

    for item in items {
        let Some(info) = metadata.item(item.item_id) else {
            continue;
        };
        let item_pool = event_pool(item.gacha_type as u32);
        let mut best: Option<(usize, (bool, bool, i64, DateTime<Utc>))> = None;
        for (index, event) in events.iter().enumerate() {
            if event_pool(event.gacha_type) != item_pool {
                continue;
            }
            if item.time < event.from - tolerance || item.time > event.to + tolerance {
                continue;
            }
            let distance = if item.time < event.from {
                (event.from - item.time).num_seconds()
            } else if item.time > event.to {
                (item.time - event.to).num_seconds()
            } else {
                0
            };
            let up_match = info.quality == 5 && event.up_orange.contains(&item.item_id);
            let exact_type = event.gacha_type == item.gacha_type as u32;
            let score = (up_match, exact_type, -distance, event.from);
            if best.map(|(_, current)| score > current).unwrap_or(true) {
                best = Some((index, score));
            }
        }

        let Some((index, _)) = best else {
            continue;
        };
        let event = events[index];
        let acc = &mut accumulators[index];
        acc.total_count += 1;
        match info.quality {
            5 => {
                *acc.orange_counts.entry(item.item_id).or_insert(0) += 1;
                if event.up_orange.contains(&item.item_id) {
                    *acc.orange_up.entry(item.item_id).or_insert(0) += 1;
                }
            }
            4 => {
                *acc.purple_counts.entry(item.item_id).or_insert(0) += 1;
                if event.up_purple.contains(&item.item_id) {
                    *acc.purple_up.entry(item.item_id).or_insert(0) += 1;
                }
            }
            3 => {
                *acc.blue_counts.entry(item.item_id).or_insert(0) += 1;
            }
            _ => {}
        }
    }

    let mut result = Vec::new();
    for (event, acc) in events.iter().zip(accumulators) {
        if acc.total_count == 0 {
            continue;
        }

        let mut orange_up_list = to_count_items(acc.orange_up, metadata);
        // 保留卡池中的全部 UP 角色（即便本次未抽到，也展示为 0）
        for id in &event.up_orange {
            if !orange_up_list.iter().any(|item| item.id == *id) {
                if let Some(info) = metadata.item(*id) {
                    orange_up_list.push(CountItem {
                        id: *id,
                        name: info.name.clone(),
                        quality: info.quality,
                        count: 0,
                    });
                }
            }
        }

        let mut purple_up_list = to_count_items(acc.purple_up, metadata);
        for id in &event.up_purple {
            if !purple_up_list.iter().any(|item| item.id == *id) {
                if let Some(info) = metadata.item(*id) {
                    purple_up_list.push(CountItem {
                        id: *id,
                        name: info.name.clone(),
                        quality: info.quality,
                        count: 0,
                    });
                }
            }
        }

        result.push(HistoryWish {
            name: event.name.clone(),
            version: event.version.clone(),
            gacha_type: event.gacha_type as i32,
            from: event.from,
            to: event.to,
            total_count: acc.total_count,
            orange_up: orange_up_list,
            purple_up: purple_up_list,
            orange_counts: to_count_items(acc.orange_counts, metadata),
            purple_counts: to_count_items(acc.purple_counts, metadata),
            blue_counts: to_count_items(acc.blue_counts, metadata),
        });
    }

    result.sort_by(|a, b| b.from.cmp(&a.from));
    result
}
