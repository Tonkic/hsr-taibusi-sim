//! Compensated accumulation; the legacy reference promotes integer sums on first float.
pub fn sum(xs: impl IntoIterator<Item = f64>) -> f64 {
    mixed_sum(xs.into_iter().map(|x| (x, true)))
}
pub(crate) fn mixed_sum(xs: impl IntoIterator<Item = (f64, bool)>) -> f64 {
    let (mut hi, mut low, mut promoted) = (0_f64, 0., false);
    for (x, floating) in xs {
        let t = hi + x;
        if promoted && floating {
            low += if hi.abs() >= x.abs() {
                (hi - t) + x
            } else {
                (x - t) + hi
            };
        }
        promoted |= floating;
        hi = t;
    }
    hi + low
}
