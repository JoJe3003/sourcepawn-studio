use std::path::{Path, PathBuf};

use line_index::{TextRange, TextSize};
use paths::AbsPathBuf;

/// Result of computing an include path.
pub struct IncludePath {
    /// The path to use in the `#include` directive (e.g. `"sdktools"` or `"../mylib"`).
    pub path: String,
    /// Whether to use chevron syntax (`<path>`) or quote syntax (`"path"`).
    pub chevron: bool,
}

/// Compute the include path string for a target file.
///
/// Tries include directories first (chevron syntax), then falls back to
/// a path relative to the current file (quote syntax).
pub fn compute_include_path(
    target_file_path: &str,
    current_file_path: &str,
    include_directories: &[AbsPathBuf],
) -> Option<IncludePath> {
    // Normalize paths for comparison.
    let target = Path::new(target_file_path);
    let current = Path::new(current_file_path);

    // Try each configured include directory (produces chevron includes).
    // Check `dir/include/` before `dir/` so that targets under a nested
    // `include/` subdirectory get the shorter path (e.g. `<string>` instead
    // of `<include/string>`).
    for dir in include_directories {
        let dir_path: &Path = dir.as_ref();
        let dir_with_include = dir_path.join("include");
        if let Ok(rel) = target.strip_prefix(&dir_with_include) {
            let rel_str = rel.to_str()?;
            return Some(IncludePath {
                path: strip_inc_extension(rel_str),
                chevron: true,
            });
        }
        if let Ok(rel) = target.strip_prefix(dir_path) {
            let rel_str = rel.to_str()?;
            return Some(IncludePath {
                path: strip_inc_extension(rel_str),
                chevron: true,
            });
        }
    }

    // Fallback: if the target lives under an `include/` directory, use the
    // portion after that component with chevron syntax.  This matches the
    // SourcePawn convention where `include/` dirs are on the compiler search
    // path.
    for (i, component) in target.components().enumerate() {
        if component.as_os_str() == "include" {
            let after_include: PathBuf = target.components().skip(i + 1).collect();
            if let Some(rel_str) = after_include.to_str() {
                if !rel_str.is_empty() {
                    return Some(IncludePath {
                        path: strip_inc_extension(rel_str),
                        chevron: true,
                    });
                }
            }
        }
    }

    // Last resort: compute a path relative to the current file (quote includes).
    let current_dir = current.parent()?;
    if let Ok(rel) = target.strip_prefix(current_dir) {
        let rel_str = rel.to_str()?;
        return Some(IncludePath {
            path: strip_inc_extension(rel_str),
            chevron: false,
        });
    }

    // If we cannot express a relative path, use the filename as-is.
    let file_name = target.file_name()?.to_str()?;
    Some(IncludePath {
        path: strip_inc_extension(file_name),
        chevron: false,
    })
}

/// Find the position where a new `#include` directive should be inserted.
///
/// Returns a zero-width `TextRange` right after the last existing `#include`/`#tryinclude`
/// line. If no includes exist, returns position 0 (top of file).
pub fn find_include_insertion_point(source: &str) -> TextRange {
    let mut last_include_end: Option<usize> = None;

    for (offset, line) in line_offsets(source) {
        let trimmed = line.trim_start();
        if trimmed.starts_with("#include") || trimmed.starts_with("#tryinclude") {
            // End of this line (including the newline if present).
            last_include_end = Some(offset + line.len());
        }
    }

    match last_include_end {
        Some(end) => {
            let pos = TextSize::from(end as u32);
            TextRange::new(pos, pos)
        }
        None => TextRange::new(TextSize::from(0), TextSize::from(0)),
        }
}

/// Build the full `#include` directive text to insert.
pub fn build_include_text(include_path: &IncludePath, _at_top: bool) -> String {
    if include_path.chevron {
        format!("#include <{}>\n", include_path.path)
    } else {
        format!("#include \"{}\"\n", include_path.path)
    }
}

fn strip_inc_extension(path: &str) -> String {
    path.strip_suffix(".inc")
        .unwrap_or(path)
        .to_string()
}

/// Iterate over lines in `source`, yielding `(byte_offset, line_content)` pairs.
/// Line content includes trailing `\n` or `\r\n` if present.
fn line_offsets(source: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut offset = 0;
    source.split_inclusive('\n').map(move |line| {
        let start = offset;
        offset += line.len();
        (start, line)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strip_inc_extension() {
        assert_eq!(strip_inc_extension("sdktools.inc"), "sdktools");
        assert_eq!(strip_inc_extension("sdktools"), "sdktools");
        assert_eq!(strip_inc_extension("foo/bar.inc"), "foo/bar");
    }

    #[test]
    fn test_compute_include_path_chevron() {
        let dirs = vec![AbsPathBuf::try_from("/scripting/include").unwrap()];
        let result = compute_include_path(
            "/scripting/include/sdktools.inc",
            "/scripting/myplugin.sp",
            &dirs,
        )
        .unwrap();
        assert_eq!(result.path, "sdktools");
        assert!(result.chevron);
    }

    #[test]
    fn test_compute_include_path_chevron_from_root() {
        // includeDirectories points to the scripting root, includes live in scripting/include/.
        let dirs = vec![AbsPathBuf::try_from("/scripting").unwrap()];
        let result = compute_include_path(
            "/scripting/include/string.inc",
            "/scripting/myplugin.sp",
            &dirs,
        )
        .unwrap();
        assert_eq!(result.path, "string");
        assert!(result.chevron);
    }

    #[test]
    fn test_compute_include_path_nested_chevron() {
        let dirs = vec![AbsPathBuf::try_from("/scripting/include").unwrap()];
        let result = compute_include_path(
            "/scripting/include/sdktools/trace.inc",
            "/scripting/myplugin.sp",
            &dirs,
        )
        .unwrap();
        assert_eq!(result.path, "sdktools/trace");
        assert!(result.chevron);
    }

    #[test]
    fn test_compute_include_path_relative() {
        let dirs = vec![AbsPathBuf::try_from("/scripting/include").unwrap()];
        let result = compute_include_path(
            "/scripting/libs/mylib.inc",
            "/scripting/myplugin.sp",
            &dirs,
        )
        .unwrap();
        assert_eq!(result.path, "libs/mylib");
        assert!(!result.chevron);
    }

    #[test]
    fn test_compute_include_path_no_dirs_include_fallback() {
        // No configured include directories — should detect the `include/`
        // ancestor component and produce a chevron include.
        let dirs: Vec<AbsPathBuf> = vec![];
        let result = compute_include_path(
            "/cstrike/addons/sourcemod/scripting/include/string.inc",
            "/cstrike/addons/sourcemod/scripting/myplugin.sp",
            &dirs,
        )
        .unwrap();
        assert_eq!(result.path, "string");
        assert!(result.chevron);
    }

    #[test]
    fn test_compute_include_path_no_dirs_nested_include_fallback() {
        let dirs: Vec<AbsPathBuf> = vec![];
        let result = compute_include_path(
            "/cstrike/addons/sourcemod/scripting/include/sdktools/trace.inc",
            "/cstrike/addons/sourcemod/scripting/myplugin.sp",
            &dirs,
        )
        .unwrap();
        assert_eq!(result.path, "sdktools/trace");
        assert!(result.chevron);
    }

    #[test]
    fn test_find_insertion_after_includes() {
        let source = "#include <sourcemod>\n#include <sdktools>\n\npublic void OnPluginStart()\n";
        let range = find_include_insertion_point(source);
        assert_eq!(range.start(), TextSize::from(41)); // after "#include <sdktools>\n"
    }

    #[test]
    fn test_find_insertion_no_includes() {
        let source = "public void OnPluginStart()\n{\n}\n";
        let range = find_include_insertion_point(source);
        assert_eq!(range.start(), TextSize::from(0));
    }

    #[test]
    fn test_build_include_text_chevron() {
        let path = IncludePath {
            path: "sdktools".to_string(),
            chevron: true,
        };
        assert_eq!(build_include_text(&path, false), "#include <sdktools>\n");
        assert_eq!(build_include_text(&path, true), "#include <sdktools>\n");
    }
}
