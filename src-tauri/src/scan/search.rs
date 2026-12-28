//! Finds files and folders of a scan by name, extension and size.

use super::category;
use super::walk::{Kind, Node};
use serde::Serialize;
use std::path::PathBuf;

const MAX_SHOWN: usize = 200;

/// "trip .mp4 >1GB": every word must be in the name, any one of the extensions must match.
#[derive(Debug, Default, PartialEq)]
struct Query {
    words: Vec<String>,
    extensions: Vec<String>,
    min: u64,
    max: Option<u64>,
}

impl Query {
    fn parse(text: &str) -> Self {
        let mut query = Self::default();
        for part in text.to_lowercase().split_whitespace() {
            if let Some(size) = part.strip_prefix('>').and_then(bytes) {
                query.min = size;
            } else if let Some(size) = part.strip_prefix('<').and_then(bytes) {
                query.max = Some(size);
            } else if part.starts_with('.') && part.len() > 1 {
                query.extensions.push(part.into());
            } else {
                query.words.push(part.into());
            }
        }
        query
    }

    fn matches(&self, node: &Node) -> bool {
        if node.size < self.min || self.max.is_some_and(|max| node.size > max) {
            return false;
        }
        let name = node.name.to_string_lossy().to_lowercase();
        // ".git" or ".cache" is the whole name of a folder; ".mp4" the end of a file's name.
        let ends = |e: &String| match node.kind {
            Kind::Dir => name == *e,
            _ => name.ends_with(e.as_str()),
        };
        (self.extensions.is_empty() || self.extensions.iter().any(ends))
            && self.words.iter().all(|w| name.contains(w.as_str()))
    }
}

fn bytes(text: &str) -> Option<u64> {
    let digits = text.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let unit = match text[digits.len()..].trim_end_matches('b') {
        "k" => 1 << 10,
        "" | "m" => 1 << 20,
        "g" => 1 << 30,
        "t" => 1u64 << 40,
        _ => return None,
    };
    let number: f64 = digits.replace(',', ".").parse().ok()?;
    (number >= 0.0).then_some((number * unit as f64) as u64)
}

#[derive(Debug, Serialize)]
pub struct Hit {
    /// Positions from the root of the scan.
    path: Vec<usize>,
    name: String,
    /// Folder, relative to the root of the scan.
    folder: String,
    kind: &'static str,
    category: &'static str,
    size: u64,
}

#[derive(Debug, Serialize)]
pub struct Hits {
    count: usize,
    /// Largest first; only the first ones when there are many.
    shown: Vec<Hit>,
}

pub fn search(root: &Node, text: &str) -> Hits {
    let query = Query::parse(text);
    let mut found: Vec<(&Node, Vec<usize>)> = Vec::new();
    let mut count = 0;
    if query != Query::default() {
        visit(root, &query, &mut Vec::new(), &mut count, &mut found);
    }
    let shown = found
        .into_iter()
        .map(|(node, path)| Hit {
            name: node.name.to_string_lossy().into(),
            folder: folder(root, &path),
            kind: if node.kind == Kind::Dir {
                "dir"
            } else {
                "file"
            },
            category: category::main(&category::sizes(node)),
            size: node.size,
            path,
        })
        .collect();
    Hits { count, shown }
}

fn visit<'a>(
    node: &'a Node,
    query: &Query,
    path: &mut Vec<usize>,
    count: &mut usize,
    found: &mut Vec<(&'a Node, Vec<usize>)>,
) {
    for (index, child) in node.children.iter().enumerate() {
        // Children are sorted and nothing inside a folder is larger than the folder.
        if child.size < query.min {
            break;
        }
        if child.kind == Kind::SmallFiles {
            continue;
        }
        path.push(index);
        if query.matches(child) {
            *count += 1;
            let at = found.partition_point(|(n, _)| n.size >= child.size);
            if at < MAX_SHOWN {
                found.insert(at, (child, path.clone()));
                found.truncate(MAX_SHOWN);
            }
        }
        visit(child, query, path, count, found);
        path.pop();
    }
}

fn folder(root: &Node, path: &[usize]) -> String {
    let mut node = root;
    let mut full = PathBuf::new();
    for &index in &path[..path.len() - 1] {
        node = &node.children[index];
        full.push(&*node.name);
    }
    full.to_string_lossy().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(name: &str, kind: Kind, size: u64, children: Vec<Node>) -> Node {
        Node {
            name: std::ffi::OsString::from(name).into_boxed_os_str(),
            kind,
            size,
            files: 1,
            children: children.into(),
        }
    }

    #[test]
    fn reads_words_extensions_and_sizes() {
        let query = Query::parse("Trip .MP4 .mkv >1,5GB <10g");
        assert_eq!(query.words, ["trip"]);
        assert_eq!(query.extensions, [".mp4", ".mkv"]);
        assert_eq!(query.min, 3 << 29);
        assert_eq!(query.max, Some(10 << 30));
        assert_eq!(Query::parse(">100").min, 100 << 20);
        // Not a size, so it stays a word.
        assert_eq!(Query::parse(">x").words, [">x"]);
        assert_eq!(Query::parse(">ż").words, [">ż"]);
    }

    #[test]
    fn finds_at_any_depth_largest_first() {
        const MB: u64 = 1 << 20;
        let videos = vec![
            node("trip.mp4", Kind::File, 30 * MB, vec![]),
            node("Trip notes.mp4.txt", Kind::File, 10 * MB, vec![]),
        ];
        let root = node(
            "root",
            Kind::Dir,
            100 * MB,
            vec![
                node("Trips", Kind::Dir, 50 * MB, videos),
                node("old trip.MP4", Kind::File, 40 * MB, vec![]),
                node("", Kind::SmallFiles, 10 * MB, vec![]),
            ],
        );
        let names = |text: &str| -> Vec<String> {
            search(&root, text)
                .shown
                .into_iter()
                .map(|h| h.name)
                .collect()
        };
        assert_eq!(names(".mp4"), ["old trip.MP4", "trip.mp4"]);
        assert_eq!(names("trip >35mb"), ["Trips", "old trip.MP4"]);
        assert_eq!(names("trip <20mb"), ["Trip notes.mp4.txt"]);
        assert!(names("  ").is_empty());
        let hit = &search(&root, "notes").shown[0];
        assert_eq!((&hit.path[..], &*hit.folder), (&[0, 1][..], "Trips"));
    }
}
