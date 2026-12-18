//! Port of `PHPStan\PhpDocParser\Printer\Differ` and `DiffElem`: the Myers
//! diff the format-preserving printer runs over node lists.
//!
//! Ported rather than taken from a diff crate (`similar`, `diffs`): the
//! printer depends on which of several shortest edit scripts upstream's
//! variant picks, and those crates use other variants (the linear-space
//! middle snake) that can pick another.
//!
//! Upstream: phpstan/phpdoc-parser src/Printer/Differ.php src/Printer/DiffElem.php

/// `DiffElem::TYPE_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffType {
    /// `TYPE_KEEP` (0)
    Keep = 0,
    /// `TYPE_REMOVE` (1)
    Remove = 1,
    /// `TYPE_ADD` (2)
    Add = 2,
    /// `TYPE_REPLACE` (3)
    Replace = 3,
}

/// `DiffElem`: one edit.
#[derive(Debug, PartialEq, Eq)]
pub struct DiffElem<'a, T> {
    /// `type`
    pub r#type: DiffType,
    /// `old`: `None` for an add.
    pub old: Option<&'a T>,
    /// `new`: `None` for a remove.
    pub new: Option<&'a T>,
}

impl<T> Clone for DiffElem<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for DiffElem<'_, T> {}

/// `Differ`: a diff over an equality relation.
#[derive(Debug, Clone)]
pub struct Differ<F> {
    is_equal: F,
}

/// One round of the search: the furthest `x` on each diagonal `k`, stored
/// at `k + offset`.
type Round = Vec<isize>;

impl<F> Differ<F> {
    /// `new Differ($isEqual)`.
    pub const fn new(is_equal: F) -> Self {
        Self { is_equal }
    }

    /// `diff($old, $new)`: the edit script from `old` to `new`.
    pub fn diff<'a, T>(&self, old: &'a [T], new: &'a [T]) -> Vec<DiffElem<'a, T>>
    where
        F: Fn(&T, &T) -> bool,
    {
        let (trace, x, y, offset) = self.calculate_trace(old, new);
        extract_diff(&trace, x, y, offset, old, new)
    }

    /// `diffWithReplacements($old, $new)`: the edit script, with removes
    /// followed by as many adds coalesced into replaces.
    pub fn diff_with_replacements<'a, T>(&self, old: &'a [T], new: &'a [T]) -> Vec<DiffElem<'a, T>>
    where
        F: Fn(&T, &T) -> bool,
    {
        coalesce_replacements(&self.diff(old, new))
    }

    #[expect(clippy::many_single_char_names, reason = "upstream's names")]
    fn calculate_trace<T>(&self, old: &[T], new: &[T]) -> (Vec<Round>, isize, isize, isize)
    where
        F: Fn(&T, &T) -> bool,
    {
        let n = to_isize(old.len());
        let m = to_isize(new.len());
        let max = n + m;
        let offset = max + 1;
        let mut v: Round = vec![0; usize::try_from(2 * offset + 1).unwrap_or(0)];
        let mut trace = Vec::new();
        for d in 0..=max {
            trace.push(v.clone());
            let mut k = -d;
            while k <= d {
                let mut x = if k == -d || (k != d && at(&v, k - 1, offset) < at(&v, k + 1, offset))
                {
                    at(&v, k + 1, offset)
                } else {
                    at(&v, k - 1, offset) + 1
                };
                let mut y = x - k;
                while x < n && y < m && (self.is_equal)(&old[to_usize(x)], &new[to_usize(y)]) {
                    x += 1;
                    y += 1;
                }
                set(&mut v, k, offset, x);
                if x >= n && y >= m {
                    return (trace, x, y, offset);
                }
                k += 2;
            }
        }
        // Upstream throws "Should not happen": d = n + m always ends the
        // search.
        (trace, n, m, offset)
    }
}

fn extract_diff<'a, T>(
    trace: &[Round],
    mut x: isize,
    mut y: isize,
    offset: isize,
    old: &'a [T],
    new: &'a [T],
) -> Vec<DiffElem<'a, T>> {
    let mut result = Vec::new();
    for (d, v) in trace.iter().enumerate().rev() {
        let d = to_isize(d);
        let k = x - y;
        let prev_k = if k == -d || (k != d && at(v, k - 1, offset) < at(v, k + 1, offset)) {
            k + 1
        } else {
            k - 1
        };
        let prev_x = at(v, prev_k, offset);
        let prev_y = prev_x - prev_k;
        while x > prev_x && y > prev_y {
            result.push(DiffElem {
                r#type: DiffType::Keep,
                old: old.get(to_usize(x - 1)),
                new: new.get(to_usize(y - 1)),
            });
            x -= 1;
            y -= 1;
        }
        if d == 0 {
            break;
        }
        while x > prev_x {
            result.push(DiffElem {
                r#type: DiffType::Remove,
                old: old.get(to_usize(x - 1)),
                new: None,
            });
            x -= 1;
        }
        while y > prev_y {
            result.push(DiffElem {
                r#type: DiffType::Add,
                old: None,
                new: new.get(to_usize(y - 1)),
            });
            y -= 1;
        }
    }
    result.reverse();
    result
}

fn coalesce_replacements<'a, T>(diff: &[DiffElem<'a, T>]) -> Vec<DiffElem<'a, T>> {
    let mut new_diff = Vec::new();
    let c = diff.len();
    let mut i = 0;
    while i < c {
        if diff[i].r#type != DiffType::Remove {
            new_diff.push(diff[i]);
            i += 1;
            continue;
        }
        let mut j = i;
        while j < c && diff[j].r#type == DiffType::Remove {
            j += 1;
        }
        let mut k = j;
        while k < c && diff[k].r#type == DiffType::Add {
            k += 1;
        }
        if j - i == k - j {
            for n in 0..j - i {
                new_diff.push(DiffElem {
                    r#type: DiffType::Replace,
                    old: diff[i + n].old,
                    new: diff[j + n].new,
                });
            }
        } else {
            new_diff.extend_from_slice(&diff[i..k]);
        }
        i = k;
    }
    new_diff
}

fn at(v: &[isize], k: isize, offset: isize) -> isize {
    v.get(to_usize(k + offset)).copied().unwrap_or(0)
}

fn set(v: &mut [isize], k: isize, offset: isize, x: isize) {
    if let Some(slot) = v.get_mut(to_usize(k + offset)) {
        *slot = x;
    }
}

fn to_isize(n: usize) -> isize {
    isize::try_from(n).unwrap_or(isize::MAX)
}

fn to_usize(n: isize) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}
