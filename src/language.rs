use gpui_kit::component::{
    highlighter::{GrammarConfig, LanguageRegistry},
    input::TabSize,
};
use std::{path::Path, sync::Once};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Language {
    pub id: &'static str,
    label: &'static str,
    extensions: &'static [&'static str],
}

impl Language {
    const fn new(
        id: &'static str,
        label: &'static str,
        extensions: &'static [&'static str],
    ) -> Self {
        Self {
            id,
            label,
            extensions,
        }
    }

    pub fn label(self, ui: crate::i18n::UiLanguage) -> &'static str {
        if self == PLAIN {
            ui.plain_text()
        } else {
            self.label
        }
    }

    pub fn detect(path: Option<&Path>) -> Self {
        let Some(ext) = path.and_then(Path::extension).and_then(|s| s.to_str()) else {
            return PLAIN;
        };
        LANGUAGES
            .iter()
            .copied()
            .find(|language| {
                language
                    .extensions
                    .iter()
                    .any(|e| ext.eq_ignore_ascii_case(e))
            })
            .unwrap_or(PLAIN)
    }

    pub fn line_comment(self) -> Option<&'static str> {
        match self.id {
            "c" | "cpp" | "csharp" | "go" | "java" | "javascript" | "php" | "rust"
            | "typescript" => Some("//"),
            "python" | "bash" | "powershell" | "toml" | "yaml" => Some("#"),
            "sql" => Some("--"),
            "ini" => Some(";"),
            _ => None,
        }
    }

    pub fn smart_indent(self) -> bool {
        // Prose and section names can end in brackets without opening a block.
        !matches!(self.id, "text" | "markdown" | "ini")
    }

    pub fn tab_size(self, hard_tabs: bool) -> TabSize {
        TabSize {
            tab_size: if matches!(self.id, "json" | "yaml") {
                2
            } else {
                4
            },
            hard_tabs: hard_tabs && matches!(self.id, "c" | "cpp" | "python"),
        }
    }
}

pub const PLAIN: Language = Language::new("text", "Plain Text", &["txt", "log"]);

pub const LANGUAGES: &[Language] = &[
    PLAIN,
    Language::new("c", "C", &["c", "h"]),
    Language::new("cpp", "C++", &["cpp", "cc", "cxx", "hpp", "hh", "hxx"]),
    Language::new("python", "Python", &["py", "pyw"]),
    Language::new("json", "JSON", &["json"]),
    Language::new("markdown", "Markdown", &["md", "markdown"]),
    Language::new("html", "HTML", &["html", "htm"]),
    Language::new("bash", "Bash", &["sh", "bash"]),
    Language::new("csharp", "C#", &["cs"]),
    Language::new("css", "CSS", &["css"]),
    Language::new("go", "Go", &["go"]),
    Language::new("ini", "INI", &["ini"]),
    Language::new("java", "Java", &["java"]),
    Language::new("javascript", "JavaScript", &["js", "mjs", "cjs"]),
    Language::new("php", "PHP", &["php"]),
    Language::new("powershell", "PowerShell", &["ps1"]),
    Language::new("rust", "Rust", &["rs"]),
    Language::new("sql", "SQL", &["sql"]),
    Language::new("toml", "TOML", &["toml"]),
    Language::new("typescript", "TypeScript", &["ts"]),
    Language::new("xml", "XML", &["xml"]),
    Language::new("yaml", "YAML", &["yaml", "yml"]),
];

/// These grammars are not bundled with GPUI Kit. Register once per process,
/// including when several test application contexts start concurrently.
pub fn register_grammars() {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        for (name, grammar, query) in [
            (
                "xml",
                tree_sitter_xml::LANGUAGE_XML,
                tree_sitter_xml::XML_HIGHLIGHT_QUERY,
            ),
            (
                "ini",
                tree_sitter_ini::LANGUAGE,
                tree_sitter_ini::HIGHLIGHTS_QUERY,
            ),
            (
                "powershell",
                tree_sitter_powershell::LANGUAGE,
                tree_sitter_powershell::HIGHLIGHTS_QUERY,
            ),
        ] {
            LanguageRegistry::singleton().register(
                name,
                &GrammarConfig::new(name, grammar.into(), vec![], query, "", ""),
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_resolve_to_one_menu_entry() {
        let mut extensions = std::collections::HashSet::new();
        for lang in LANGUAGES {
            for ext in lang.extensions {
                assert!(extensions.insert(*ext));
                let file = format!("开发 记录.{}", ext.to_uppercase());
                assert_eq!(Language::detect(Some(Path::new(&file))), *lang);
            }
        }
        assert_eq!(Language::detect(None), PLAIN);
        for name in ["Makefile", "临时.unknown", ".json", "a.py/README"] {
            assert_eq!(Language::detect(Some(Path::new(name))), PLAIN);
        }
        assert_eq!(Language::detect(Some(Path::new("api.h"))).id, "c");
    }
    #[test]
    fn registered_grammars_color_every_sample() {
        use gpui_kit::component::input::Rope;

        register_grammars();
        use gpui_kit::component::highlighter::{HighlightTheme, SyntaxHighlighter};
        let samples = [
            ("c", "int main(void) { return 0; }"),
            ("cpp", "class Button { public: int x; };"),
            ("python", "def greet():\n    return '你好'"),
            ("json", r#"{"name":"周五","n":42,"ok":true,"ref":null}"#),
            (
                "markdown",
                "# Heading\n\n[site](url)\n\n```c\nint x;\n```\n",
            ),
            ("html", "<p id=\"greeting\">Hello</p>"),
            ("xml", "<item id=\"42\"/>"),
            ("ini", "[group]\nport=42\n"),
            ("powershell", "if ($true) { Write-Host 'Hello' }"),
            ("rust", "fn main() { let x = 12; }"),
            ("go", "package main\nfunc main() {}"),
            ("java", "public class Main {}"),
            ("csharp", "public class Example {}"),
            ("php", "<?php echo 'Hello'; ?>"),
            ("javascript", "const n = 42;"),
            ("typescript", "let x: number = 3;"),
            ("css", "p { color: red; }"),
            ("yaml", "name: 'Friday'\n"),
            ("toml", "[app]\nenabled = true"),
            ("bash", "echo 'hello'"),
            ("sql", "SELECT id FROM posts;"),
        ];
        assert_eq!(samples.len(), LANGUAGES.len() - 1);
        let theme = HighlightTheme::default_dark();
        for (name, sample) in samples {
            assert!(LANGUAGES.iter().any(|language| language.id == name));
            let mut highlighter = SyntaxHighlighter::new(name);
            assert_eq!(highlighter.language().as_ref(), name);
            highlighter.update(None, &Rope::from(sample), None);
            let styles = highlighter.styles(&(0..sample.len()), &*theme);
            assert!(styles.iter().any(|(_, s)| s.color.is_some()), "{name}");
        }
    }
}
