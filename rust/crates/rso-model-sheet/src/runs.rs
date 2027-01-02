//! Runs of repeated columns, rows and cells, with ODF's grouping elements around them.
//!
//! ODF writes a thousand identical rows as one `table:table-row` with
//! `table:number-rows-repeated="1000"`, and may wrap rows in `table:table-row-group` or
//! `table:table-header-rows`. The sheet keeps them that way, as a tree of [`Item`]s, and these
//! functions address one position inside it, splitting a run only where a change needs one.

/// Something repeated: a column, a row or a cell.
pub trait Run: Clone {
    fn repeat(&self) -> u32;
    fn set_repeat(&mut self, n: u32);
    /// Whether two runs side by side could be written as one.
    fn same_as(&self, other: &Self) -> bool;
}

/// A run, or a grouping element around more of them.
#[derive(Clone, Debug, PartialEq)]
pub enum Item<R> {
    Run(R),
    Group(Group<R>),
}

/// `table:table-row-group`, `table:table-header-rows`, `table:table-rows` and their column
/// counterparts.
#[derive(Clone, Debug, PartialEq)]
pub struct Group<R> {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub items: Vec<Item<R>>,
}

/// How many positions the items cover.
pub fn total<R: Run>(items: &[Item<R>]) -> u64 {
    items
        .iter()
        .map(|i| match i {
            Item::Run(r) => r.repeat() as u64,
            Item::Group(g) => total(&g.items),
        })
        .sum()
}

/// The run covering position `at`.
pub fn get<R: Run>(items: &[Item<R>], mut at: u64) -> Option<&R> {
    for i in items {
        match i {
            Item::Run(r) => {
                if at < r.repeat() as u64 {
                    return Some(r);
                }
                at -= r.repeat() as u64;
            }
            Item::Group(g) => {
                let n = total(&g.items);
                if at < n {
                    return get(&g.items, at);
                }
                at -= n;
            }
        }
    }
    None
}

/// Every run with the position it starts at, in order.
pub fn flatten<R: Run>(items: &[Item<R>]) -> Vec<(u64, &R)> {
    fn walk<'a, R: Run>(items: &'a [Item<R>], pos: &mut u64, out: &mut Vec<(u64, &'a R)>) {
        for i in items {
            match i {
                Item::Run(r) => {
                    out.push((*pos, r));
                    *pos += r.repeat() as u64;
                }
                Item::Group(g) => walk(&g.items, pos, out),
            }
        }
    }
    let mut out = Vec::new();
    walk(items, &mut 0, &mut out);
    out
}

/// Splits runs so that a run starts at `at` (if `at` is inside the items). Returns whether a
/// run now starts there.
pub fn split_at<R: Run>(items: &mut Vec<Item<R>>, at: u64) -> bool {
    let mut pos = 0u64;
    let mut idx = 0;
    while idx < items.len() {
        match &mut items[idx] {
            Item::Run(r) => {
                let n = r.repeat() as u64;
                if at == pos {
                    return true;
                }
                if at < pos + n {
                    let first = (at - pos) as u32;
                    let mut second = r.clone();
                    second.set_repeat(r.repeat() - first);
                    r.set_repeat(first);
                    items.insert(idx + 1, Item::Run(second));
                    return true;
                }
                pos += n;
            }
            Item::Group(g) => {
                let n = total(&g.items);
                if at == pos {
                    return true;
                }
                if at < pos + n {
                    return split_at(&mut g.items, at - pos);
                }
                pos += n;
            }
        }
        idx += 1;
    }
    at == pos
}

/// The run at `at`, split off so it covers that position alone. Positions past the end are
/// filled with copies of `filler` first.
pub fn single_mut<'a, R: Run>(items: &'a mut Vec<Item<R>>, at: u64, filler: &R) -> &'a mut R {
    let end = total(items);
    if at >= end {
        let mut f = filler.clone();
        f.set_repeat((at - end + 1) as u32);
        items.push(Item::Run(f));
    }
    split_at(items, at);
    split_at(items, at + 1);
    find_mut(items, at).expect("split above")
}

fn find_mut<R: Run>(items: &mut [Item<R>], mut at: u64) -> Option<&mut R> {
    for i in items {
        match i {
            Item::Run(r) => {
                if at < r.repeat() as u64 {
                    return Some(r);
                }
                at -= r.repeat() as u64;
            }
            Item::Group(g) => {
                let n = total(&g.items);
                if at < n {
                    return find_mut(&mut g.items, at);
                }
                at -= n;
            }
        }
    }
    None
}

/// Every run from `from` (inclusive) to `to` (exclusive), split at both ends so each lies inside
/// the span. Positions past the end are filled with `filler` first.
pub fn span_mut<'a, R: Run>(items: &'a mut Vec<Item<R>>, from: u64, to: u64, filler: &R) -> Vec<&'a mut R> {
    if to <= from {
        return Vec::new();
    }
    let end = total(items);
    if to > end {
        let mut f = filler.clone();
        f.set_repeat((to - end) as u32);
        items.push(Item::Run(f));
    }
    split_at(items, from);
    split_at(items, to);
    let mut out = Vec::new();
    fn walk<'a, R: Run>(
        items: &'a mut [Item<R>],
        pos: &mut u64,
        from: u64,
        to: u64,
        out: &mut Vec<&'a mut R>,
    ) {
        for i in items {
            match i {
                Item::Run(r) => {
                    let n = r.repeat() as u64;
                    if *pos >= from && *pos + n <= to {
                        out.push(r);
                    }
                    *pos += n;
                }
                Item::Group(g) => walk(&mut g.items, pos, from, to, out),
            }
        }
    }
    walk(items, &mut 0, from, to, &mut out);
    out
}

/// Inserts `run` at position `at`, inside whatever group holds that position (or at the end).
pub fn insert<R: Run>(items: &mut Vec<Item<R>>, at: u64, run: R) {
    if run.repeat() == 0 {
        return;
    }
    let end = total(items);
    if at >= end {
        items.push(Item::Run(run));
        return;
    }
    split_at(items, at);
    fn put<R: Run>(items: &mut Vec<Item<R>>, at: u64, run: R) -> Option<R> {
        let mut pos = 0u64;
        for idx in 0..items.len() {
            if pos == at {
                if let Item::Group(g) = &mut items[idx] {
                    // A position at a group's start goes into the group, as AOO inserts rows
                    // into the group of the row they are inserted before.
                    return put(&mut g.items, 0, run);
                }
                items.insert(idx, Item::Run(run));
                return None;
            }
            let n = match &items[idx] {
                Item::Run(r) => r.repeat() as u64,
                Item::Group(g) => total(&g.items),
            };
            if at < pos + n
                && let Item::Group(g) = &mut items[idx]
            {
                return put(&mut g.items, at - pos, run);
            }
            pos += n;
        }
        Some(run)
    }
    if let Some(run) = put(items, at, run) {
        items.push(Item::Run(run));
    }
}

/// Removes positions `from..to`, dropping runs and groups that end up empty.
pub fn remove<R: Run>(items: &mut Vec<Item<R>>, from: u64, to: u64) {
    if to <= from {
        return;
    }
    split_at(items, from);
    split_at(items, to);
    fn cut<R: Run>(items: &mut Vec<Item<R>>, pos: &mut u64, from: u64, to: u64) {
        let mut idx = 0;
        while idx < items.len() {
            let remove = match &mut items[idx] {
                Item::Run(r) => {
                    let n = r.repeat() as u64;
                    let gone = *pos >= from && *pos + n <= to;
                    *pos += n;
                    gone
                }
                Item::Group(g) => {
                    cut(&mut g.items, pos, from, to);
                    g.items.is_empty()
                }
            };
            if remove {
                items.remove(idx);
            } else {
                idx += 1;
            }
        }
    }
    cut(items, &mut 0, from, to);
}

/// Drops positions past `max`.
pub fn truncate<R: Run>(items: &mut Vec<Item<R>>, max: u64) {
    let end = total(items);
    if end > max {
        remove(items, max, end);
    }
}

/// Joins neighbouring runs that are the same into one, inside each group.
pub fn merge_neighbours<R: Run>(items: &mut Vec<Item<R>>) {
    let mut idx = 0;
    while idx < items.len() {
        if let Item::Group(g) = &mut items[idx] {
            merge_neighbours(&mut g.items);
        }
        if idx > 0 {
            let (a, b) = items.split_at_mut(idx);
            if let (Item::Run(prev), Item::Run(cur)) = (&mut a[idx - 1], &b[0])
                && prev.same_as(cur)
            {
                let n = prev.repeat().saturating_add(cur.repeat());
                prev.set_repeat(n);
                items.remove(idx);
                continue;
            }
        }
        idx += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    struct R(char, u32);

    impl Run for R {
        fn repeat(&self) -> u32 {
            self.1
        }
        fn set_repeat(&mut self, n: u32) {
            self.1 = n;
        }
        fn same_as(&self, o: &Self) -> bool {
            self.0 == o.0
        }
    }

    fn show(items: &[Item<R>]) -> String {
        items
            .iter()
            .map(|i| match i {
                Item::Run(r) => format!("{}{}", r.0, r.1),
                Item::Group(g) => format!("[{}]", show(&g.items)),
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn sample() -> Vec<Item<R>> {
        vec![
            Item::Run(R('a', 3)),
            Item::Group(Group {
                name: "g".into(),
                attrs: vec![],
                items: vec![Item::Run(R('b', 2)), Item::Run(R('c', 4))],
            }),
            Item::Run(R('d', 10)),
        ]
    }

    #[test]
    fn lookup_and_split() {
        let mut v = sample();
        assert_eq!(total(&v), 19);
        assert_eq!(get(&v, 4).unwrap().0, 'b');
        assert_eq!(get(&v, 5).unwrap().0, 'c');
        single_mut(&mut v, 6, &R('z', 1)).0 = 'x';
        assert_eq!(show(&v), "a3 [b2 c1 x1 c2] d10");
        single_mut(&mut v, 20, &R('z', 1)).0 = 'y';
        assert_eq!(show(&v), "a3 [b2 c1 x1 c2] d10 z1 y1");
    }

    #[test]
    fn insert_and_remove() {
        let mut v = sample();
        insert(&mut v, 4, R('n', 2));
        assert_eq!(show(&v), "a3 [b1 n2 b1 c4] d10");
        remove(&mut v, 2, 9);
        assert_eq!(show(&v), "a2 [c2] d10");
        remove(&mut v, 2, 4);
        assert_eq!(show(&v), "a2 d10");
        truncate(&mut v, 5);
        assert_eq!(show(&v), "a2 d3");
        merge_neighbours(&mut v);
        assert_eq!(show(&v), "a2 d3");
    }
}
