//! Lane layout for the commit graph. Commits must be in topo order (children first).
//! Lanes keep their column for their whole life, so straight edges stay straight.

use crate::git::Commit;

pub struct Row {
    pub col: usize,
    /// Edges from the top of the row to its center, as (from lane, to lane).
    pub top: Vec<(usize, usize)>,
    /// Edges from the center of the row to its bottom.
    pub bottom: Vec<(usize, usize)>,
}

pub fn build(commits: &[Commit]) -> (Vec<Row>, usize) {
    // Each lane holds the hash of the commit it is waiting for.
    let mut lanes: Vec<Option<&str>> = vec![];
    let mut rows = Vec::with_capacity(commits.len());
    let mut max = 1;

    for c in commits {
        let h = c.hash.as_str();
        let col = match lanes.iter().position(|l| *l == Some(h)) {
            Some(i) => i,
            None => free_slot(&mut lanes),
        };

        let top = lanes
            .iter()
            .enumerate()
            .filter_map(|(i, l)| l.map(|x| (i, if x == h { col } else { i })))
            .collect();

        for l in lanes.iter_mut() {
            if *l == Some(h) {
                *l = None;
            }
        }

        let mut bottom: Vec<(usize, usize)> =
            lanes.iter().enumerate().filter(|(_, l)| l.is_some()).map(|(i, _)| (i, i)).collect();

        for (n, p) in c.parents.iter().enumerate() {
            let p = p.as_str();
            let j = match lanes.iter().position(|l| *l == Some(p)) {
                // First parent already expected further right: pull that lane in here,
                // so the mainline stays in the leftmost column.
                Some(j) if n == 0 && j > col => {
                    lanes[j] = None;
                    lanes[col] = Some(p);
                    if let Some(e) = bottom.iter_mut().find(|e| e.0 == j) {
                        e.1 = col;
                    }
                    col
                }
                Some(j) => j, // parent already expected by another lane: join it
                None => {
                    let j = if n == 0 { col } else { free_slot(&mut lanes) };
                    lanes[j] = Some(p);
                    j
                }
            };
            bottom.push((col, j));
        }

        while lanes.last() == Some(&None) {
            lanes.pop();
        }
        max = max.max(lanes.len()).max(col + 1);
        rows.push(Row { col, top, bottom });
    }
    (rows, max)
}

fn free_slot(lanes: &mut Vec<Option<&str>>) -> usize {
    match lanes.iter().position(|l| l.is_none()) {
        Some(i) => i,
        None => {
            lanes.push(None);
            lanes.len() - 1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(hash: &str, parents: &[&str]) -> Commit {
        Commit {
            hash: hash.into(),
            parents: parents.iter().map(|p| p.to_string()).collect(),
            author: String::new(),
            date: String::new(),
            refs: vec![],
            subject: String::new(),
            stash: None,
        }
    }

    #[test]
    fn merge_keeps_mainline_left() {
        // M merges side branch (S2, S1) into main (A2, A1); both fork from B.
        let commits = [
            c("M", &["A2", "S2"]),
            c("S2", &["S1"]),
            c("S1", &["B"]),
            c("A2", &["A1"]),
            c("A1", &["B"]),
            c("B", &[]),
        ];
        let (rows, lanes) = build(&commits);
        let cols: Vec<usize> = rows.iter().map(|r| r.col).collect();
        assert_eq!(cols, [0, 1, 1, 0, 0, 0]);
        assert_eq!(lanes, 2);
        assert!(rows[4].bottom.contains(&(1, 0)), "side lane bends back into main");
    }
}
