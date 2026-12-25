//! Direct OpenCollection `.yml` folder workspace.
//!
//! `x` reads and writes request files in place — no import/export, no sync with
//! Bruno. A directory containing `opencollection.yml` is a collection root;
//! each request is a single `.yml` file and each environment lives in
//! `environments/<name>.yml`.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use crate::modules::http::{
    client::{HttpEnvironment, HttpRequestSpec, sanitize_folder_segment},
    oc_yaml::{
        ENV_DIR_NAME, FOLDER_FILE_NAME, IGNORED_DIRS, OC_FILE_NAME, is_oc_request_file,
        oc_info_name, parse_oc_env_yml, parse_oc_request_yml, to_oc_collection_yml, to_oc_env_yml,
        to_oc_request_yml,
    },
};

const DEFAULT_REQUEST_NAME: &str = "request";
const TILDE_PREFIX: &str = "~/";
const MAX_COLLECTION_SCAN_DEPTH: usize = 2;
pub const FOLDER_SEPARATOR: &str = "/";

/// Loaded contents of an OpenCollection folder tree.
#[derive(Debug, Clone)]
pub struct WorkspaceData {
    pub workspace: HttpWorkspace,
    pub requests: Vec<HttpRequestSpec>,
    pub folders: Vec<String>,
    pub environments: Vec<HttpEnvironment>,
}

#[derive(Debug, Clone)]
pub struct HttpWorkspace {
    pub root: PathBuf,
    pub collection_name: String,
    /// Maps `(folder, request_name)` to its backing `.yml` file on disk.
    pub file_map: HashMap<(Option<String>, String), PathBuf>,
    /// Maps relative folder path (inside workspace) to its disk directory.
    pub folder_dirs: HashMap<String, PathBuf>,
    /// True when `root` itself has no `opencollection.yml` and aggregates child collections.
    pub aggregated: bool,
    /// First child collection prefix used as the default target for new requests / envs.
    pub default_collection: Option<String>,
    /// Maps environment display name to its backing `environments` directory.
    pub env_dirs: HashMap<String, PathBuf>,
}

impl HttpWorkspace {
    /// Detect if `dir` (or any ancestor) contains `opencollection.yml`.
    pub fn detect(start: &Path) -> Option<PathBuf> {
        let mut cur = Some(start);
        while let Some(dir) = cur {
            if dir.join(OC_FILE_NAME).is_file() {
                return Some(dir.to_path_buf());
            }
            cur = dir.parent();
        }
        None
    }

    /// Resolve the workspace root for `start`: an ancestor collection, else a
    /// parent directory aggregating child collections, else `None`.
    pub fn resolve(start: &Path) -> Option<PathBuf> {
        if let Some(root) = Self::detect(start) {
            return Some(root);
        }
        if !Self::find_child_collections(start).is_empty() {
            return Some(start.to_path_buf());
        }
        None
    }

    /// Find OpenCollection roots beneath `root` up to `MAX_COLLECTION_SCAN_DEPTH`.
    pub fn find_child_collections(root: &Path) -> Vec<(String, PathBuf)> {
        let mut out = Vec::new();
        Self::scan_collections(root, root, MAX_COLLECTION_SCAN_DEPTH, &mut out);
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    fn scan_collections(root: &Path, dir: &Path, depth: usize, out: &mut Vec<(String, PathBuf)>) {
        if depth == 0 {
            return;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.starts_with('.') || IGNORED_DIRS.contains(&name) {
                continue;
            }
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .components()
                .map(|c| sanitize_folder_segment(&c.as_os_str().to_string_lossy()))
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(FOLDER_SEPARATOR);
            if rel.is_empty() {
                continue;
            }
            if path.join(OC_FILE_NAME).is_file() {
                out.push((rel, path));
                continue;
            }
            Self::scan_collections(root, &path, depth - 1, out);
        }
    }

    pub fn load(root: PathBuf) -> Result<WorkspaceData, String> {
        if !root.is_dir() {
            return Ok(WorkspaceData {
                workspace: Self::empty(root),
                requests: Vec::new(),
                folders: Vec::new(),
                environments: Vec::new(),
            });
        }

        let is_collection = root.join(OC_FILE_NAME).is_file();
        let child_collections = if is_collection {
            Vec::new()
        } else {
            Self::find_child_collections(&root)
        };
        let aggregated = !child_collections.is_empty();
        let default_collection = child_collections.first().map(|(p, _)| p.clone());
        let collection_name = if is_collection {
            fs::read_to_string(root.join(OC_FILE_NAME))
                .ok()
                .and_then(|c| oc_info_name(&c))
                .unwrap_or_else(|| Self::dir_name(&root))
        } else {
            Self::dir_name(&root)
        };

        let mut ws = Self {
            root: root.clone(),
            collection_name,
            file_map: HashMap::new(),
            folder_dirs: HashMap::new(),
            aggregated,
            default_collection,
            env_dirs: HashMap::new(),
        };

        let mut requests = Vec::new();
        let mut folders = Vec::new();
        let mut environments = Vec::new();

        if is_collection {
            ws.scan_envs_root(&root, None, &mut environments);
            ws.scan_dir(&root, None, &mut requests, &mut folders)?;
        } else {
            for (prefix, dir) in &child_collections {
                folders.push(prefix.clone());
                ws.folder_dirs.insert(prefix.clone(), dir.clone());
                ws.scan_envs_root(dir, Some(prefix), &mut environments);
                ws.scan_dir(dir, Some(prefix.clone()), &mut requests, &mut folders)?;
            }
        }
        requests.sort_by(|a, b| a.folder.cmp(&b.folder).then_with(|| a.name.cmp(&b.name)));
        folders.sort();
        folders.dedup();
        environments.sort_by(|a, b| a.name.cmp(&b.name));

        Ok(WorkspaceData {
            workspace: ws,
            requests,
            folders,
            environments,
        })
    }

    fn dir_name(root: &Path) -> String {
        root.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(DEFAULT_REQUEST_NAME)
            .to_string()
    }

    pub fn empty(root: PathBuf) -> Self {
        let collection_name = Self::dir_name(&root);
        Self {
            root,
            collection_name,
            file_map: HashMap::new(),
            folder_dirs: HashMap::new(),
            aggregated: false,
            default_collection: None,
            env_dirs: HashMap::new(),
        }
    }

    /// Display path of the directory containing the current request, with `$HOME`
    /// abbreviated to `~` so it fits in the compact status line.
    pub fn display_dir(folder: &Option<String>, root: &Path) -> String {
        let mut dir = root.to_path_buf();
        if let Some(folder) = folder {
            for seg in folder.split('/').filter(|s| !s.is_empty()) {
                dir.push(seg);
            }
        }
        let raw = dir.to_string_lossy().to_string();
        if let Some(home) = std::env::var_os("HOME")
            && let Some(rest) = raw.strip_prefix(&*home.to_string_lossy())
        {
            return format!("~{rest}");
        }
        raw
    }

    fn scan_dir(
        &mut self,
        dir: &Path,
        rel_folder: Option<String>,
        requests: &mut Vec<HttpRequestSpec>,
        folders: &mut Vec<String>,
    ) -> Result<(), String> {
        let mut entries: Vec<PathBuf> = fs::read_dir(dir)
            .map_err(|e| format!("Failed to read '{}': {e}", dir.display()))?
            .filter_map(|e| e.ok().map(|x| x.path()))
            .collect();
        entries.sort();

        for path in entries {
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.starts_with('.') || IGNORED_DIRS.contains(&name) {
                continue;
            }
            if path.is_dir() {
                if name.eq_ignore_ascii_case(ENV_DIR_NAME) {
                    continue;
                }
                let seg = sanitize_folder_segment(name);
                if seg.is_empty() {
                    continue;
                }
                let next_folder = match &rel_folder {
                    Some(parent) => format!("{parent}/{seg}"),
                    None => seg,
                };
                folders.push(next_folder.clone());
                self.folder_dirs.insert(next_folder.clone(), path.clone());
                self.scan_dir(&path, Some(next_folder), requests, folders)?;
                continue;
            }

            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .unwrap_or_default();
            if ext != "yml" && ext != "yaml" {
                continue;
            }
            if name.eq_ignore_ascii_case(OC_FILE_NAME)
                || name.eq_ignore_ascii_case(FOLDER_FILE_NAME)
            {
                continue;
            }
            let Ok(content) = fs::read_to_string(&path) else {
                continue;
            };
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("req");
            if is_oc_request_file(&content)
                && let Ok(mut spec) = parse_oc_request_yml(&content, stem)
            {
                spec.folder = rel_folder.clone();
                self.file_map
                    .insert((spec.folder.clone(), spec.name.clone()), path);
                requests.push(spec);
            }
        }
        Ok(())
    }

    fn scan_envs_root(
        &mut self,
        root: &Path,
        prefix: Option<&str>,
        environments: &mut Vec<HttpEnvironment>,
    ) {
        let env_dir = root.join(ENV_DIR_NAME);
        if !env_dir.is_dir() {
            return;
        }
        let mut local = Vec::new();
        self.scan_envs(&env_dir, &mut local);
        for mut env in local {
            if let Some(prefix) = prefix {
                env.name = format!("{prefix}{FOLDER_SEPARATOR}{}", env.name);
                self.env_dirs.insert(env.name.clone(), env_dir.clone());
            }
            environments.push(env);
        }
    }

    fn scan_envs(&self, env_dir: &Path, environments: &mut Vec<HttpEnvironment>) {
        let Ok(entries) = fs::read_dir(env_dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .unwrap_or_default();
            if ext != "yml" && ext != "yaml" {
                continue;
            }
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("env");
            let Ok(content) = fs::read_to_string(&path) else {
                continue;
            };
            if let Some(env) = parse_oc_env_yml(&content, stem) {
                environments.push(env);
            }
        }
    }

    fn safe_filename(name: &str) -> String {
        let cleaned: String = name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ' ') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let trimmed = cleaned.trim();
        if trimmed.is_empty() {
            DEFAULT_REQUEST_NAME.to_string()
        } else {
            trimmed.to_string()
        }
    }

    /// Ensure the root is a valid OpenCollection directory before writing files.
    /// An aggregated parent directory must never gain its own `opencollection.yml`.
    fn ensure_collection_marker(&self) -> Result<(), String> {
        let marker = self.root.join(OC_FILE_NAME);
        if self.aggregated || marker.is_file() {
            return Ok(());
        }
        fs::create_dir_all(&self.root)
            .map_err(|e| format!("Failed creating '{}': {e}", self.root.display()))?;
        fs::write(&marker, to_oc_collection_yml(&self.collection_name))
            .map_err(|e| format!("Failed writing '{}': {e}", marker.display()))
    }

    pub fn ensure_folder_dir(&mut self, folder: &str) -> Result<PathBuf, String> {
        self.ensure_collection_marker()?;
        if let Some(dir) = self.folder_dirs.get(folder) {
            fs::create_dir_all(dir)
                .map_err(|e| format!("Failed creating dir '{}': {e}", dir.display()))?;
            return Ok(dir.clone());
        }
        let dir = folder
            .split('/')
            .filter(|s| !s.is_empty())
            .fold(self.root.clone(), |acc, seg| acc.join(seg));
        fs::create_dir_all(&dir)
            .map_err(|e| format!("Failed creating dir '{}': {e}", dir.display()))?;
        let marker = dir.join(FOLDER_FILE_NAME);
        if !marker.exists() {
            let last = folder.rsplit('/').next().unwrap_or(folder);
            let name = crate::modules::http::oc_yaml::yaml_quote(last);
            fs::write(&marker, format!("info:\n  name: {name}\n  type: folder\n"))
                .map_err(|e| format!("Failed writing '{}': {e}", marker.display()))?;
        }
        self.folder_dirs.insert(folder.to_string(), dir.clone());
        Ok(dir)
    }

    pub fn write_request(&mut self, spec: &HttpRequestSpec) -> Result<PathBuf, String> {
        self.ensure_collection_marker()?;
        let folder = match &spec.folder {
            Some(f) if !f.is_empty() => Some(f.clone()),
            _ if self.aggregated => self.default_collection.clone(),
            _ => None,
        };
        let key = (folder.clone(), spec.name.clone());
        let path = if let Some(existing) = self.file_map.get(&key) {
            existing.clone()
        } else {
            let parent = match &folder {
                Some(f) if !f.is_empty() => self.ensure_folder_dir(f)?,
                _ => self.root.clone(),
            };
            parent.join(format!("{}.yml", Self::safe_filename(&spec.name)))
        };

        let content = to_oc_request_yml(spec);
        fs::write(&path, content)
            .map_err(|e| format!("Failed writing '{}': {e}", path.display()))?;
        self.file_map.insert(key, path.clone());
        Ok(path)
    }

    pub fn rename_request(
        &mut self,
        old_folder: &Option<String>,
        old_name: &str,
        spec: &HttpRequestSpec,
    ) -> Result<PathBuf, String> {
        let mut normalized = spec.clone();
        if normalized.folder.as_deref().is_none_or(str::is_empty) && self.aggregated {
            normalized.folder = self.default_collection.clone();
        }
        let old_key = (old_folder.clone(), old_name.to_string());
        if let Some(old_path) = self.file_map.remove(&old_key) {
            let parent = old_path.parent().unwrap_or(&self.root);
            let new_path = parent.join(format!("{}.yml", Self::safe_filename(&normalized.name)));
            if old_path != new_path && old_path.exists() {
                fs::rename(&old_path, &new_path)
                    .map_err(|e| format!("Failed renaming '{}': {e}", old_path.display()))?;
            }
            self.file_map.insert(
                (normalized.folder.clone(), normalized.name.clone()),
                new_path,
            );
        }
        self.write_request(&normalized)
    }

    pub fn delete_request(&mut self, folder: &Option<String>, name: &str) -> Result<(), String> {
        if let Some(path) = self.file_map.remove(&(folder.clone(), name.to_string()))
            && path.exists()
        {
            fs::remove_file(&path)
                .map_err(|e| format!("Failed deleting '{}': {e}", path.display()))?;
        }
        Ok(())
    }

    fn environment_dir(&self, env_name: &str) -> PathBuf {
        self.env_dirs.get(env_name).cloned().unwrap_or_else(|| {
            if self.aggregated {
                self.default_collection
                    .as_ref()
                    .map(|c| self.root.join(c).join(ENV_DIR_NAME))
                    .unwrap_or_else(|| self.root.join(ENV_DIR_NAME))
            } else {
                self.root.join(ENV_DIR_NAME)
            }
        })
    }

    pub fn write_environment(&self, env: &HttpEnvironment) -> Result<(), String> {
        self.ensure_collection_marker()?;
        let env_dir = self.environment_dir(&env.name);
        fs::create_dir_all(&env_dir)
            .map_err(|e| format!("Failed creating environments dir: {e}"))?;
        let local_name = env
            .name
            .rsplit(FOLDER_SEPARATOR)
            .next()
            .unwrap_or(&env.name);
        let path = env_dir.join(format!("{}.yml", Self::safe_filename(local_name)));
        let local_env = HttpEnvironment {
            name: local_name.to_string(),
            vars: env.vars.clone(),
        };
        fs::write(&path, to_oc_env_yml(&local_env))
            .map_err(|e| format!("Failed writing '{}': {e}", path.display()))?;
        Ok(())
    }

    pub fn delete_folder(&mut self, folder: &str) -> Result<(), String> {
        let Some(dir) = self.folder_dirs.remove(folder) else {
            return Ok(());
        };
        self.file_map.retain(|(f, _), _| {
            f.as_deref()
                .is_none_or(|path| path != folder && !path.starts_with(&format!("{folder}/")))
        });
        if dir.exists() {
            fs::remove_dir_all(&dir)
                .map_err(|e| format!("Failed deleting '{}': {e}", dir.display()))?;
        }
        Ok(())
    }

    pub fn delete_environment(&self, env: &HttpEnvironment) -> Result<(), String> {
        let file_name = env
            .name
            .rsplit(FOLDER_SEPARATOR)
            .next()
            .unwrap_or(&env.name);
        let path = self
            .environment_dir(&env.name)
            .join(format!("{}.yml", Self::safe_filename(file_name)));
        if path.exists() {
            fs::remove_file(&path)
                .map_err(|e| format!("Failed deleting '{}': {e}", path.display()))?;
        }
        Ok(())
    }
}

pub fn expand_work_dir(raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix(TILDE_PREFIX)
        && let Some(home) = std::env::var_os("HOME")
    {
        PathBuf::from(home).join(rest)
    } else {
        PathBuf::from(trimmed)
    }
}
