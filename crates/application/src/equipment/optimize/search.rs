//! Six-slot meet-in-the-middle enumeration. All candidates keep their physical IDs.
use super::*;
use std::{cmp::Reverse, collections::BinaryHeap, time::Instant};
#[derive(Clone, Copy, Debug)]
pub(super) struct Piece {
    pub index: usize,
    pub sid: usize,
    pub score: f64,
    pub speed: f64,
    pub crit: f64,
}
struct Partial<const N: usize> {
    ids: [usize; N],
    score: f64,
    speed: f64,
    crit: f64,
}
fn trim(g: &mut Vec<Piece>, width: usize, required: &Required, speed: bool, crit: bool) {
    if g.len() <= width {
        return;
    }
    g.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.index.cmp(&b.index)));
    let mut keep = vec![];
    let mut add = |p: &Piece| {
        if keep.len() < width && !keep.iter().any(|r: &Piece| r.index == p.index) {
            keep.push(*p);
        }
    };
    for sid in required.keys() {
        if let Some(p) = g.iter().find(|p| p.sid == *sid) {
            add(p);
        }
    }
    for (active, is_speed) in [(speed, true), (crit, false)] {
        if !active {
            continue;
        }
        let get = |p: &Piece| if is_speed { p.speed } else { p.crit };
        let mut ordered: Vec<_> = g.iter().collect();
        ordered.sort_by(|a, b| get(b).total_cmp(&get(a)));
        for sid in required.keys() {
            if let Some(p) = ordered.iter().find(|p| p.sid == *sid && get(p) > 0.) {
                add(p);
            }
        }
        for p in ordered.into_iter().take(width / 5) {
            add(p);
        }
    }
    for p in g.iter().take(width) {
        add(p);
    }
    *g = keep;
}
fn part<const N: usize>(
    items: [&Piece; N],
    required: &Required,
    bonuses: &Bonuses,
) -> Option<Partial<N>> {
    for (&id, &n) in required {
        if (id >= 300) == (N == 2) && items.iter().filter(|p| p.sid == id).count() < n {
            return None;
        }
    }
    let mut a = Partial {
        ids: [0; N],
        score: 0.,
        speed: 0.,
        crit: 0.,
    };
    for (i, p) in items.iter().enumerate() {
        a.ids[i] = p.index;
        a.score += p.score;
        a.speed += p.speed;
        a.crit += p.crit;
        let prior = items[..i].iter().filter(|x| x.sid == p.sid).count();
        if prior == 1 || prior == 3 {
            let [score, speed, crit] = *bonuses.get(&p.sid)?.get(prior / 2)?;
            a.score += score;
            a.speed += speed;
            a.crit += crit;
        }
    }
    Some(a)
}
pub(super) struct Batch {
    pub stats: Value,
    pub picks: Vec<(f64, [usize; 6])>,
}
impl Search<'_> {
    pub(super) fn enumerate(
        &self,
        mut groups: [Vec<Piece>; 6],
        threshold: [f64; 3],
        stop: &dyn Fn() -> bool,
    ) -> Reply<Batch> {
        let start = Instant::now();
        let [base, speed, crit] = threshold;
        let bonuses = self.bonuses(base);
        let original = groups.each_ref().map(Vec::len);
        let total = original.iter().map(|&n| n as u128).product::<u128>();
        if total > 2_000_000 {
            for g in &mut groups {
                trim(g, self.width, &self.required, speed > 0., crit > 0.);
            }
        }
        let sizes = groups.each_ref().map(Vec::len);
        let checked = sizes.iter().product::<usize>();
        let mut pairs = vec![];
        for a in &groups[4] {
            for b in &groups[5] {
                if let Some(pair) = part([a, b], &self.required, &bonuses) {
                    pairs.push(pair);
                }
            }
        }
        let mut heap = BinaryHeap::new();
        let mut matched = 0usize;
        for code in 0..sizes[..4].iter().product::<usize>() {
            if code % 128 == 0 && stop() {
                return Err("配装搜索已取消或超时".into());
            }
            let mut n = code;
            let items = std::array::from_fn::<_, 4, _>(|i| {
                let pos = n % sizes[i];
                n /= sizes[i];
                &groups[i][pos]
            });
            let Some(left) = part(items, &self.required, &bonuses) else {
                continue;
            };
            for right in &pairs {
                if left.speed + right.speed + EPS < speed || left.crit + right.crit + EPS < crit {
                    continue;
                }
                matched += 1;
                let score = ((left.score + right.score) * 1e9).round() as i64;
                let ids = [
                    left.ids[0],
                    left.ids[1],
                    left.ids[2],
                    left.ids[3],
                    right.ids[0],
                    right.ids[1],
                ];
                let entry = Reverse((score, Reverse(ids)));
                if heap.len() < self.top {
                    heap.push(entry);
                } else if entry < *heap.peek().unwrap() {
                    *heap.peek_mut().unwrap() = entry;
                }
            }
        }
        let picks = heap
            .into_sorted_vec()
            .into_iter()
            .map(|Reverse((n, Reverse(ids)))| (n as f64 / 1e9, ids))
            .collect();
        let stats = json!({"original":original,"sizes":sizes,"total":total.to_string(),"checked":checked,"trimmed":sizes!=original,"matched":matched,"workers":1,"search_ms":start.elapsed().as_secs_f64()*1000.});
        Ok(Batch { stats, picks })
    }
}
