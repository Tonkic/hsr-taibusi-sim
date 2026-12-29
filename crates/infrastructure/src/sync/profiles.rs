//! Extract a narrow numeric dialect, never execute or import TypeScript.
use super::*;
use star_domain::equipment::Stat::*;
fn bad() -> Error {
    Invalid("不支持的 Fribbels 评分表达式")
}
fn stat(s: &str, main: bool) -> Result<String> {
    let stat = match s {
        "ATK" => AttackDelta,
        "ATK_P" => AttackAddedRatio,
        "HP" => HPDelta,
        "HP_P" => HPAddedRatio,
        "DEF" => DefenceDelta,
        "DEF_P" => DefenceAddedRatio,
        "SPD" => SpeedDelta,
        "CR" => CriticalChanceBase,
        "CD" => CriticalDamageBase,
        "EHR" => StatusProbabilityBase,
        "RES" => StatusResistanceBase,
        "BE" => BreakDamageAddedRatioBase,
        _ if !main => return Err(bad()),
        "ERR" => SPRatioBase,
        "OHB" => HealRatioBase,
        "Fire_DMG" => FireAddedRatio,
        "Wind_DMG" => WindAddedRatio,
        "Lightning_DMG" => ThunderAddedRatio,
        "Ice_DMG" => IceAddedRatio,
        "Physical_DMG" => PhysicalAddedRatio,
        "Imaginary_DMG" => ImaginaryAddedRatio,
        "Quantum_DMG" => QuantumAddedRatio,
        _ => return Err(bad()),
    };
    Ok(format!("{stat:?}"))
}
fn section<'a>(s: &'a str, k: &str) -> Result<&'a str> {
    if s.matches(k).count() != 1 {
        return Err(bad());
    }
    let (left, right) = s.split_once(k).ok_or_else(bad)?;
    if left.ends_with(|c: char| c.is_alphanumeric() || c == '_') {
        return Err(bad());
    }
    let (rows, _) = right
        .trim_start()
        .strip_prefix('{')
        .and_then(|s| s.split_once('}'))
        .ok_or_else(bad)?;
    if rows.contains('{') {
        return Err(bad());
    }
    Ok(rows.trim())
}
pub(super) fn extract(raw: &[u8]) -> Result<Map<String, Value>> {
    let s = std::str::from_utf8(raw)
        .map_err(|_| bad())?
        .replace("\r\n", "\n");
    let marker = "const scoring = (): ScoringMetadata => ({";
    if s.matches(marker).count() != 1 {
        return Err(bad());
    }
    let (block, exports) = s
        .split_once(marker)
        .and_then(|(_, v)| v.split_once("\n})"))
        .ok_or_else(bad)?;
    let mut weights = Map::new();
    let mut mains = Map::new();
    let mut rows = section(block, "stats:")?;
    while !rows.is_empty() {
        let (k, tail) = rows
            .strip_prefix("[Stats.")
            .and_then(|v| v.split_once("]:"))
            .ok_or_else(bad)?;
        let (number, rest) = tail.trim_start().split_once(',').ok_or_else(bad)?;
        if number.split('.').count() > 2
            || number
                .split('.')
                .any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err(bad());
        }
        let n = number.parse::<f64>().map_err(|_| bad())?;
        if !(0.0..=2.).contains(&n) || weights.insert(stat(k, false)?, json!(n)).is_some() {
            return Err(bad());
        }
        rows = rest.trim_start();
    }
    rows = section(block, "parts:")?;
    while !rows.is_empty() {
        let (k, tail) = rows
            .strip_prefix("[Parts.")
            .and_then(|v| v.split_once("]:"))
            .ok_or_else(bad)?;
        let slot = match k {
            "Body" => "BODY",
            "Feet" => "FOOT",
            "PlanarSphere" => "NECK",
            "LinkRope" => "OBJECT",
            _ => return Err(bad()),
        };
        let (values, rest) = tail
            .trim_start()
            .strip_prefix('[')
            .and_then(|v| v.split_once("],"))
            .ok_or_else(bad)?;
        let mut choices = vec![];
        for name in values.trim().split_terminator(',') {
            let name = name.trim().strip_prefix("Stats.").ok_or_else(bad)?;
            choices.push(stat(name, true)?);
        }
        if mains.insert(slot.into(), json!(choices)).is_some() {
            return Err(bad());
        }
        rows = rest.trim_start();
    }
    if weights.len() != 12 || mains.len() != 4 {
        return Err(bad());
    }
    let rule = json!({"weights":weights,"mains":mains,"source":if s.contains("Pre-Novaflare"){"Fribbels · 强化前"}else{"Fribbels · 上游"}});
    let mut out = Map::new();
    for line in exports.lines() {
        if let Some(id) = line
            .trim_end()
            .strip_prefix("  id: '")
            .and_then(|v| v.strip_suffix("',"))
        {
            if id.len() != 4
                || !id.bytes().all(|b| b.is_ascii_digit())
                || out.insert(id.into(), rule.clone()).is_some()
            {
                return Err(bad());
            }
        }
    }
    if out.is_empty() || out.len() != exports.matches("return scoring()").count() {
        return Err(bad());
    }
    Ok(out)
}
#[test]
fn literals_only() {
    let weights = [
        "ATK", "ATK_P", "HP", "HP_P", "DEF", "DEF_P", "SPD", "CR", "CD", "EHR", "RES", "BE",
    ]
    .map(|s| format!("[Stats.{s}]: 0.5,"))
    .join("\n");
    let parts = ["Body", "Feet", "PlanarSphere", "LinkRope"]
        .map(|s| format!("[Parts.{s}]: [Stats.ATK_P],"))
        .join("\n");
    let source=format!("const scoring = (): ScoringMetadata => ({{\n stats: {{{weights}}},\n parts: {{{parts}}},\n}})\n  id: '1002',\n return scoring()\n");
    assert_eq!(
        extract(source.as_bytes()).unwrap()["1002"]["weights"]["AttackAddedRatio"],
        0.5
    );
    for (a, b) in [
        ("0.5", "compute()"),
        ("1002", "1002b1"),
        ("Stats.CR", "Stats.UNKNOWN"),
        ("0.5", "3"),
        ("0.5", "1e0"),
    ] {
        assert!(extract(source.replace(a, b).as_bytes()).is_err());
    }
}
