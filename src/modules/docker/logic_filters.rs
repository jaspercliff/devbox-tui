use super::*;

impl DockerModule {
    pub fn new(tx: &mpsc::UnboundedSender<Action>) -> Self {
        let connections = discover_connections();
        let active_connection = connections
            .first()
            .map(|c| c.name.clone())
            .unwrap_or_else(|| DEFAULT_CONTEXT_NAME.to_string());
        let client = connections
            .first()
            .and_then(|spec| DockerClient::connect_to_sync(spec).ok());
        let mut module = Self {
            client,
            connected: false,
            connections,
            active_connection,
            failed_connections: HashSet::new(),
            sub_tab: DockerSubTab::Containers,
            detail_tab: DetailTab::Logs,
            focus: FocusPane::List,
            containers: Vec::new(),
            container_table_state: TableState::default(),
            images: Vec::new(),
            image_table_state: TableState::default(),
            networks: Vec::new(),
            network_table_state: TableState::default(),
            volumes: Vec::new(),
            volume_table_state: TableState::default(),
            compose_table_state: TableState::default(),
            compose_logs: VecDeque::with_capacity(MAX_COMPOSE_LOG_LINES),
            compose_log_scroll: 0,
            compose_log_follow: true,
            active_compose_project: None,
            compose_log_cancel: None,
            group_by_compose: false,
            collapsed_compose_projects: HashSet::new(),
            known_compose_projects: HashSet::new(),
            auto_refresh_ticks: 0,
            filter_mode: false,
            filter_text: String::new(),
            logs: VecDeque::with_capacity(MAX_LOG_LINES),
            log_scroll: 0,
            auto_follow: true,
            active_log_container: None,
            log_cancel: None,
            inspect_detail: None,
            inspect_scroll: 0,
            stats: None,
            stats_error: None,
            cpu_history: Vec::new(),
            mem_history: Vec::new(),
            stats_cancel: None,
            image_detail: None,
            image_detail_error: None,
            active_image_id: None,
            pull_status: None,
            pull_image: None,
            pull_cancel: None,
            log_search: String::new(),
            log_search_mode: false,
            log_match_pos: None,
            file_browser: None,
            file_browser_request: 0,
            modal: DockerModal::None,
            ai_viewer: None,
            ai_seq: 0,
            pending_exec: None,
            confirm_modal: None,
            pending_g: false,
            pending_d: false,
            pending_ctrl_w: false,
            pending_toggle: None,
            restore_container_id: None,
            restore_connection: None,
        };

        module.refresh_all(tx);
        module
    }

    /// Restore the persisted UI session (selected container, sub-tab, grouping).
    pub fn restore_session(
        &mut self,
        container_id: Option<String>,
        sub_tab: Option<&str>,
        group_compose: bool,
        connection: Option<&str>,
    ) {
        self.restore_container_id = container_id;
        self.group_by_compose = group_compose;
        if let Some(key) = sub_tab {
            self.sub_tab = match key {
                "images" => DockerSubTab::Images,
                "networks" => DockerSubTab::Networks,
                "volumes" => DockerSubTab::Volumes,
                "compose" => DockerSubTab::Compose,
                _ => DockerSubTab::Containers,
            };
        }
        if let Some(name) = connection
            && let Some(spec) = find_connection(&self.connections, name)
            && connection_is_available(&spec)
        {
            self.restore_connection = Some(name.to_string());
            self.active_connection = name.to_string();
            self.client = DockerClient::connect_to_sync(&spec).ok();
        }
    }

    pub fn session_container_id(&self) -> Option<String> {
        self.selected_container().map(|c| c.id.clone())
    }

    /// Restore collapsed directory names from the persisted UI session.
    pub fn restore_collapsed_projects(&mut self, names: Vec<String>) {
        self.collapsed_compose_projects = names.into_iter().collect();
    }

    pub fn collapsed_projects_snapshot(&self) -> Vec<String> {
        let mut names: Vec<String> = self.collapsed_compose_projects.iter().cloned().collect();
        names.sort();
        names
    }

    pub(super) fn is_tree_mode(&self) -> bool {
        self.group_by_compose && self.sub_tab == DockerSubTab::Containers
    }

    pub fn container_tree_rows(&self) -> Vec<ContainerTreeRow> {
        build_container_tree(
            &self.filtered_containers(),
            &self.collapsed_compose_projects,
            &self.known_compose_projects,
        )
    }

    /// Remember projects seen so their directory rows survive `compose down`.
    pub(super) fn remember_compose_projects(&mut self) {
        for container in &self.containers {
            if let Some(project) = container.compose_project.as_deref()
                && !project.is_empty()
            {
                self.known_compose_projects.insert(project.to_string());
            }
        }
    }

    /// Stable identity for the current container-list row (survives refreshes).
    pub(super) fn container_selection_key(&self) -> Option<ContainerSelectionKey> {
        let index = self.container_table_state.selected()?;
        if self.is_tree_mode() {
            let list = self.filtered_containers();
            match self.container_tree_rows().get(index)? {
                ContainerTreeRow::Group { name, .. } => {
                    Some(ContainerSelectionKey::Group(name.clone()))
                }
                ContainerTreeRow::Container(pos) => list
                    .get(*pos)
                    .map(|c| ContainerSelectionKey::Container(c.id.clone())),
            }
        } else {
            self.filtered_containers()
                .get(index)
                .map(|c| ContainerSelectionKey::Container(c.id.clone()))
        }
    }

    /// Restore selection by identity, falling back to the first row.
    pub(super) fn select_container_by_key(&mut self, key: Option<ContainerSelectionKey>) {
        if self.is_tree_mode() {
            let rows = self.container_tree_rows();
            let list = self.filtered_containers();
            let pos = key
                .and_then(|key| {
                    rows.iter().position(|row| match (row, &key) {
                        (ContainerTreeRow::Group { name, .. }, ContainerSelectionKey::Group(n)) => {
                            name == n
                        }
                        (
                            ContainerTreeRow::Container(index),
                            ContainerSelectionKey::Container(id),
                        ) => list.get(*index).is_some_and(|c| &c.id == id),
                        _ => false,
                    })
                })
                .unwrap_or(0);
            self.container_table_state.select(if rows.is_empty() {
                None
            } else {
                Some(pos.min(rows.len() - 1))
            });
        } else {
            let list = self.filtered_containers();
            let pos = key
                .and_then(|key| match key {
                    ContainerSelectionKey::Container(id) => list.iter().position(|c| c.id == id),
                    ContainerSelectionKey::Group(_) => None,
                })
                .unwrap_or(0);
            self.container_table_state.select(if list.is_empty() {
                None
            } else {
                Some(pos.min(list.len() - 1))
            });
        }
    }

    /// Toggle collapse state of the directory at a visible tree row index.
    pub(super) fn toggle_tree_group(&mut self, index: usize, tx: &mpsc::UnboundedSender<Action>) {
        let Some(name) = self
            .container_tree_rows()
            .get(index)
            .and_then(ContainerTreeRow::group_name)
            .map(str::to_string)
        else {
            return;
        };
        if !self.collapsed_compose_projects.remove(&name) {
            self.collapsed_compose_projects.insert(name.clone());
        }
        self.select_container_by_key(Some(ContainerSelectionKey::Group(name)));
        self.on_container_selected(tx);
    }

    pub fn sub_tab_key(&self) -> &'static str {
        match self.sub_tab {
            DockerSubTab::Containers => "containers",
            DockerSubTab::Images => "images",
            DockerSubTab::Networks => "networks",
            DockerSubTab::Volumes => "volumes",
            DockerSubTab::Compose => "compose",
        }
    }

    pub fn compose_projects(&self) -> Vec<ComposeProject> {
        let mut projects = discover_compose_projects(&self.containers);
        let q = self.filter_text.trim().to_lowercase();
        if !q.is_empty() {
            projects.retain(|p| {
                p.name.to_lowercase().contains(&q)
                    || p.services.iter().any(|s| s.to_lowercase().contains(&q))
                    || p.containers
                        .iter()
                        .any(|c| c.name.to_lowercase().contains(&q))
            });
        }
        projects
    }

    pub fn selected_compose_project(&self) -> Option<ComposeProject> {
        let list = self.compose_projects();
        let idx = self.compose_table_state.selected()?;
        list.get(idx).cloned()
    }

    pub fn filtered_containers(&self) -> Vec<&ContainerItem> {
        let q = self.filter_text.trim().to_lowercase();
        let mut items: Vec<&ContainerItem> = self
            .containers
            .iter()
            .filter(|c| {
                q.is_empty()
                    || c.name.to_lowercase().contains(&q)
                    || c.image.to_lowercase().contains(&q)
                    || c.short_id.to_lowercase().contains(&q)
                    || c.compose_project
                        .as_deref()
                        .is_some_and(|p| p.to_lowercase().contains(&q))
                    || c.compose_service
                        .as_deref()
                        .is_some_and(|svc| svc.to_lowercase().contains(&q))
            })
            .collect();
        if self.group_by_compose {
            items.sort_by(|a, b| {
                let pa = a
                    .compose_project
                    .as_deref()
                    .unwrap_or("~standalone")
                    .to_lowercase();
                let pb = b
                    .compose_project
                    .as_deref()
                    .unwrap_or("~standalone")
                    .to_lowercase();
                pa.cmp(&pb).then_with(|| a.name.cmp(&b.name))
            });
        }
        items
    }

    pub fn compose_project_count(&self) -> usize {
        let mut projects: Vec<&str> = self
            .containers
            .iter()
            .filter_map(|c| c.compose_project.as_deref())
            .collect();
        projects.sort_unstable();
        projects.dedup();
        projects.len()
    }

    pub fn filtered_networks(&self) -> Vec<&NetworkItem> {
        let q = self.filter_text.trim().to_lowercase();
        self.networks
            .iter()
            .filter(|n| {
                q.is_empty()
                    || n.name.to_lowercase().contains(&q)
                    || n.driver.to_lowercase().contains(&q)
                    || n.short_id.to_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn filtered_volumes(&self) -> Vec<&VolumeItem> {
        let q = self.filter_text.trim().to_lowercase();
        self.volumes
            .iter()
            .filter(|v| {
                q.is_empty()
                    || v.name.to_lowercase().contains(&q)
                    || v.driver.to_lowercase().contains(&q)
            })
            .collect()
    }

    pub(super) fn selected_network(&self) -> Option<&NetworkItem> {
        let list = self.filtered_networks();
        let idx = self.network_table_state.selected()?;
        list.get(idx).copied()
    }

    pub(super) fn selected_volume(&self) -> Option<&VolumeItem> {
        let list = self.filtered_volumes();
        let idx = self.volume_table_state.selected()?;
        list.get(idx).copied()
    }

    pub fn filtered_images(&self) -> Vec<&ImageItem> {
        let q = self.filter_text.trim().to_lowercase();
        if q.is_empty() {
            self.images.iter().collect()
        } else {
            self.images
                .iter()
                .filter(|i| {
                    i.repo_tags.to_lowercase().contains(&q)
                        || i.short_id.to_lowercase().contains(&q)
                })
                .collect()
        }
    }

    pub(super) fn selected_container(&self) -> Option<&ContainerItem> {
        let list = self.filtered_containers();
        let idx = self.container_table_state.selected()?;
        if self.is_tree_mode() {
            match self.container_tree_rows().get(idx) {
                Some(ContainerTreeRow::Container(pos)) => list.get(*pos).copied(),
                _ => None,
            }
        } else {
            list.get(idx).copied()
        }
    }

    pub(super) fn selected_image(&self) -> Option<&ImageItem> {
        let list = self.filtered_images();
        let idx = self.image_table_state.selected()?;
        list.get(idx).copied()
    }
}
