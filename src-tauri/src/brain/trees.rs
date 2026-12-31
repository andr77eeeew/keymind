//! Gradient boosted regression trees, small and deterministic. See ADR-0030.
//!
//! Boosting adds small trees one after another, each fitted to what the ones before it still get
//! wrong. Every column is first cut into a few bins, so a tree looks at bins and not at rows when it
//! searches for a split. All loops run in a fixed order and ties go to the first candidate: the same
//! rows give the same trees.

/// At most this many bins per column. The features here have few distinct values.
const MAX_BINS: usize = 32;

/// Rows with weights, stored by column.
#[derive(Debug, Clone, Default)]
pub struct Table {
    pub columns: Vec<Vec<f64>>,
    pub target: Vec<f64>,
    pub weight: Vec<f64>,
}

impl Table {
    pub fn new(columns: usize) -> Self {
        Self {
            columns: vec![Vec::new(); columns],
            ..Self::default()
        }
    }

    /// Adds a row. `values` has one number for each column.
    pub fn push(&mut self, values: &[f64], target: f64, weight: f64) {
        for (column, value) in self.columns.iter_mut().zip(values) {
            column.push(*value);
        }
        self.target.push(target);
        self.weight.push(weight);
    }

    pub fn len(&self) -> usize {
        self.target.len()
    }

    pub fn is_empty(&self) -> bool {
        self.target.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub rounds: usize,
    pub depth: usize,
    /// How much of each tree is added. Small steps generalise better and need more rounds.
    pub rate: f64,
    /// The least weight on either side of a split.
    pub min_weight: f64,
    /// Weight of "no correction" in every leaf, so a leaf with little data stays careful.
    pub ridge: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Node {
    /// Goes to `low` when the value is under `at`, otherwise to `low + 1`.
    Split {
        column: usize,
        at: f64,
        low: usize,
    },
    Leaf(f64),
}

#[derive(Debug, Clone, PartialEq)]
struct Tree(Vec<Node>);

impl Tree {
    fn predict(&self, values: &[f64]) -> f64 {
        let mut index = 0;
        loop {
            match self.0.get(index) {
                Some(Node::Split { column, at, low }) => {
                    let value = values.get(*column).copied().unwrap_or(0.0);
                    index = if value < *at { *low } else { *low + 1 };
                }
                Some(Node::Leaf(value)) => return *value,
                None => return 0.0,
            }
        }
    }
}

/// A fitted model.
#[derive(Debug, Clone, PartialEq)]
pub struct Trees {
    base: f64,
    trees: Vec<Tree>,
}

impl Trees {
    pub fn predict(&self, values: &[f64]) -> f64 {
        self.base + self.trees.iter().map(|t| t.predict(values)).sum::<f64>()
    }
}

/// One column cut into bins: the bin of every row, and the value each cut lies at.
struct Binned {
    bins: Vec<u8>,
    cuts: Vec<f64>,
}

fn bin(column: &[f64]) -> Binned {
    let mut sorted = column.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mut distinct = sorted.clone();
    distinct.dedup();
    let cuts: Vec<f64> = if distinct.len() <= MAX_BINS {
        distinct
            .windows(2)
            .map(|w| f64::midpoint(w[0], w[1]))
            .collect()
    } else {
        // Equal shares of the rows instead of equal steps of the value.
        let mut cuts: Vec<f64> = (1..MAX_BINS)
            .map(|i| sorted[i * sorted.len() / MAX_BINS])
            .collect();
        cuts.dedup();
        cuts
    };
    let bins = column
        .iter()
        .map(|value| cuts.partition_point(|cut| cut <= value) as u8)
        .collect();
    Binned { bins, cuts }
}

#[derive(Debug, Clone, Copy, Default)]
struct Sum {
    weight: f64,
    residual: f64,
}

impl Sum {
    fn minus(self, other: Sum) -> Sum {
        Sum {
            weight: self.weight - other.weight,
            residual: self.residual - other.residual,
        }
    }

    /// How much of the squared error a leaf with these rows removes.
    fn score(self, ridge: f64) -> f64 {
        self.residual * self.residual / (self.weight + ridge)
    }
}

struct Split {
    column: usize,
    bin: usize,
    gain: f64,
}

/// `None` without rows.
pub fn fit(table: &Table, settings: Settings) -> Option<Trees> {
    let total: f64 = table.weight.iter().sum();
    if table.is_empty() || total <= 0.0 {
        return None;
    }
    let weighted: f64 = table
        .target
        .iter()
        .zip(&table.weight)
        .map(|(y, w)| y * w)
        .sum();
    let base = weighted / total;
    let columns: Vec<Binned> = table.columns.iter().map(|column| bin(column)).collect();
    let mut residual: Vec<f64> = table.target.iter().map(|y| y - base).collect();
    let trees = (0..settings.rounds)
        .map(|_| grow(&columns, &table.weight, &mut residual, settings))
        .collect();
    Some(Trees { base, trees })
}

/// Grows one tree level by level and takes what it explains out of `residual`.
fn grow(columns: &[Binned], weight: &[f64], residual: &mut [f64], settings: Settings) -> Tree {
    let mut nodes = vec![Node::Leaf(0.0)];
    let mut place = vec![0usize; residual.len()];
    // The nodes of this level that may still be split.
    let mut open = vec![0usize];
    for _ in 0..settings.depth {
        let sums = histograms(columns, weight, residual, &place, &open, nodes.len());
        let mut next = Vec::new();
        for (slot, &node) in open.iter().enumerate() {
            let Some(split) = best_split(columns, &sums[slot], settings) else {
                continue;
            };
            let low = nodes.len();
            nodes[node] = Node::Split {
                column: split.column,
                at: columns[split.column].cuts[split.bin],
                low,
            };
            nodes.extend([Node::Leaf(0.0), Node::Leaf(0.0)]);
            next.extend([low, low + 1]);
        }
        if next.is_empty() {
            break;
        }
        for (row, node) in place.iter_mut().enumerate() {
            if let Node::Split { column, at, low } = nodes[*node] {
                let binned = &columns[column];
                let bin = usize::from(binned.bins[row]);
                // The bin is under the cut exactly when the value is.
                *node = if bin < binned.cuts.partition_point(|cut| *cut <= at) {
                    low
                } else {
                    low + 1
                };
            }
        }
        open = next;
    }

    let mut leaves = vec![Sum::default(); nodes.len()];
    for ((node, w), r) in place.iter().zip(weight).zip(residual.iter()) {
        leaves[*node].weight += w;
        leaves[*node].residual += w * r;
    }
    for (node, sum) in nodes.iter_mut().zip(&leaves) {
        if let Node::Leaf(value) = node {
            *value = settings.rate * sum.residual / (sum.weight + settings.ridge);
        }
    }
    for (node, r) in place.iter().zip(residual.iter_mut()) {
        if let Node::Leaf(value) = nodes[*node] {
            *r -= value;
        }
    }
    Tree(nodes)
}

/// The sums of every bin, by open node and column.
fn histograms(
    columns: &[Binned],
    weight: &[f64],
    residual: &[f64],
    place: &[usize],
    open: &[usize],
    nodes: usize,
) -> Vec<Vec<Vec<Sum>>> {
    let mut slots = vec![usize::MAX; nodes];
    for (slot, node) in open.iter().enumerate() {
        slots[*node] = slot;
    }
    let mut sums: Vec<Vec<Vec<Sum>>> = open
        .iter()
        .map(|_| {
            columns
                .iter()
                .map(|column| vec![Sum::default(); column.cuts.len() + 1])
                .collect()
        })
        .collect();
    for (index, column) in columns.iter().enumerate() {
        for (row, bin) in column.bins.iter().enumerate() {
            let slot = slots[place[row]];
            if slot != usize::MAX {
                let sum = &mut sums[slot][index][usize::from(*bin)];
                sum.weight += weight[row];
                sum.residual += weight[row] * residual[row];
            }
        }
    }
    sums
}

fn best_split(columns: &[Binned], sums: &[Vec<Sum>], settings: Settings) -> Option<Split> {
    let mut best: Option<Split> = None;
    for (column, bins) in sums.iter().enumerate() {
        let all = bins.iter().fold(Sum::default(), |a, b| Sum {
            weight: a.weight + b.weight,
            residual: a.residual + b.residual,
        });
        let mut low = Sum::default();
        // The last bin has no cut after it.
        for (bin, sum) in bins.iter().enumerate().take(columns[column].cuts.len()) {
            low.weight += sum.weight;
            low.residual += sum.residual;
            let high = all.minus(low);
            if low.weight < settings.min_weight || high.weight < settings.min_weight {
                continue;
            }
            let gain =
                low.score(settings.ridge) + high.score(settings.ridge) - all.score(settings.ridge);
            if gain > best.as_ref().map_or(1e-12, |b| b.gain) {
                best = Some(Split { column, bin, gain });
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand_chacha::ChaCha8Rng;
    use rand_chacha::rand_core::{Rng, SeedableRng};

    const SETTINGS: Settings = Settings {
        rounds: 100,
        depth: 3,
        rate: 0.1,
        min_weight: 20.0,
        ridge: 10.0,
    };

    /// Two columns that matter and one that does not. The first two only work together.
    fn table(rows: usize, noise: f64) -> Table {
        let mut rng = ChaCha8Rng::seed_from_u64(7);
        let mut share = || f64::from(rng.next_u32()) / f64::from(u32::MAX);
        let mut table = Table::new(3);
        for _ in 0..rows {
            let row = [(share() * 7.99).floor(), (share() * 2.99).floor(), share()];
            let y = truth(&row) + noise * (2.0 * share() - 1.0);
            table.push(&row, y, 1.0);
        }
        table
    }

    fn truth(row: &[f64]) -> f64 {
        if row[0] >= 4.0 && row[1] == 2.0 {
            1.5
        } else {
            1.0
        }
    }

    #[test]
    fn a_rule_of_two_columns_is_found_under_noise() {
        let trees = fit(&table(4000, 0.5), SETTINGS).unwrap();
        for (row, wanted) in [
            ([6.0, 2.0, 0.5], 1.5),
            ([6.0, 1.0, 0.5], 1.0),
            ([1.0, 2.0, 0.5], 1.0),
        ] {
            let got = trees.predict(&row);
            assert!((got - wanted).abs() < 0.06, "{row:?}: {got}");
        }
    }

    #[test]
    fn the_same_rows_give_the_same_trees() {
        let table = table(1000, 0.5);
        assert_eq!(fit(&table, SETTINGS), fit(&table, SETTINGS));
    }

    #[test]
    fn a_row_with_twice_the_weight_is_the_row_twice() {
        let mut twice = Table::new(1);
        let mut heavy = Table::new(1);
        for i in 0..50 {
            let (x, y) = (f64::from(i % 5), f64::from(i % 3));
            twice.push(&[x], y, 1.0);
            twice.push(&[x], y, 1.0);
            heavy.push(&[x], y, 2.0);
        }
        let (a, b) = (
            fit(&twice, SETTINGS).unwrap(),
            fit(&heavy, SETTINGS).unwrap(),
        );
        for x in 0..5 {
            let x = [f64::from(x)];
            assert!((a.predict(&x) - b.predict(&x)).abs() < 1e-9);
        }
    }

    #[test]
    fn a_wide_column_is_cut_into_shares_and_an_unseen_value_goes_to_the_nearest_one() {
        let mut table = Table::new(1);
        for i in 0..5000 {
            let x = f64::from(i);
            table.push(&[x], if x < 2500.0 { 0.0 } else { 1.0 }, 1.0);
        }
        let trees = fit(&table, SETTINGS).unwrap();
        assert!(trees.predict(&[-10.0]) < 0.01);
        assert!(trees.predict(&[9999.0]) > 0.99);
    }

    #[test]
    fn little_data_gives_the_mean_and_none_gives_nothing() {
        let mut table = Table::new(1);
        assert!(fit(&table, SETTINGS).is_none());
        table.push(&[1.0], 3.0, 2.0);
        table.push(&[2.0], 6.0, 1.0);
        let trees = fit(&table, SETTINGS).unwrap();
        assert!((trees.predict(&[1.0]) - 4.0).abs() < 1e-9);
    }
}
