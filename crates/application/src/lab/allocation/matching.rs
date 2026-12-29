//! Sparse rectangular assignment. Only the first n choices per member can be necessary.
use std::collections::{BTreeMap, BTreeSet};
pub(crate) type Row = BTreeMap<usize, f64>;
pub(crate) fn assign(rows: &[&Row]) -> Option<Vec<usize>> {
    let n = rows.len();
    let mut cols = BTreeSet::new();
    for row in rows {
        let mut order: Vec<_> = row.keys().copied().collect();
        order.sort_by(|a, b| row[b].total_cmp(&row[a]));
        cols.extend(order.into_iter().take(n));
    }
    let cols: Vec<_> = cols.into_iter().collect();
    let m = cols.len();
    if m < n {
        return None;
    }
    let mut u = vec![0.; n + 1];
    let mut v = vec![0.; m + 1];
    let mut owner = vec![0; m + 1];
    let mut via = vec![0; m + 1];
    for i in 1..=n {
        owner[0] = i;
        let mut j = 0;
        let mut slack = vec![f64::INFINITY; m + 1];
        let mut seen = vec![false; m + 1];
        while owner[j] != 0 {
            seen[j] = true;
            let who = owner[j];
            let mut best = f64::INFINITY;
            let mut dest = 0;
            for k in 1..=m {
                if seen[k] {
                    continue;
                }
                if let Some(&score) = rows[who - 1].get(&cols[k - 1]) {
                    let cost = -score - u[who] - v[k];
                    if cost < slack[k] {
                        slack[k] = cost;
                        via[k] = j;
                    }
                }
                if slack[k] < best {
                    best = slack[k];
                    dest = k;
                }
            }
            if !best.is_finite() {
                return None;
            }
            for k in 0..=m {
                if seen[k] {
                    u[owner[k]] += best;
                    v[k] -= best;
                } else {
                    slack[k] -= best;
                }
            }
            j = dest;
        }
        while j != 0 {
            let prev = via[j];
            owner[j] = owner[prev];
            j = prev;
        }
    }
    let mut picks = vec![0; n];
    for k in 1..=m {
        if owner[k] != 0 {
            picks[owner[k] - 1] = cols[k - 1];
        }
    }
    Some(picks)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sparse_matches_exhaustive_permutations() {
        for mask in 0..4096 {
            let rows: Vec<Row> = (0..3)
                .map(|i| {
                    (0..4)
                        .filter(|j| mask & (1 << (i * 4 + j)) != 0)
                        .map(|j| (j, ((i + 2) * (j + 3) % 7) as f64 - 4.))
                        .collect()
                })
                .collect();
            let picks = assign(&rows.iter().collect::<Vec<_>>());
            let mut best = None;
            for (&a, &x) in &rows[0] {
                for (&b, &y) in &rows[1] {
                    for (&c, &z) in &rows[2] {
                        if a != b && b != c && a != c {
                            best = Some(best.map_or(x + y + z, |v: f64| v.max(x + y + z)));
                        }
                    }
                }
            }
            assert_eq!(
                picks.map(|p| {
                    assert_eq!(p.iter().collect::<BTreeSet<_>>().len(), 3);
                    (0..3).map(|i| rows[i][&p[i]]).sum::<f64>()
                }),
                best,
                "mask {mask}"
            );
        }
    }
}
