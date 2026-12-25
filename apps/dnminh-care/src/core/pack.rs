//! What an archive holds, told from the names of its members alone. Nothing is unpacked.
//! The answer is a label the sorting rules know (`ruot` in the book of areas).
use super::category::{self, Category};
use super::text::{split_ext, tokens};
use std::collections::HashMap;

pub const SKILLS: &str = "skills";
pub const MCP: &str = "mcp";
pub const PROMPTS: &str = "prompts";
pub const CODE: &str = "code";
pub const MODELS: &str = "models";
pub const WORKFLOWS: &str = "workflows";
pub const INSTALLER: &str = "installer";
pub const FONTS: &str = "fonts";
pub const INVOICE: &str = "invoice";
pub const CONTRACT: &str = "contract";
pub const QUOTE: &str = "quote";
pub const REPORT: &str = "report";

fn kind(cat: Category) -> Option<&'static str> {
    Some(match cat {
        Category::Image => "image",
        Category::Design => "design",
        Category::Video => "video",
        Category::Audio => "audio",
        Category::Document => "document",
        _ => return None,
    })
}

/// Specific markers outrank a project's many source files, icons and README.
pub fn contents<'a>(names: impl Iterator<Item = &'a str>) -> Option<&'static str> {
    let (mut code, mut mcp, mut models, mut fonts, mut installers) = (false, false, false, 0, 0);
    let mut counts = HashMap::new();
    let mut total = 0;
    let mut topics = HashMap::new();
    for path in names {
        if path.len() > 4096 || path.split('/').any(|p| matches!(p, ".." | "__MACOSX" | "node_modules" | ".git" | ".venv")) {
            continue;
        }
        let leaf = path.rsplit('/').next()?.to_ascii_lowercase();
        match leaf.as_str() {
            "skill.md" => return Some(SKILLS),
            "mcp.json" | ".mcp.json" | "mcp_config.json" | "mcp-server.json" => mcp = true,
            "package.json" | "cargo.toml" | "go.mod" | "pyproject.toml" | "pom.xml" | "composer.json" | "pubspec.yaml" | "build.gradle"
            | "cmakelists.txt" | "requirements.txt" => code = true,
            "readme.md" | "readme.txt" | "license" | ".ds_store" | "thumbs.db" => continue,
            _ => {}
        }
        let (stem, ext) = split_ext(&leaf);
        if stem.len() <= 180 && matches!(ext.as_str(), "pdf" | "docx" | "xlsx" | "xml" | "md" | "json" | "txt" | "csv") {
            if let Some(topic) = member_topic(stem) {
                *topics.entry(topic).or_insert(0usize) += 1;
            }
        }
        match ext.as_str() {
            "gguf" | "safetensors" | "ckpt" | "onnx" => models = true,
            "ttf" | "otf" | "woff" | "woff2" => fonts += 1,
            "msi" | "msix" | "apk" | "exe" => installers += 1,
            "sln" | "csproj" | "xcodeproj" => code = true,
            _ => {}
        }
        *counts.entry(Category::of(&ext, 0)).or_insert(0usize) += 1;
        total += 1;
    }
    if mcp {
        return Some(MCP);
    }
    if models {
        return Some(MODELS);
    }
    if code {
        return Some(CODE);
    }
    if installers > 0 {
        return Some(INSTALLER);
    }
    if total == 0 {
        return None;
    }
    if let Some((topic, _)) = topics.into_iter().find(|(_, n)| n * 3 >= total * 2) {
        return Some(topic);
    }
    if fonts * 2 >= total {
        return Some(FONTS);
    }
    let (cat, n) = counts.into_iter().max_by_key(|x| x.1)?;
    if n * 3 < total * 2 {
        return None;
    }
    kind(cat)
}

/// What one document inside an archive is about, by its name.
fn member_topic(stem: &str) -> Option<&'static str> {
    let words = tokens(stem);
    let has = |s: &str| words.iter().any(|t| t.key == s);
    if has("prompt") || has("prompts") {
        return Some(PROMPTS);
    }
    if has("mcp") {
        return Some(MCP);
    }
    if has("comfyui") || has("n8n") || has("workflow") || has("workflows") {
        return Some(WORKFLOWS);
    }
    match category::theme(stem, "pdf", Category::Document)?.folder {
        "Hóa đơn" => Some(INVOICE),
        "Hợp đồng" => Some(CONTRACT),
        "Báo giá" => Some(QUOTE),
        "Báo cáo" => Some(REPORT),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packages_with_unrelated_names() {
        let check = |names: &[&str]| contents(names.iter().copied());
        assert_eq!(check(&["repo/package.json", "repo/.claude/skills/photo/SKILL.MD"]), Some(SKILLS));
        assert_eq!(check(&["repo/package.json", "node_modules/foo/SKILL.md"]), Some(CODE));
        assert_eq!(check(&["../skill.md", "post.jpg", "b.png", "README.md"]), Some("image"));
        assert_eq!(check(&["a.pdf", "b.png"]), None);
        assert_eq!(check(&["Invoice 12.pdf", "Hóa đơn 2.xml"]), Some(INVOICE));
        assert_eq!(check(&["Prompt_Tao_anh.txt", "useful-prompts.md"]), Some(PROMPTS));
        assert_eq!(check(&["a.otf", "preview.jpg"]), Some(FONTS));
        assert_eq!(check(&["model.safetensors", "config.json"]), Some(MODELS));
        assert_eq!(check(&["setup.exe", "readme.txt"]), Some(INSTALLER));
    }
}
