//! Sorts files into a few kinds by their extension, for the colours of the map.

use super::walk::{Kind, Node};
use std::ffi::OsStr;
use std::path::Path;

pub const NAMES: [&str; 7] = [
    "video", "image", "audio", "archive", "app", "document", "other",
];
const OTHER: usize = NAMES.len() - 1;

/// Bytes of each kind, in the order of `NAMES`.
pub type Sizes = [u64; NAMES.len()];

fn of_file(name: &OsStr) -> usize {
    let extension = Path::new(name)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase());
    match extension.as_deref().unwrap_or_default() {
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" | "m4v" | "mpg" | "mpeg" | "flv" => 0,
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "heic" | "bmp" | "tif" | "tiff" | "psd"
        | "raw" | "cr2" | "cr3" | "nef" | "arw" | "dng" | "svg" | "kra" | "blend" => 1,
        "mp3" | "flac" | "wav" | "ogg" | "opus" | "m4a" | "aac" | "wma" | "aiff" => 2,
        "zip" | "rar" | "7z" | "gz" | "tar" | "xz" | "bz2" | "zst" | "tgz" | "iso" | "img"
        | "cab" | "vhd" | "vhdx" | "jar" => 3,
        "exe" | "dll" | "rpf" | "archive" | "msi" | "msix" | "appx" | "so" | "node" | "lib"
        | "rlib" | "pdb" | "apk" | "aab" | "pak" | "ucas" | "utoc" | "vpk" | "wad" | "bundle"
        | "assets" | "bsa" | "ba2" | "forge" => 4,
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "txt"
        | "csv" | "epub" | "rtf" => 5,
        _ => OTHER,
    }
}

pub fn sizes(node: &Node) -> Sizes {
    fn add(node: &Node, sizes: &mut Sizes) {
        match node.kind {
            Kind::Dir => node.children.iter().for_each(|c| add(c, sizes)),
            Kind::File => sizes[of_file(&node.name)] += node.size,
            Kind::SmallFiles => sizes[OTHER] += node.size,
        }
    }
    let mut sizes = Sizes::default();
    add(node, &mut sizes);
    sizes
}

/// The kind that takes the most space. "Other" only when nothing known comes close.
pub fn main(sizes: &Sizes) -> &'static str {
    let known = (0..OTHER).max_by_key(|&i| sizes[i]).unwrap_or(OTHER);
    let total: u64 = sizes.iter().sum();
    // A third is enough: small files are never sorted, so "other" is always overstated.
    if total > 0 && sizes[known] >= total / 3 {
        NAMES[known]
    } else {
        NAMES[OTHER]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_by_extension_and_picks_the_main_kind() {
        assert_eq!(NAMES[of_file(OsStr::new("Trip.MP4"))], "video");
        assert_eq!(NAMES[of_file(OsStr::new("pagefile"))], "other");
        assert_eq!(main(&[0, 40, 0, 0, 0, 0, 60]), "image");
        assert_eq!(main(&[0, 10, 0, 0, 0, 0, 90]), "other");
        assert_eq!(main(&Sizes::default()), "other");
    }
}
