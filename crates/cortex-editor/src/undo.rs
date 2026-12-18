use crate::Buffer;

/// One reversible change. `start` is a character offset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub start: usize,
    pub removed: String,
    pub inserted: String,
}

impl Edit {
    pub fn insert(start: usize, inserted: impl Into<String>) -> Self {
        Self {
            start,
            removed: String::new(),
            inserted: inserted.into(),
        }
    }

    pub fn delete(start: usize, removed: impl Into<String>) -> Self {
        Self {
            start,
            removed: removed.into(),
            inserted: String::new(),
        }
    }

    fn apply(&self, buffer: &mut Buffer) {
        buffer.replace(
            self.start,
            self.start + self.removed.chars().count(),
            &self.inserted,
        );
    }

    fn invert(&self, buffer: &mut Buffer) {
        buffer.replace(
            self.start,
            self.start + self.inserted.chars().count(),
            &self.removed,
        );
    }

    fn is_typing_run(&self) -> bool {
        self.removed.is_empty() && !self.inserted.is_empty() && !self.inserted.contains('\n')
    }
}

#[derive(Clone, Debug)]
struct Node {
    edit: Edit,
    parent: Option<usize>,
    children: Vec<usize>,
}

/// Branching undo history. Undo moves to the parent; a new edit after undo
/// becomes a new child, so the old redo branch stays available.
#[derive(Clone, Debug)]
pub struct UndoTree {
    nodes: Vec<Node>,
    current: usize,
    limit: usize,
}

impl Default for UndoTree {
    fn default() -> Self {
        Self::new(10_000)
    }
}

impl UndoTree {
    pub fn new(limit: usize) -> Self {
        Self {
            nodes: vec![Node {
                edit: Edit::insert(0, ""),
                parent: None,
                children: Vec::new(),
            }],
            current: 0,
            limit: limit.max(1),
        }
    }

    pub fn record(&mut self, edit: Edit) {
        if edit.removed.is_empty() && edit.inserted.is_empty() {
            return;
        }
        if let Some(last) = self.nodes.get_mut(self.current) {
            let end = last.edit.start + last.edit.inserted.chars().count();
            if last.edit.is_typing_run()
                && edit.is_typing_run()
                && edit.start == end
                && !edit.inserted.contains('\n')
            {
                last.edit.inserted.push_str(&edit.inserted);
                return;
            }
        }
        let node = Node {
            edit,
            parent: Some(self.current),
            children: Vec::new(),
        };
        self.nodes.push(node);
        let id = self.nodes.len() - 1;
        self.nodes[self.current].children.push(id);
        self.current = id;
        self.trim();
    }

    pub fn undo(&mut self, buffer: &mut Buffer) -> Option<Edit> {
        if self.current == 0 {
            return None;
        }
        let node = self.nodes[self.current].clone();
        node.edit.invert(buffer);
        self.current = node.parent?;
        Some(node.edit)
    }

    pub fn redo(&mut self, buffer: &mut Buffer) -> Option<Edit> {
        let child = *self.nodes[self.current].children.last()?;
        let node = self.nodes[child].clone();
        node.edit.apply(buffer);
        self.current = child;
        Some(node.edit)
    }

    pub fn can_undo(&self) -> bool {
        self.current != 0
    }

    pub fn can_redo(&self) -> bool {
        !self.nodes[self.current].children.is_empty()
    }

    pub fn depth(&self) -> usize {
        self.current
    }

    fn trim(&mut self) {
        if self.nodes.len() <= self.limit {
            return;
        }
        // Drop the oldest unreachable branch rather than the whole history.
        let drop = self.nodes.len() - self.limit;
        let mut removed = 0;
        while removed < drop && self.nodes.len() > 1 {
            if self.current == 0 {
                break;
            }
            let parent = self.nodes[0].children.first().copied();
            let Some(first) = parent else { break };
            self.nodes[0].children.remove(0);
            self.drop_subtree(first);
            removed += 1;
        }
    }

    fn drop_subtree(&mut self, root: usize) {
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            stack.extend(self.nodes[id].children.iter().copied());
            self.nodes[id].children.clear();
            self.nodes[id].parent = None;
            // Mark by making the edit empty; indices stay stable.
            self.nodes[id].edit = Edit::insert(0, "");
        }
    }
}
