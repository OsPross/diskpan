//! The slice of the tree that the window draws.

use super::category;
use super::walk::{Kind, Node};
use serde::Serialize;
use std::path::PathBuf;

const MAX_ITEMS: usize = 150;
const MAX_NESTED: usize = 30;
const MAX_BIGGEST: usize = 100;

#[derive(Debug, Serialize)]
pub struct NodeView {
    path: Vec<usize>,
    /// Display names from the root down to this folder.
    crumbs: Vec<String>,
    size: u64,
    files: u64,
    items: Vec<Item>,
    /// Kinds of files inside, in a fixed order, without empty ones.
    categories: Vec<Category>,
}

#[derive(Debug, Serialize)]
struct Category {
    name: &'static str,
    size: u64,
}

#[derive(Debug, Serialize)]
pub struct Item {
    /// Position in the parent; `None` for the combined remainder.
    index: Option<usize>,
    name: String,
    kind: &'static str,
    category: &'static str,
    size: u64,
    files: u64,
    children: Vec<Item>,
}

impl NodeView {
    pub fn new(node: &Node, full: PathBuf, path: Vec<usize>) -> Self {
        let mut crumbs: Vec<String> = full
            .ancestors()
            .take(path.len())
            .map(|p| p.file_name().unwrap_or_default().to_string_lossy().into())
            .collect();
        let root = full.ancestors().nth(path.len()).unwrap_or(&full);
        crumbs.push(root.to_string_lossy().into());
        crumbs.reverse();
        Self {
            path,
            crumbs,
            size: node.size,
            files: node.files,
            items: items(node, MAX_ITEMS, true),
            categories: category::NAMES
                .into_iter()
                .zip(category::sizes(node))
                .filter(|(_, size)| *size > 0)
                .map(|(name, size)| Category { name, size })
                .collect(),
        }
    }
}

fn items(node: &Node, limit: usize, nested: bool) -> Vec<Item> {
    // Children are sorted, so empty ones are all at the end.
    let used = node.children.partition_point(|c| c.size > 0);
    let shown = used.min(limit);
    let mut list: Vec<Item> = node.children[..shown]
        .iter()
        .enumerate()
        .map(|(index, child)| Item {
            index: Some(index),
            name: child.name.to_string_lossy().into_owned(),
            kind: match child.kind {
                Kind::Dir => "dir",
                Kind::File => "file",
                Kind::SmallFiles => "small",
            },
            category: category::main(&category::sizes(child)),
            size: child.size,
            files: child.files,
            children: if nested {
                items(child, MAX_NESTED, false)
            } else {
                Vec::new()
            },
        })
        .collect();
    let rest = &node.children[shown..used];
    if !rest.is_empty() {
        list.push(Item {
            index: None,
            name: String::new(),
            kind: "rest",
            category: "other",
            size: rest.iter().map(|c| c.size).sum(),
            files: rest.iter().map(|c| c.files).sum(),
            children: Vec::new(),
        });
    }
    list
}

#[derive(Debug, Serialize)]
pub struct BigFile {
    /// Positions from the root of the scan.
    path: Vec<usize>,
    name: String,
    /// Folder, relative to where the search started.
    folder: String,
    category: &'static str,
    size: u64,
}

/// The largest single files at any depth, largest first.
pub fn biggest(node: &Node, path: &[usize]) -> Vec<BigFile> {
    fn visit<'a>(
        node: &'a Node,
        path: &mut Vec<usize>,
        names: &mut Vec<&'a std::ffi::OsStr>,
        found: &mut Vec<BigFile>,
    ) {
        for (index, child) in node.children.iter().enumerate() {
            // Children are sorted, so nothing further on can be larger.
            if found.len() == MAX_BIGGEST && child.size <= found[MAX_BIGGEST - 1].size {
                break;
            }
            path.push(index);
            match child.kind {
                Kind::Dir => {
                    names.push(&child.name);
                    visit(child, path, names, found);
                    names.pop();
                }
                Kind::File => {
                    let at = found.partition_point(|f| f.size >= child.size);
                    let folder: PathBuf = names.iter().collect();
                    found.insert(
                        at,
                        BigFile {
                            path: path.clone(),
                            name: child.name.to_string_lossy().into(),
                            folder: folder.to_string_lossy().into(),
                            category: category::main(&category::sizes(child)),
                            size: child.size,
                        },
                    );
                    found.truncate(MAX_BIGGEST);
                }
                Kind::SmallFiles => {}
            }
            path.pop();
        }
    }
    let mut found = Vec::new();
    visit(node, &mut path.to_vec(), &mut Vec::new(), &mut found);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str, children: Vec<Node>) -> Node {
        Node {
            name: std::ffi::OsString::from(name).into(),
            kind: Kind::Dir,
            size: children.iter().map(|c| c.size).sum(),
            files: children.iter().map(|c| c.files).sum(),
            children: children.into(),
        }
    }

    fn file(size: u64) -> Node {
        Node {
            size,
            files: 1,
            kind: Kind::File,
            ..dir("f", vec![])
        }
    }

    #[test]
    fn remainder_keeps_the_total() {
        let mut files: Vec<Node> = (1..=400).rev().map(file).collect();
        files.push(file(0));
        let node = dir("many", files);
        let root = PathBuf::from("root");
        let view = NodeView::new(&node, root.join("a").join("many"), vec![0, 3]);

        assert_eq!(view.crumbs, ["root", "a", "many"]);
        assert_eq!(view.items.len(), MAX_ITEMS + 1);
        assert_eq!(view.items.iter().map(|i| i.size).sum::<u64>(), node.size);
        assert_eq!(view.items.last().unwrap().index, None);
    }

    #[test]
    fn finds_the_biggest_files_at_any_depth() {
        let deep = dir("a", vec![dir("b", vec![file(50), file(5)]), file(20)]);
        let mut children = vec![deep, file(30)];
        children.extend((0..200).map(|_| file(1)));
        let found = biggest(&dir("root", children), &[4]);
        assert_eq!(found.len(), MAX_BIGGEST);
        let top: Vec<_> = found[..4].iter().map(|f| f.size).collect();
        assert_eq!(top, [50, 30, 20, 5]);
        assert_eq!(found[0].path, [4, 0, 0, 0]);
        assert_eq!(
            PathBuf::from(&found[0].folder),
            PathBuf::from("a").join("b")
        );
    }
}
