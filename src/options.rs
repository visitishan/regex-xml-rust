//! Extraction options with a builder-style API.

/// Options controlling extraction. Defaults match the Python `regexml` library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// Return `<tag>content</tag>` instead of only the inner content.
    pub include_tags: bool,
    /// Remove all inner markup from the returned value.
    pub strip_inner_tags: bool,
    /// Trim leading and trailing whitespace from the returned value.
    pub strip_whitespace: bool,
    /// Replace `<![CDATA[x]]>` with `x`.
    pub unwrap_cdata: bool,
    /// Match tag names case-insensitively.
    pub ignore_case: bool,
    /// Remove `<!-- ... -->` comments before searching.
    pub ignore_comments: bool,
    /// Extract up to EOF when the closing tag is missing (truncated input).
    pub allow_unclosed: bool,
    /// `true` requires an exact tag name; `false` also matches `prefix:tag`.
    pub match_namespace: bool,
    /// Only match tags whose attributes equal all of these key/value pairs.
    pub match_attributes: Vec<(String, String)>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            include_tags: false,
            strip_inner_tags: false,
            strip_whitespace: true,
            unwrap_cdata: true,
            ignore_case: false,
            ignore_comments: true,
            allow_unclosed: true,
            match_namespace: false,
            match_attributes: Vec::new(),
        }
    }
}

impl Options {
    /// Create options with default values.
    pub fn new() -> Self {
        Self::default()
    }

    pub fn include_tags(mut self, value: bool) -> Self {
        self.include_tags = value;
        self
    }

    pub fn strip_inner_tags(mut self, value: bool) -> Self {
        self.strip_inner_tags = value;
        self
    }

    pub fn strip_whitespace(mut self, value: bool) -> Self {
        self.strip_whitespace = value;
        self
    }

    pub fn unwrap_cdata(mut self, value: bool) -> Self {
        self.unwrap_cdata = value;
        self
    }

    pub fn ignore_case(mut self, value: bool) -> Self {
        self.ignore_case = value;
        self
    }

    pub fn ignore_comments(mut self, value: bool) -> Self {
        self.ignore_comments = value;
        self
    }

    pub fn allow_unclosed(mut self, value: bool) -> Self {
        self.allow_unclosed = value;
        self
    }

    pub fn match_namespace(mut self, value: bool) -> Self {
        self.match_namespace = value;
        self
    }

    /// Add an attribute filter. Can be called multiple times.
    pub fn match_attribute(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.match_attributes.push((key.into(), value.into()));
        self
    }
}
