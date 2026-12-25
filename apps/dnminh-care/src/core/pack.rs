//! Infer a destination locally. Only fixed folder names can come out of this module.
use super::category::{self, Category};
use super::text::{split_ext, tokens};
use std::collections::HashMap;

pub const SKILLS: &str = r"AI\Skills";
pub const MCP: &str = r"AI\MCP";
pub const PROMPTS: &str = r"AI\Prompts";
pub const CODE: &str = "Mã nguồn";
pub const MODELS: &str = r"AI\Mô hình";
pub const WORKFLOWS: &str = r"AI\Quy trình";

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
            if let Some(topic) = by_name(stem, &ext, Category::Archive) {
                if matches!(topic, PROMPTS | MCP | WORKFLOWS) || topic.starts_with("Tài liệu") {
                    *topics.entry(topic).or_insert(0usize) += 1;
                }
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
        return Some("Phần mềm");
    }
    if total == 0 {
        return None;
    }
    if let Some((topic, _)) = topics.into_iter().find(|(_, n)| n * 3 >= total * 2) {
        return Some(topic);
    }
    if fonts * 2 >= total {
        return Some(r"Thiết kế\Font");
    }
    let (cat, n) = counts.into_iter().max_by_key(|x| x.1)?;
    if n * 3 < total * 2 {
        return None;
    }
    match cat {
        Category::Image | Category::Design | Category::Video | Category::Audio | Category::Document => Some(cat.folder()),
        _ => None,
    }
}

pub fn by_name(stem: &str, ext: &str, cat: Category) -> Option<&'static str> {
    if matches!(ext, "gguf" | "safetensors" | "ckpt" | "onnx") {
        return Some(MODELS);
    }
    if !matches!(cat, Category::Archive) && !matches!(ext, "txt" | "md" | "json" | "yaml" | "yml") {
        return None;
    }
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
    if cat != Category::Archive {
        return None;
    }
    if has("skill") || has("skills") || words.iter().any(|t| t.key.ends_with("skills")) {
        return Some(SKILLS);
    }
    if has("source") || has("sourcecode") || has("github") {
        return Some(CODE);
    }
    if has("installer") || has("setup") {
        return Some("Phần mềm");
    }
    if has("backup") || has("backups") {
        return Some("Sao lưu");
    }
    if let Some(t) = category::theme(stem, "pdf", Category::Document) {
        return match t.folder {
            "Hóa đơn" => Some(r"Tài liệu\Hóa đơn"),
            "Hợp đồng" => Some(r"Tài liệu\Hợp đồng"),
            "Báo giá" => Some(r"Tài liệu\Báo giá"),
            "Báo cáo" => Some(r"Tài liệu\Báo cáo"),
            _ => None,
        };
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packages_with_unrelated_names() {
        let check = |names: &[&str]| contents(names.iter().copied());
        assert_eq!(check(&["repo/package.json", "repo/.claude/skills/photo/SKILL.MD"]), Some(SKILLS));
        assert_eq!(check(&["repo/package.json", "node_modules/foo/SKILL.md"]), Some(CODE));
        assert_eq!(check(&["../skill.md", "post.jpg", "b.png", "README.md"]), Some("Hình ảnh"));
        assert_eq!(check(&["a.pdf", "b.png"]), None);
        assert_eq!(check(&["Invoice 12.pdf", "Hóa đơn 2.xml"]), Some(r"Tài liệu\Hóa đơn"));
        assert_eq!(check(&["Prompt_Tao_anh.txt", "useful-prompts.md"]), Some(PROMPTS));
        assert_eq!(check(&["a.otf", "preview.jpg"]), Some(r"Thiết kế\Font"));
        assert_eq!(check(&["model.safetensors", "config.json"]), Some(MODELS));
    }
    #[test]
    fn download_names() {
        for name in ["REA_Skill-main", "marketingskills-main", "android-reverse-engineering-skill-master"] {
            assert_eq!(by_name(name, "zip", Category::Archive), Some(SKILLS));
        }
        assert_eq!(by_name("PROMPT_CAI_DAT_CLAUDE", "txt", Category::Document), Some(PROMPTS));
        assert_eq!(by_name("github-mcp-server-2.3.0", "rar", Category::Archive), Some(MCP));
        assert_eq!(by_name("skillful", "zip", Category::Archive), None);
    }
}
