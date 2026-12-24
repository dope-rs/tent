use crate::token;

/// takes what stands deeper than itself
pub(super) trait Nest: Sized {
    fn adopt(&mut self, children: Vec<Self>) -> Result<(), String>;
}

/// the lines of a template as they stand under each other: column, first line, what stands there
pub(super) struct Tree<N>(Vec<(usize, usize, Vec<N>)>);

impl<N: Nest> Tree<N> {
    pub(super) fn new() -> Self {
        Self(Vec::new())
    }

    pub(super) fn push(&mut self, line: &token::Line<'_>, node: N) -> Result<(), String> {
        let level = line.level;
        let initial = self.0.len();
        while let Some((depth, _, siblings)) = self.0.last_mut() {
            use std::cmp::Ordering;
            match level.cmp(depth) {
                Ordering::Equal => {
                    siblings.push(node);
                    return Ok(());
                }
                Ordering::Greater => break,
                Ordering::Less => {
                    self.collapse()?;
                }
            }
        }
        if self.0.len() != initial {
            return Err(format!(
                "line {}: expected an earlier indentation level, got column {level}",
                line.num
            ));
        }
        self.0.push((level, line.num, vec![node]));
        Ok(())
    }

    fn collapse(&mut self) -> Result<Vec<N>, String> {
        let Some((_, line, siblings)) = self.0.pop() else {
            return Ok(Vec::new());
        };
        if let Some((_, _, parents)) = self.0.last_mut()
            && let Some(parent) = parents.last_mut()
        {
            parent
                .adopt(siblings)
                .map_err(|error| format!("line {line}: {error}"))?;
            return Ok(Vec::new());
        }
        Ok(siblings)
    }

    pub(super) fn finish(mut self) -> Result<Vec<N>, String> {
        while self.0.len() > 1 {
            self.collapse()?;
        }
        self.collapse()
    }
}
