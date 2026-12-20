use glob::Pattern;

/// Options accepted by the original listing and traversal functions.
#[derive(Default)]
pub struct TreeOptions {
    pub all_files: bool,
    pub level: Option<u32>,
    pub full_path: bool,
    pub dir_only: bool,
    pub no_indent: bool,
    pub print_size: bool,
    pub human_readable: bool,
    pub pattern_glob: Option<Pattern>,
    pub match_dirs: bool,
    pub exclude_patterns: Vec<Pattern>,
    pub color: bool,
    pub no_color: bool,
    pub ascii: bool,
    pub sort_by_time: bool,
    pub reverse: bool,
    pub print_mod_date: bool,
    pub output_file: Option<String>,
    pub file_limit: Option<u64>,
    pub dirs_first: bool,
    pub classify: bool,
    pub no_report: bool,
    pub print_permissions: bool,
    pub from_file: bool,
    pub icons: bool,
    pub prune: bool,
}

/// Extended settings for rendering a tree with the same filters as the executable.
///
/// ```no_run
/// use glob::Pattern;
/// use rust_tree::{ListingOptions, TreeOptions};
///
/// let base = TreeOptions::default();
/// let patterns = [Pattern::new("*.rs")?, Pattern::new("*.toml")?];
/// let mut listing = ListingOptions::new(&base);
/// listing.additional_patterns = &patterns;
/// listing.gitignore = true;
/// let text = listing.list_directory_as_string(".")?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[non_exhaustive]
pub struct ListingOptions<'a> {
    pub(crate) base: &'a TreeOptions,
    /// Include a name matching any of these patterns or the base inclusion pattern.
    pub additional_patterns: &'a [Pattern],
    /// Apply ignore files when reading a filesystem tree.
    pub gitignore: bool,
    /// Underline matching names unless color is disabled.
    pub highlight: bool,
}

impl<'a> ListingOptions<'a> {
    pub fn new(base: &'a TreeOptions) -> Self {
        Self {
            base,
            additional_patterns: &[],
            gitignore: false,
            highlight: false,
        }
    }

    pub(super) fn has_includes(&self) -> bool {
        self.base.pattern_glob.is_some() || !self.additional_patterns.is_empty()
    }

    pub(super) fn matches_include(&self, name: &str) -> bool {
        self.base
            .pattern_glob
            .iter()
            .chain(self.additional_patterns)
            .any(|pattern| pattern.matches(name))
    }
}
