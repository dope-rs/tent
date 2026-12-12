pub(super) trait IndentNode: Sized {
    type Output;

    fn level(&self) -> usize;
    fn try_adopt(&mut self, children: Vec<Self::Output>) -> Result<(), String>;
    fn try_finish(siblings: Vec<Self>) -> Result<Vec<Self::Output>, String>;
}

pub(super) fn try_build<N: IndentNode>(nodes: Vec<N>) -> Result<Vec<N::Output>, String> {
    let mut stack: Vec<N> = Vec::new();
    let mut roots = Vec::new();
    for node in nodes {
        let level = node.level();
        while let Some(leaf) = stack.pop_if(|top| level < top.level()) {
            try_collapse(leaf, &mut stack, &mut roots)?;
        }
        stack.push(node);
    }
    while let Some(leaf) = stack.pop() {
        try_collapse(leaf, &mut stack, &mut roots)?;
    }
    Ok(roots)
}

fn try_collapse<N: IndentNode>(
    leaf: N,
    stack: &mut Vec<N>,
    roots: &mut Vec<N::Output>,
) -> Result<(), String> {
    let level = leaf.level();
    let mut siblings = vec![leaf];
    while let Some(node) = stack.pop_if(|node| node.level() == level) {
        siblings.push(node);
    }
    let siblings = N::try_finish(siblings)?;
    match stack.last_mut() {
        Some(parent) => parent.try_adopt(siblings)?,
        None => roots.extend(siblings),
    }
    Ok(())
}
