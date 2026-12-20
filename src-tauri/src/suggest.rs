//! O que o personagem sugere: só pela hora e pelo que foi aberto aqui no IconApp.
//! Não olha outros programas.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::library::Item;

/// Modos que a pessoa escolhe, e a categoria de cada um.
pub const MODES: [(&str, &str); 3] = [("estudar", "estudos"), ("trabalhar", "trabalho"), ("jogar", "jogos")];

const MINUTE: u64 = 60_000;
const DAY: u64 = 24 * 60 * MINUTE;
/// Aberturas a até uma hora e meia do horário de agora contam.
const NEAR: i64 = 90;
/// Quanto um app precisa ter sido aberto nesse horário para virar sugestão.
const APP_SCORE: f64 = 2.0;
const MODE_SCORE: f64 = 4.0;
const MODE_SHARE: f64 = 0.6;
/// Não sugere o que acabou de ser aberto.
const RECENT: u64 = 3 * 60 * MINUTE;
/// Quantas aberturas cada app guarda.
pub const HISTORY: usize = 40;

#[derive(Serialize, PartialEq, Debug)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Suggestion {
    App { id: String, name: String, key: String },
    Mode { mode: String, key: String },
}

/// Horário local: minuto do dia e se é fim de semana. `offset` é o do JavaScript,
/// em minutos, positivo a oeste de Greenwich.
fn local(ms: u64, offset: i64) -> (i64, bool) {
    let minutes = (ms / MINUTE) as i64 - offset;
    let day = minutes.div_euclid(24 * 60);
    // 1º de janeiro de 1970 foi quinta-feira; 0 é domingo.
    let weekday = (day + 4).rem_euclid(7);
    (minutes.rem_euclid(24 * 60), weekday == 0 || weekday == 6)
}

/// Quanto uma abertura antiga conta para o horário de agora.
fn weight(opened: u64, now: u64, offset: i64) -> f64 {
    let ((then, then_weekend), (at, weekend)) = (local(opened, offset), local(now, offset));
    let gap = (then - at).abs();
    let gap = gap.min(24 * 60 - gap);
    if gap > NEAR || opened > now {
        return 0.0;
    }
    let same_kind_of_day = if then_weekend == weekend { 1.0 } else { 0.4 };
    let age = (now - opened) as f64 / DAY as f64;
    (1.0 - gap as f64 / 180.0) * same_kind_of_day * 0.5f64.powf(age / 30.0)
}

fn score(item: &Item, now: u64, offset: i64) -> f64 {
    item.history.iter().map(|&at| weight(at, now, offset)).sum()
}

pub fn suggest(
    items: &[Item],
    mode: Option<&str>,
    snoozed: &BTreeMap<String, u64>,
    now: u64,
    offset: i64,
) -> Option<Suggestion> {
    let awake = |key: &str| snoozed.get(key).is_none_or(|&until| until <= now);
    let mode_category = MODES.iter().find(|(id, _)| Some(*id) == mode).map(|(_, c)| *c);
    let live: Vec<_> = items.iter().filter(|item| !item.gone).collect();

    // Primeiro, um modo que combina com o horário.
    let total: f64 = live.iter().map(|item| score(item, now, offset)).sum();
    for (id, category) in MODES {
        let part: f64 = live
            .iter()
            .filter(|item| item.category == category)
            .map(|item| score(item, now, offset))
            .sum();
        let key = format!("modo:{id}");
        if Some(id) != mode && part >= MODE_SCORE && part / total >= MODE_SHARE && awake(&key) {
            return Some(Suggestion::Mode { mode: id.into(), key });
        }
    }

    live.iter()
        .filter(|item| mode_category.is_none_or(|c| item.category == c))
        .filter(|item| item.last_opened + RECENT <= now)
        .map(|item| (score(item, now, offset), item))
        .filter(|(score, item)| *score >= APP_SCORE && awake(&format!("app:{}", item.id)))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, item)| Suggestion::App {
            id: item.id.clone(),
            name: item.name.clone(),
            key: format!("app:{}", item.id),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: u64 = 60 * MINUTE;
    /// Uma segunda-feira, 20h, no horário de Brasília (offset 180).
    const NOW: u64 = 1_797_894_000_000;
    const BRT: i64 = 180;

    fn item(id: &str, category: &str, history: Vec<u64>) -> Item {
        Item {
            id: id.into(),
            name: id.into(),
            category: category.into(),
            history,
            ..Item::default()
        }
    }

    /// Aberturas nos dias úteis anteriores, no mesmo horário.
    fn weekdays(count: u64, shift: u64) -> Vec<u64> {
        (1..=count).map(|week| NOW - week * 7 * DAY + shift).collect()
    }

    #[test]
    fn knows_the_local_time() {
        assert_eq!(local(NOW, BRT), (20 * 60, false));
        assert_eq!(local(NOW + 5 * DAY, BRT).1, true);
        assert_eq!(local(NOW, -60).0, 0);
    }

    #[test]
    fn suggests_what_is_opened_at_this_hour() {
        let none = BTreeMap::new();
        let items = [
            item("jogo", "jogos", weekdays(4, 20 * MINUTE)),
            item("editor", "trabalho", weekdays(4, 10 * HOUR)),
        ];
        let got = suggest(&items, Some("jogar"), &none, NOW, BRT);
        assert!(matches!(got, Some(Suggestion::App { ref id, .. }) if id == "jogo"), "{got:?}");
        // Outro horário: nada.
        assert_eq!(suggest(&items, Some("jogar"), &none, NOW + 5 * HOUR, BRT), None);
        // Poucas vezes não basta.
        let once = [item("jogo", "jogos", weekdays(1, 0))];
        assert_eq!(suggest(&once, None, &none, NOW, BRT), None);
    }

    #[test]
    fn respects_snooze_recent_mode_and_uninstalled() {
        let mut items = [item("jogo", "jogos", weekdays(4, 0))];
        let mut snoozed = BTreeMap::from([("app:jogo".to_string(), NOW + 30 * MINUTE)]);
        assert_eq!(suggest(&items, Some("jogar"), &snoozed, NOW, BRT), None);
        assert!(suggest(&items, Some("jogar"), &snoozed, NOW + 31 * MINUTE, BRT).is_some());
        snoozed.clear();
        assert_eq!(suggest(&items, Some("estudar"), &snoozed, NOW, BRT), None);
        items[0].last_opened = NOW - HOUR;
        assert_eq!(suggest(&items, Some("jogar"), &snoozed, NOW, BRT), None);
        items[0].last_opened = 0;
        items[0].gone = true;
        assert_eq!(suggest(&items, Some("jogar"), &snoozed, NOW, BRT), None);
    }

    #[test]
    fn suggests_a_mode_before_an_app() {
        let none = BTreeMap::new();
        let items = [
            item("a", "jogos", weekdays(4, 0)),
            item("b", "jogos", weekdays(3, 30 * MINUTE)),
            item("c", "trabalho", weekdays(1, 0)),
        ];
        let got = suggest(&items, None, &none, NOW, BRT);
        assert_eq!(got, Some(Suggestion::Mode { mode: "jogar".into(), key: "modo:jogar".into() }));
        let snoozed = BTreeMap::from([("modo:jogar".to_string(), NOW + HOUR)]);
        assert!(matches!(suggest(&items, None, &snoozed, NOW, BRT), Some(Suggestion::App { .. })));
        // Já no modo: sugere o app.
        assert!(matches!(suggest(&items, Some("jogar"), &none, NOW, BRT), Some(Suggestion::App { .. })));
    }
}
