//! Render parsed OpenAPI operations into an OpenCollection 1.0 directory:
//! `requests/<module dir>/<tag>/<operationId>.yml` mirroring the code module
//! layout. Request/backend bindings are written as hidden `x-code` markers
//! inside `docs`; manually bound markers (`manual:true`) are preserved on
//! regeneration.

use std::{
    collections::{HashMap, HashSet},
    fmt::Write as _,
    fs,
    path::{Component, Path, PathBuf},
};

use anyhow::{Context, Result};

use super::{
    model::{ApiOp, Body, BodyKind, ParsedApi},
    names,
    source_index::{self, SourceIndex},
};
use crate::modules::http::code_link::{self, CodeLink};

// --- file names ---
const OC_FILE: &str = "opencollection.yml";
const FOLDER_FILE: &str = "folder.yml";
const ENV_DIR: &str = "environments";
const README_FILE: &str = "README.md";
const YML_EXT: &str = ".yml";

// --- collection metadata ---
const OPENCOLLECTION_VERSION: &str = "1.0.0";
const ENV_DEFAULT_NAME: &str = "dev";
const BASE_URL_VAR: &str = "baseUrl";
const DEFAULT_COLLECTION_NAME: &str = "collection";
const URL_VAR_PREFIX: &str = "{{";
const URL_VAR_SUFFIX: &str = "}}";
const DOCS_SEPARATOR: &str = "\n\n";
const DEPRECATED_BLOCK: &str = "> Deprecated";

// --- collection root files ---
const OPENCOLLECTION_TEMPLATE: &str = "opencollection: {version}\n\ninfo:\n  name: {name}\nbundled: false\nextensions:\n  bruno:\n    ignore:\n      - node_modules\n      - .git\n";
const FOLDER_TEMPLATE: &str =
    "info:\n  name: {name}\n  type: folder\n\nrequest:\n  auth: inherit\n";
const ENVIRONMENT_TEMPLATE: &str = "name: {env}\nvariables:\n  - name: {base_url_var}\n    value: {base_url}\n    description: \"\"\n";
const README_TEMPLATE: &str = "# {name} requests\n\n由 `x api sync` 读取 Springdoc `/v3/api-docs` 自动生成的 OpenCollection 1.0 请求集合，\n目录镜像代码模块路径（`<模块目录>/<tag>/<operationId>.yml`）。\n\n- 重新生成：在 `{name}` 仓库根目录运行 `x api sync --url http://localhost:8080/v3/api-docs -o ./requests`\n- Bruno 4+：File → Open Collection 直接打开本目录（原生 OpenCollection YAML）\n- x（xdeck）：在 `requests/` 或其子目录运行 `x`，HTTP 模块直接列出全部请求\n- 源码绑定：写在请求 `docs` 末尾的 `<!-- x-code {...} -->` 隐藏标记里；在 x 里按 `gl` 手工选择源码\n  （绑定带 `\"manual\":true`，重新生成时保留）\n";

// --- request YAML templates ---
const REQUEST_INFO_TEMPLATE: &str =
    "info:\n  name: {name}\n  type: http\n  seq: {seq}\n  tags:\n    - {tag}\n\n";
const REQUEST_HTTP_TEMPLATE: &str = "http:\n  method: {method}\n  url: {url}\n";
const REQUEST_PARAMS_HEAD: &str = "  params:\n";
const REQUEST_PARAM_TEMPLATE: &str =
    "    - name: {name}\n      value: {value}\n      type: {location}\n";
const REQUEST_PARAM_DISABLED: &str = "      disabled: true\n";
const REQUEST_HEADERS_HEAD: &str = "  headers:\n";
const REQUEST_HEADER_TEMPLATE: &str = "    - name: {name}\n      value: {value}\n";
const REQUEST_AUTH_INHERIT: &str = "  auth: inherit\n";
const REQUEST_DOCS_HEAD: &str = "\ndocs: |-\n";
const REQUEST_BODY_HEAD: &str = "  body:\n    type: {kind}\n";
const REQUEST_BODY_FORM_DATA: &str = "    data:\n";
const REQUEST_FORM_FIELD_TEMPLATE: &str = "      - name: {name}\n        value: {value}\n";
const REQUEST_FORM_FIELD_TYPE: &str = "        type: {kind}\n";
const REQUEST_BODY_DATA_BLOCK: &str = "    data: |-\n";
const REQUEST_SETTINGS_BLOCK: &str = "\nsettings:\n  encodeUrl: true\n  timeout: 0\n  followRedirects: true\n  maxRedirects: 5\n  forwardAuthorizationHeader: false\n";

// --- duplicate request file naming ---
const DUPLICATE_STEM_SEPARATOR: char = '-';
const DUPLICATE_STEM_START: usize = 2;

// --- messages ---
const MSG_OC_FILE_WRITE: &str = "Failed to write collection file";
const MSG_README_WRITE: &str = "Failed to write collection README";
const MSG_ENV_WRITE: &str = "Failed to write environment file";
const MSG_FOLDER_WRITE: &str = "Failed to write folder metadata";
const MSG_REQUEST_DIR: &str = "Failed to create request directory";
const MSG_REQUEST_WRITE: &str = "Failed to write request file";

#[derive(Debug, Clone)]
pub struct GeneratorOptions {
    /// Collection root directory (e.g. `<repo>/requests`).
    pub out_dir: PathBuf,
    /// Code repository root used to resolve source paths.
    pub repo_root: PathBuf,
    /// Collection name; defaults to the repository directory name.
    pub collection_name: Option<String>,
    /// Environment name (default `dev`).
    pub env_name: String,
    /// Value of the environment `baseUrl` variable.
    pub base_url: String,
    /// Fallback module directory when an operation has no `x-java-handler`.
    pub module_hint: Option<String>,
    /// Compute statistics without writing any file.
    pub dry_run: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GenerateSummary {
    pub request_count: usize,
    pub linked_count: usize,
    pub written_files: usize,
}

pub struct OpenCollectionGenerator {
    options: GeneratorOptions,
    sources: SourceIndex,
}

impl OpenCollectionGenerator {
    pub fn new(mut options: GeneratorOptions) -> Self {
        options.out_dir = normalize_absolute(&options.out_dir);
        options.repo_root = normalize_absolute(&options.repo_root);
        let sources = SourceIndex::new(&options.repo_root);
        Self { options, sources }
    }

    pub fn generate(&mut self, api: &ParsedApi) -> Result<GenerateSummary> {
        let out_dir = self.options.out_dir.clone();
        let collection_name = self
            .options
            .collection_name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                self.options
                    .repo_root
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or(DEFAULT_COLLECTION_NAME)
                    .to_string()
            });
        let env_name = {
            let trimmed = self.options.env_name.trim();
            if trimmed.is_empty() {
                ENV_DEFAULT_NAME.to_string()
            } else {
                trimmed.to_string()
            }
        };

        let mut written: HashSet<PathBuf> = HashSet::new();
        let mut seq_by_folder: HashMap<PathBuf, u32> = HashMap::new();
        let mut linked = 0usize;
        let mut request_count = 0usize;

        for op in &api.operations {
            let auto_link = op
                .handler
                .as_deref()
                .and_then(|handler| self.sources.locate(handler));
            let module_dir = self.module_dir_of(auto_link.as_ref());
            let mut folder = out_dir.clone();
            for segment in module_dir.split('/').filter(|segment| !segment.is_empty()) {
                folder.push(segment);
            }
            folder.push(names::dir(&op.tag));

            let file =
                unique_request_file(&folder, &names::file_stem(&op.operation_id), &mut written);
            let mut effective = auto_link;
            if file.is_file()
                && let Ok(existing_text) = fs::read_to_string(&file)
                && let Some(existing) = code_link::parse_doc_link(&existing_text)
                && existing.manual
            {
                effective = Some(existing);
            }
            let seq = {
                let entry = seq_by_folder.entry(folder.clone()).or_insert(0);
                *entry += 1;
                *entry
            };

            if !self.options.dry_run {
                fs::create_dir_all(&folder)
                    .with_context(|| format!("{}: {}", MSG_REQUEST_DIR, folder.display()))?;
                ensure_ancestor_folders(&out_dir, &folder)?;
                fs::write(&file, render_request(op, seq, effective.as_ref()))
                    .with_context(|| format!("{}: {}", MSG_REQUEST_WRITE, file.display()))?;
            }
            written.insert(file);
            request_count += 1;
            if effective.is_some() {
                linked += 1;
            }
        }

        if !self.options.dry_run {
            fs::create_dir_all(&out_dir)
                .with_context(|| format!("{}: {}", MSG_REQUEST_DIR, out_dir.display()))?;
            write_if_absent(
                &out_dir.join(OC_FILE),
                &render_collection(&collection_name),
                MSG_OC_FILE_WRITE,
            )?;
            write_if_absent(
                &out_dir.join(README_FILE),
                &render_readme(&collection_name),
                MSG_README_WRITE,
            )?;
            let env_file = out_dir.join(ENV_DIR).join(format!("{env_name}{YML_EXT}"));
            write_if_absent(
                &env_file,
                &render_environment(&env_name, &self.options.base_url),
                MSG_ENV_WRITE,
            )?;
        }
        Ok(GenerateSummary {
            request_count,
            linked_count: linked,
            written_files: written.len() + 4,
        })
    }

    fn module_dir_of(&self, link: Option<&CodeLink>) -> String {
        if let Some(link) = link {
            let module_dir = source_index::module_dir_of(&link.file);
            if !module_dir.is_empty() {
                return module_dir;
            }
        }
        self.options
            .module_hint
            .as_deref()
            .map(str::trim)
            .unwrap_or_default()
            .to_string()
    }
}

fn unique_request_file(folder: &Path, stem: &str, used: &mut HashSet<PathBuf>) -> PathBuf {
    let mut candidate = folder.join(format!("{stem}{YML_EXT}"));
    let mut counter = DUPLICATE_STEM_START;
    while used.contains(&candidate) {
        candidate = folder.join(format!(
            "{stem}{DUPLICATE_STEM_SEPARATOR}{counter}{YML_EXT}"
        ));
        counter += 1;
    }
    candidate
}

/// Add a `folder.yml` to every directory between the collection root and
/// `folder` (Bruno reads it as folder metadata).
fn ensure_ancestor_folders(out_dir: &Path, folder: &Path) -> Result<()> {
    let Ok(relative) = folder.strip_prefix(out_dir) else {
        return Ok(());
    };
    let mut current = out_dir.to_path_buf();
    for component in relative.components() {
        let Component::Normal(segment) = component else {
            continue;
        };
        current.push(segment);
        let marker = current.join(FOLDER_FILE);
        if !marker.exists() {
            fs::write(&marker, render_folder(&segment.to_string_lossy()))
                .with_context(|| format!("{}: {}", MSG_FOLDER_WRITE, marker.display()))?;
        }
    }
    Ok(())
}

fn write_if_absent(path: &Path, content: &str, message: &str) -> Result<()> {
    if path.exists() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("{}: {}", MSG_REQUEST_DIR, parent.display()))?;
    }
    fs::write(path, content).with_context(|| format!("{message}: {}", path.display()))
}

/// Make `path` absolute (relative to the current directory) and resolve
/// `.` / `..` lexically without touching the filesystem.
pub fn normalize_absolute(path: &Path) -> PathBuf {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    };
    let mut out = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub fn render_collection(name: &str) -> String {
    OPENCOLLECTION_TEMPLATE
        .replace("{version}", OPENCOLLECTION_VERSION)
        .replace("{name}", &names::quote(name))
}

pub fn render_folder(name: &str) -> String {
    FOLDER_TEMPLATE.replace("{name}", &names::quote(name))
}

pub fn render_environment(env_name: &str, base_url: &str) -> String {
    ENVIRONMENT_TEMPLATE
        .replace("{env}", &names::quote(env_name))
        .replace("{base_url_var}", &names::quote(BASE_URL_VAR))
        .replace("{base_url}", &names::quote(base_url))
}

pub fn render_readme(collection_name: &str) -> String {
    README_TEMPLATE.replace("{name}", collection_name)
}

pub fn render_request(op: &ApiOp, seq: u32, link: Option<&CodeLink>) -> String {
    let mut out = String::new();
    let _ = write!(
        out,
        "{}",
        REQUEST_INFO_TEMPLATE
            .replace("{name}", &names::quote(&op.operation_id))
            .replace("{seq}", &seq.to_string())
            .replace("{tag}", &names::quote(&op.tag))
    );

    let url = format!(
        "{URL_VAR_PREFIX}{BASE_URL_VAR}{URL_VAR_SUFFIX}{}",
        names::colon_path(&op.path)
    );
    let _ = write!(
        out,
        "{}",
        REQUEST_HTTP_TEMPLATE
            .replace("{method}", &op.method)
            .replace("{url}", &names::quote(&url))
    );

    if !op.params.is_empty() {
        out.push_str(REQUEST_PARAMS_HEAD);
        for param in &op.params {
            out.push_str(
                &REQUEST_PARAM_TEMPLATE
                    .replace("{name}", &names::quote(&param.name))
                    .replace("{value}", &names::quote(&param.value))
                    .replace("{location}", param.location.as_str()),
            );
            if param.disabled {
                out.push_str(REQUEST_PARAM_DISABLED);
            }
        }
    }
    if !op.headers.is_empty() {
        out.push_str(REQUEST_HEADERS_HEAD);
        for header in &op.headers {
            out.push_str(
                &REQUEST_HEADER_TEMPLATE
                    .replace("{name}", &names::quote(&header.name))
                    .replace("{value}", &names::quote(&header.value)),
            );
        }
    }
    if let Some(body) = &op.body {
        render_body(&mut out, body);
    }
    out.push_str(REQUEST_AUTH_INHERIT);

    let docs = render_docs(op, link);
    if !docs.is_empty() {
        out.push_str(REQUEST_DOCS_HEAD);
        for line in docs.split('\n') {
            if line.is_empty() {
                out.push('\n');
            } else {
                out.push_str("  ");
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    out.push_str(REQUEST_SETTINGS_BLOCK);
    out
}

fn render_body(out: &mut String, body: &Body) {
    out.push_str(&REQUEST_BODY_HEAD.replace("{kind}", body.kind.as_str()));
    match body.kind {
        BodyKind::FormUrlEncoded | BodyKind::MultipartForm => {
            out.push_str(REQUEST_BODY_FORM_DATA);
            for field in &body.fields {
                out.push_str(
                    &REQUEST_FORM_FIELD_TEMPLATE
                        .replace("{name}", &names::quote(&field.name))
                        .replace("{value}", &names::quote(&field.value)),
                );
                // Only multipart parts carry a `type`; form-urlencoded schema
                // forbids the field.
                if body.kind == BodyKind::MultipartForm {
                    out.push_str(&REQUEST_FORM_FIELD_TYPE.replace("{kind}", field.kind.as_str()));
                }
            }
        }
        BodyKind::Json | BodyKind::Text => {
            let data = body
                .data
                .as_deref()
                .unwrap_or_default()
                .replace("\r\n", "\n");
            out.push_str(REQUEST_BODY_DATA_BLOCK);
            for line in data.split('\n') {
                if line.is_empty() {
                    out.push('\n');
                } else {
                    out.push_str("      ");
                    out.push_str(line);
                    out.push('\n');
                }
            }
        }
    }
}

pub fn render_docs(op: &ApiOp, link: Option<&CodeLink>) -> String {
    let mut docs = String::new();
    let summary = op.summary.trim();
    if !summary.is_empty() {
        docs.push_str(summary);
    }
    let description = op.description.trim();
    if !description.is_empty() {
        if !docs.is_empty() {
            docs.push_str(DOCS_SEPARATOR);
        }
        docs.push_str(description);
    }
    if op.deprecated {
        if !docs.is_empty() {
            docs.push_str(DOCS_SEPARATOR);
        }
        docs.push_str(DEPRECATED_BLOCK);
    }
    let docs = docs.replace("\r\n", "\n");
    match link {
        Some(link) => code_link::attach_doc_link(&docs, link),
        None => docs.trim().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ocgen::model::{ApiOp, BodyKind, FormField, Param, ParamLocation, ParsedApi};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TEST_DIR_COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_dir(prefix: &str) -> PathBuf {
        let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "xdeck_ocgen_{prefix}_{}_{}",
            std::process::id(),
            id
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample_op(operation_id: &str) -> ApiOp {
        ApiOp {
            operation_id: operation_id.to_string(),
            method: "GET".to_string(),
            path: "/sysUsers/{id}".to_string(),
            tag: "sys-user-controller".to_string(),
            summary: "用户详情".to_string(),
            description: "按 id 查询".to_string(),
            deprecated: false,
            params: vec![
                Param {
                    name: "id".to_string(),
                    location: ParamLocation::Path,
                    value: "1".to_string(),
                    disabled: false,
                    description: String::new(),
                },
                Param {
                    name: "verbose".to_string(),
                    location: ParamLocation::Query,
                    value: "false".to_string(),
                    disabled: true,
                    description: String::new(),
                },
            ],
            headers: vec![Param {
                name: "X-Trace-Id".to_string(),
                location: ParamLocation::Header,
                value: "abc".to_string(),
                disabled: false,
                description: String::new(),
            }],
            body: None,
            handler: Some("com.jasper.controller.SysUserController#getById".to_string()),
        }
    }

    #[test]
    fn test_render_request_with_params_headers_and_marker() {
        let op = sample_op("getById");
        let link = CodeLink::new(
            "spring-boot-third/demo/src/main/java/com/example/DemoController.java",
            Some(22),
            Some("getById".to_string()),
            false,
        );
        let yaml = render_request(&op, 3, Some(&link));

        assert!(yaml.contains("info:\n  name: getById\n  type: http\n  seq: 3\n"));
        assert!(yaml.contains("  url: \"{{baseUrl}}/sysUsers/:id\"\n"));
        assert!(yaml.contains(
            "  params:\n    - name: id\n      value: \"1\"\n      type: path\n    - name: verbose\n      value: \"false\"\n      type: query\n      disabled: true\n"
        ));
        assert!(yaml.contains("  headers:\n    - name: X-Trace-Id\n      value: abc\n"));
        assert!(yaml.contains("docs: |-\n  用户详情\n\n  按 id 查询\n\n  <!-- x-code {"));
        assert_eq!(code_link::parse_doc_link(&yaml), Some(link));
        assert!(yaml.ends_with("  forwardAuthorizationHeader: false\n"));
    }

    #[test]
    fn test_render_request_with_form_bodies_and_bodyless_get() {
        let mut op = sample_op("save");
        op.method = "POST".to_string();
        op.path = "/sysUsers".to_string();
        op.params.clear();
        op.headers.clear();
        op.body = Some(Body {
            kind: BodyKind::Json,
            data: Some("{\n  \"username\": \"\"\n}".to_string()),
            fields: Vec::new(),
        });
        op.summary.clear();
        op.description.clear();
        let yaml = render_request(&op, 1, None);
        assert!(yaml.contains(
            "  body:\n    type: json\n    data: |-\n      {\n        \"username\": \"\"\n      }\n"
        ));
        assert!(!yaml.contains("docs:"));

        op.body = Some(Body {
            kind: BodyKind::FormUrlEncoded,
            data: None,
            fields: vec![FormField {
                name: "name".to_string(),
                value: "abc".to_string(),
                kind: crate::ocgen::model::FieldKind::Text,
            }],
        });
        let form = render_request(&op, 1, None);
        assert!(form.contains("  body:\n    type: form-urlencoded\n    data:\n      - name: name\n        value: abc\n"));
        assert!(!form.contains("        type:"));

        op.body = Some(Body {
            kind: BodyKind::MultipartForm,
            data: None,
            fields: vec![FormField {
                name: "avatar".to_string(),
                value: "./avatar.bin".to_string(),
                kind: crate::ocgen::model::FieldKind::File,
            }],
        });
        let multipart = render_request(&op, 1, None);
        assert!(multipart.contains("        type: file\n"));
    }

    #[test]
    fn test_render_collection_meta_files() {
        assert_eq!(
            render_collection("java-lab"),
            "opencollection: 1.0.0\n\ninfo:\n  name: java-lab\nbundled: false\nextensions:\n  bruno:\n    ignore:\n      - node_modules\n      - .git\n"
        );
        assert_eq!(
            render_folder("sys-user-controller"),
            "info:\n  name: sys-user-controller\n  type: folder\n\nrequest:\n  auth: inherit\n"
        );
        assert_eq!(
            render_environment("dev", "http://localhost:8080"),
            "name: dev\nvariables:\n  - name: baseUrl\n    value: \"http://localhost:8080\"\n    description: \"\"\n"
        );
    }

    #[test]
    fn test_generate_mirrors_module_tree_and_preserves_manual_binding() {
        let repo = temp_dir("repo");
        let controller = repo.join(
            "spring-boot-third/mybatis-spring-boot-starter/src/main/java/com/jasper/controller/SysUserController.java",
        );
        fs::create_dir_all(controller.parent().unwrap()).unwrap();
        fs::write(
            &controller,
            "package com.jasper.controller;\n\npublic class SysUserController {\n    public String list() {\n        return \"\";\n    }\n\n    public String save(String body) {\n        return body;\n    }\n}\n",
        )
        .unwrap();
        // A build output file with the same class must not be indexed.
        let stale = repo.join(
            "spring-boot-third/mybatis-spring-boot-starter/build/generated/SysUserController.java",
        );
        fs::create_dir_all(stale.parent().unwrap()).unwrap();
        fs::write(&stale, "class SysUserController {}").unwrap();

        let api_ops = vec![
            {
                let mut op = sample_op("list");
                op.path = "/sysUsers".to_string();
                op.params.clear();
                op.headers.clear();
                op.handler = Some("com.jasper.controller.SysUserController#list".to_string());
                op
            },
            {
                let mut op = sample_op("getById");
                op.handler = None;
                op
            },
        ];
        let api = ParsedApi {
            base_url: "http://localhost:8080".to_string(),
            operations: api_ops,
        };
        let out_dir = repo.join("requests");
        let mut generator = OpenCollectionGenerator::new(GeneratorOptions {
            out_dir: out_dir.clone(),
            repo_root: repo.clone(),
            collection_name: None,
            env_name: "dev".to_string(),
            base_url: "http://localhost:8080".to_string(),
            module_hint: None,
            dry_run: false,
        });

        let first = generator.generate(&api).unwrap();
        let folder =
            out_dir.join("spring-boot-third/mybatis-spring-boot-starter/sys-user-controller");
        let list_file = folder.join("list.yml");
        assert_eq!(first.request_count, 2);
        assert_eq!(first.linked_count, 1);
        assert!(list_file.is_file());
        assert!(out_dir.join("sys-user-controller/getById.yml").is_file());
        assert!(
            fs::read_to_string(folder.join("folder.yml"))
                .unwrap()
                .contains("name: sys-user-controller")
        );
        assert!(
            fs::read_to_string(out_dir.join("spring-boot-third/folder.yml"))
                .unwrap()
                .contains("name: spring-boot-third")
        );
        let expected_name = repo.file_name().unwrap().to_string_lossy().to_string();
        assert!(
            fs::read_to_string(out_dir.join("opencollection.yml"))
                .unwrap()
                .contains(&format!("name: {expected_name}"))
        );
        assert!(
            fs::read_to_string(out_dir.join("environments/dev.yml"))
                .unwrap()
                .contains("value: \"http://localhost:8080\"")
        );
        let generated = fs::read_to_string(&list_file).unwrap();
        let auto_link = code_link::parse_doc_link(&generated).unwrap();
        assert!(auto_link.file.ends_with("SysUserController.java"));
        assert_eq!(auto_link.line, Some(4));
        assert!(!auto_link.manual);

        // Manual binding (`manual:true`) survives regeneration.
        let manual = CodeLink::new(
            "spring-boot-third/custom/Manual.java",
            Some(9),
            Some("custom".to_string()),
            true,
        );
        let rebound = generated.replace(
            &code_link::marker_line(&auto_link),
            &code_link::marker_line(&manual),
        );
        fs::write(&list_file, rebound).unwrap();

        generator.generate(&api).unwrap();
        let regenerated = fs::read_to_string(&list_file).unwrap();
        assert_eq!(code_link::parse_doc_link(&regenerated), Some(manual));

        let _ = fs::remove_dir_all(&repo);
    }

    #[test]
    fn test_dry_run_writes_nothing() {
        let repo = temp_dir("dry");
        let api = ParsedApi {
            base_url: "http://localhost:8080".to_string(),
            operations: vec![sample_op("getById")],
        };
        let out_dir = repo.join("requests");
        let mut generator = OpenCollectionGenerator::new(GeneratorOptions {
            out_dir: out_dir.clone(),
            repo_root: repo.clone(),
            collection_name: Some("java-lab".to_string()),
            env_name: "dev".to_string(),
            base_url: "http://localhost:8080".to_string(),
            module_hint: None,
            dry_run: true,
        });
        let summary = generator.generate(&api).unwrap();
        assert_eq!(summary.request_count, 1);
        assert_eq!(summary.linked_count, 0);
        assert!(!out_dir.exists());

        let _ = fs::remove_dir_all(&repo);
    }

    #[test]
    fn test_duplicate_stems_get_numeric_suffix() {
        let mut used = HashSet::new();
        let folder = Path::new("/tmp/requests/demo");
        let first = unique_request_file(folder, "list", &mut used);
        used.insert(first.clone());
        let second = unique_request_file(folder, "list", &mut used);
        used.insert(second.clone());
        let third = unique_request_file(folder, "list", &mut used);
        assert_eq!(first.file_name().unwrap(), "list.yml");
        assert_eq!(second.file_name().unwrap(), "list-2.yml");
        assert_eq!(third.file_name().unwrap(), "list-3.yml");
    }
}
