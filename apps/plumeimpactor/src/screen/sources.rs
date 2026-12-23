//! KSign-style dynamic Apps Store powered by configurable AltStore/SideStore JSON repositories.
//!
//! Sources are managed dynamically in Settings → Sources (add, edit URL, enable/disable,
//! test latency, remove, or restore verified open-source defaults).

use std::collections::BTreeSet;

use iced::widget::{button, column, container, pick_list, progress_bar, row, text, text_input};
use iced::{Alignment, Element, Fill, Task, Theme};
use plume_utils::Package;
use rust_i18n::t;

use super::components;
use super::package::format_size;
use crate::appearance;
use crate::sources::{self, Download, Source, SourceApp};
use crate::subscriptions::run_in_background;

/// Rows shown per search view to keep rendering fast for huge libraries.
const MAX_ROWS: usize = 60;

#[derive(Debug, Clone)]
pub enum Message {
    SearchChanged(String),
    SelectSourceFilter(Option<String>),
    SelectCategory(Option<String>),
    ToggleDirectUrl,
    DirectUrlChanged(String),
    DownloadUrl,
    RefreshAll,
    RefreshSource(String),
    SourceLoaded(String, Result<Source, String>),
    SelectAppVersion(String, String),
    Install(String, Download),
    Progress(Option<u8>),
    Downloaded(Result<Package, String>),
    CancelDownload,
    /// Handled by the root: opens Package Options for the downloaded IPA.
    PackageReady(Package),
    /// Handled by the root: jumps straight to Settings → Sources.
    ManageSources,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct VersionChoice {
    version: String,
    label: String,
    download: Download,
}

impl std::fmt::Display for VersionChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.label)
    }
}

struct ActiveDownload {
    name: String,
    percent: Option<u8>,
    _handle: iced::task::Handle,
}

struct RepoEntry {
    url: String,
    label: String,
    state: Option<Result<Source, String>>,
}

pub struct SourcesScreen {
    search: String,
    source_filter: Option<String>,
    category_filter: Option<String>,
    show_direct_url: bool,
    direct_url: String,
    entries: Vec<RepoEntry>,
    selected_versions: std::collections::HashMap<String, String>,
    error: Option<String>,
    download: Option<ActiveDownload>,
}

impl SourcesScreen {
    pub fn new(configs: &[(String, String)]) -> (Self, Task<Message>) {
        let entries: Vec<RepoEntry> = configs
            .iter()
            .map(|(name, url)| RepoEntry {
                url: url.clone(),
                label: name.clone(),
                state: None,
            })
            .collect();
        let tasks: Vec<Task<Message>> = entries.iter().map(|e| Self::load(e.url.clone())).collect();
        (
            Self {
                search: String::new(),
                source_filter: None,
                category_filter: None,
                show_direct_url: false,
                direct_url: String::new(),
                entries,
                selected_versions: std::collections::HashMap::new(),
                error: None,
                download: None,
            },
            Task::batch(tasks),
        )
    }

    fn load(url: String) -> Task<Message> {
        let key = url.clone();
        run_in_background(
            move || async move { sources::fetch(&url).await },
            move |result| Message::SourceLoaded(key, result),
        )
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SearchChanged(search) => self.search = search,
            Message::SelectSourceFilter(filter) => self.source_filter = filter,
            Message::SelectCategory(cat) => self.category_filter = cat,
            Message::ToggleDirectUrl => self.show_direct_url = !self.show_direct_url,
            Message::DirectUrlChanged(url) => self.direct_url = url,
            Message::RefreshAll => {
                self.error = None;
                let tasks: Vec<Task<Message>> = self
                    .entries
                    .iter_mut()
                    .map(|e| {
                        e.state = None;
                        Self::load(e.url.clone())
                    })
                    .collect();
                return Task::batch(tasks);
            }
            Message::RefreshSource(url) => {
                if let Some(entry) = self.entries.iter_mut().find(|e| e.url == url) {
                    entry.state = None;
                    return Self::load(url);
                }
            }
            Message::SourceLoaded(url, result) => {
                if let Some(entry) = self.entries.iter_mut().find(|e| e.url == url) {
                    if let Ok(src) = &result {
                        entry.label = src.name.clone();
                    }
                    entry.state = Some(result);
                }
            }
            Message::SelectAppVersion(app_key, version) => {
                self.selected_versions.insert(app_key, version);
            }
            Message::DownloadUrl => match sources::normalize_url(&self.direct_url) {
                Ok(url) => {
                    let name = url
                        .rsplit('/')
                        .next()
                        .filter(|s| !s.is_empty())
                        .unwrap_or(&url)
                        .to_string();
                    return self.start_download(name, Download { url, sha256: None });
                }
                Err(e) => self.error = Some(e),
            },
            Message::Install(name, download) => return self.start_download(name, download),
            Message::Progress(percent) => {
                if let Some(download) = &mut self.download {
                    download.percent = percent;
                }
            }
            Message::Downloaded(result) => {
                self.download = None;
                match result {
                    Ok(package) => return Task::done(Message::PackageReady(package)),
                    Err(e) => self.error = Some(e),
                }
            }
            Message::CancelDownload => self.download = None,
            // Handled by the root.
            Message::PackageReady(_) | Message::ManageSources => {}
        }
        Task::none()
    }

    fn start_download(&mut self, name: String, download: Download) -> Task<Message> {
        if self.download.is_some() {
            return Task::none();
        }
        self.error = None;

        let (tx, rx) = futures::channel::mpsc::unbounded();
        std::thread::spawn(move || {
            let result = tokio::runtime::Runtime::new()
                .map_err(|e| e.to_string())
                .and_then(|rt| {
                    rt.block_on(sources::download(download, |percent| {
                        tx.unbounded_send(Message::Progress(percent)).is_ok()
                    }))
                });
            if let Err(e) = tx.unbounded_send(Message::Downloaded(result))
                && let Message::Downloaded(Ok(package)) = e.into_inner()
            {
                package.remove_package_stage();
            }
        });
        let (task, handle) = Task::run(rx, |message| message).abortable();
        self.download = Some(ActiveDownload {
            name,
            percent: None,
            _handle: handle.abort_on_drop(),
        });
        task
    }

    pub fn view(&self) -> Element<'_, Message> {
        let mut header_actions: Vec<Element<'_, Message>> = vec![
            button(text("Refresh"))
                .on_press(Message::RefreshAll)
                .style(appearance::s_button)
                .into(),
            button(text("Direct URL"))
                .on_press(Message::ToggleDirectUrl)
                .style(appearance::s_button)
                .into(),
            button(text("Manage Sources"))
                .on_press(Message::ManageSources)
                .style(appearance::p_button)
                .into(),
        ];
        let _ = &mut header_actions;

        let mut body = column![].spacing(appearance::SPACE_L);

        if let Some(download) = &self.download {
            body = body.push(self.view_download(download));
        }

        if let Some(error) = &self.error {
            body = body.push(components::card(components::copyable_error(
                error.clone(),
                appearance::FONT_CAPTION,
            )));
        }

        if self.show_direct_url {
            body = body.push(self.view_direct_url_card());
        }

        if self.entries.is_empty() {
            body = body.push(components::card(components::empty_state(
                appearance::DOWNLOAD,
                "No Apps Store sources enabled".to_string(),
                "Add or enable AltStore / SideStore JSON sources inside Settings → Sources to browse and install IPAs.".to_string(),
                Some(
                    button(text("Open Settings → Sources"))
                        .on_press(Message::ManageSources)
                        .style(appearance::p_button)
                        .into(),
                ),
            )));
        } else {
            body = body.push(self.view_toolbar());
            body = body.push(self.view_catalog());
            body = body.push(self.view_repo_health());
        }

        components::page(
            "Apps Store".to_string(),
            Some("Browse dynamic IPA repositories and download directly into kTool.".to_string()),
            header_actions,
            body.into(),
        )
    }

    fn view_direct_url_card(&self) -> Element<'_, Message> {
        let has_url = !self.direct_url.trim().is_empty();
        components::card(
            column![
                components::field(
                    "Direct HTTPS .ipa URL".to_string(),
                    Some("Press Enter or click Download to fetch and open signing options.".to_string()),
                    row![
                        text_input("https://example.com/app.ipa", &self.direct_url)
                            .on_input(Message::DirectUrlChanged)
                            .on_submit_maybe(has_url.then_some(Message::DownloadUrl))
                            .style(appearance::s_text_input)
                            .padding(appearance::SPACE_S)
                            .width(Fill),
                        button(text(t!("sources_download_ipa")))
                            .on_press_maybe(
                                (has_url && self.download.is_none()).then_some(Message::DownloadUrl)
                            )
                            .style(appearance::p_button),
                    ]
                    .spacing(appearance::SPACE_S)
                    .align_y(Alignment::Center)
                    .into(),
                ),
            ]
            .spacing(appearance::SPACE_S)
            .into(),
        )
    }

    fn view_download<'a>(&'a self, download: &'a ActiveDownload) -> Element<'a, Message> {
        let title = match download.percent {
            Some(percent) => format!("Downloading {} · {percent}%", download.name),
            None => format!("Downloading {}…", download.name),
        };
        components::card(
            column![
                row![
                    text(title)
                        .font(appearance::bold_font())
                        .size(appearance::FONT_BODY)
                        .width(Fill),
                    button(text(t!("cancel")))
                        .on_press(Message::CancelDownload)
                        .style(appearance::s_button),
                ]
                .spacing(appearance::SPACE_M)
                .align_y(Alignment::Center),
                progress_bar(0.0..=100.0, f32::from(download.percent.unwrap_or(0)))
                    .style(appearance::s_progress_bar),
            ]
            .spacing(appearance::SPACE_S)
            .into(),
        )
    }

    fn view_toolbar(&self) -> Element<'_, Message> {
        let search_input = text_input("Search apps, developers, or bundle IDs…", &self.search)
            .on_input(Message::SearchChanged)
            .style(appearance::s_text_input)
            .padding(appearance::SPACE_S)
            .width(Fill);

        // Source filter pills
        let total_apps: usize = self
            .entries
            .iter()
            .filter_map(|e| e.state.as_ref().and_then(|r| r.as_ref().ok()))
            .map(|s| s.apps.len())
            .sum();
        let all_active = self.source_filter.is_none();
        let mut source_row = row![
            filter_pill(
                format!("All ({total_apps})"),
                all_active,
                Message::SelectSourceFilter(None),
            ),
        ]
        .spacing(appearance::SPACE_XS);

        for entry in &self.entries {
            let count = entry
                .state
                .as_ref()
                .and_then(|r| r.as_ref().ok())
                .map(|s| s.apps.len());
            let label = match count {
                Some(n) => format!("{} ({n})", short_label(&entry.label)),
                None if entry.state.is_some() => format!("{} (!)", short_label(&entry.label)),
                None => format!("{} (…)", short_label(&entry.label)),
            };
            let active = self.source_filter.as_deref() == Some(entry.url.as_str());
            source_row = source_row.push(filter_pill(
                label,
                active,
                Message::SelectSourceFilter(Some(entry.url.clone())),
            ));
        }

        // Dynamic categories collected across loaded repos
        let mut categories = BTreeSet::new();
        for entry in &self.entries {
            if let Some(Ok(src)) = &entry.state {
                for app in &src.apps {
                    if let Some(cat) = &app.category {
                        categories.insert(cat.to_lowercase());
                    }
                }
            }
        }

        let mut toolbar =
            column![search_input, source_row.wrap()].spacing(appearance::SPACE_S);
        if !categories.is_empty() {
            let mut cat_row = row![
                filter_pill(
                    "All Categories".to_string(),
                    self.category_filter.is_none(),
                    Message::SelectCategory(None),
                ),
            ]
            .spacing(appearance::SPACE_XS);
            for cat in categories.into_iter().take(8) {
                let active = self.category_filter.as_deref() == Some(cat.as_str());
                let title = title_case(&cat);
                cat_row = cat_row.push(filter_pill(
                    title,
                    active,
                    Message::SelectCategory(Some(cat)),
                ));
            }
            toolbar = toolbar.push(cat_row.wrap());
        }

        toolbar.into()
    }

    fn view_catalog(&self) -> Element<'_, Message> {
        let q = self.search.trim().to_lowercase();
        let loading_any = self.entries.iter().any(|e| e.state.is_none());

        let mut items: Vec<(&RepoEntry, &SourceApp)> = Vec::new();
        for entry in &self.entries {
            if let Some(filter) = &self.source_filter
                && filter != &entry.url
            {
                continue;
            }
            let Some(Ok(src)) = &entry.state else {
                continue;
            };
            for app in &src.apps {
                if let Some(cat_f) = &self.category_filter {
                    let matches_cat = app
                        .category
                        .as_deref()
                        .is_some_and(|c| c.eq_ignore_ascii_case(cat_f));
                    if !matches_cat {
                        continue;
                    }
                }
                if !q.is_empty() {
                    let haystack = format!(
                        "{} {} {} {} {}",
                        app.name,
                        app.developer.as_deref().unwrap_or(""),
                        app.bundle_identifier.as_deref().unwrap_or(""),
                        app.subtitle.as_deref().unwrap_or(""),
                        app.description.as_deref().unwrap_or(""),
                    )
                    .to_lowercase();
                    if !haystack.contains(&q) {
                        continue;
                    }
                }
                items.push((entry, app));
            }
        }

        if items.is_empty() {
            let msg = if loading_any {
                "Fetching apps from your configured repositories…".to_string()
            } else {
                "No matching apps found. Try clearing filters or refreshing sources.".to_string()
            };
            return components::card(
                container(
                    text(msg)
                        .size(appearance::FONT_BODY)
                        .style(|t: &Theme| text::Style {
                            color: Some(appearance::muted_text(t)),
                        }),
                )
                .width(Fill)
                .padding(appearance::SPACE_L)
                .into(),
            );
        }

        let total_matches = items.len();
        let mut rows: Vec<Element<'_, Message>> = items
            .into_iter()
            .take(MAX_ROWS)
            .map(|(entry, app)| self.view_app_row(entry, app))
            .collect();

        if total_matches > MAX_ROWS {
            rows.push(
                text(format!(
                    "+ {} more app(s) — refine your search or pick a source to see more.",
                    total_matches - MAX_ROWS
                ))
                .size(appearance::FONT_CAPTION)
                .style(|t: &Theme| text::Style {
                    color: Some(appearance::muted_text(t)),
                })
                .into(),
            );
        }

        components::card(components::list(rows))
    }

    fn view_app_row<'a>(&'a self, entry: &'a RepoEntry, app: &'a SourceApp) -> Element<'a, Message> {
        let app_key = format!(
            "{}::{}",
            entry.url,
            app.bundle_identifier.as_deref().unwrap_or(&app.name)
        );

        let selected_version = self.selected_versions.get(&app_key);
        let chosen_download = if !app.versions.is_empty() {
            selected_version
                .and_then(|v| app.versions.iter().find(|item| &item.version == v))
                .unwrap_or(&app.versions[0])
                .download
                .clone()
        } else {
            app.download.clone()
        };

        let mut meta_parts: Vec<String> = Vec::new();
        if let Some(dev) = &app.developer {
            meta_parts.push(dev.clone());
        }
        if let Some(ver) = &app.version {
            meta_parts.push(format!("v{ver}"));
        }
        if let Some(size) = app.size {
            meta_parts.push(format_size(size));
        }
        meta_parts.push(short_label(&entry.label));

        let mut left = column![
            row![
                text(app.name.clone())
                    .font(appearance::bold_font())
                    .size(appearance::FONT_BODY),
                components::status_pill(
                    components::StatusKind::Neutral,
                    app.category
                        .as_deref()
                        .map(title_case)
                        .unwrap_or_else(|| "App".to_string()),
                ),
            ]
            .spacing(appearance::SPACE_S)
            .align_y(Alignment::Center),
            text(meta_parts.join(" · "))
                .size(appearance::FONT_CAPTION)
                .style(|t: &Theme| text::Style {
                    color: Some(appearance::muted_text(t)),
                }),
        ]
        .spacing(2)
        .width(Fill);

        if let Some(desc) = app.subtitle.as_deref().or(app.description.as_deref()) {
            let snippet: String = desc.lines().next().unwrap_or("").chars().take(120).collect();
            if !snippet.is_empty() {
                left = left.push(
                    text(snippet)
                        .size(appearance::FONT_CAPTION)
                        .style(|t: &Theme| text::Style {
                            color: Some(appearance::muted_text(t).scale_alpha(0.9)),
                        }),
                );
            }
        }

        let mut right = row![].spacing(appearance::SPACE_S).align_y(Alignment::Center);
        if app.versions.len() > 1 {
            let choices: Vec<VersionChoice> = app
                .versions
                .iter()
                .take(10)
                .map(|v| VersionChoice {
                    version: v.version.clone(),
                    label: format!("v{}", v.version),
                    download: v.download.clone(),
                })
                .collect();
            let current = selected_version
                .and_then(|sel| choices.iter().find(|c| &c.version == sel).cloned())
                .or_else(|| choices.first().cloned());
            let key_owned = app_key.clone();
            right = right.push(
                pick_list(choices, current, move |c: VersionChoice| {
                    Message::SelectAppVersion(key_owned.clone(), c.version)
                })
                .style(appearance::s_pick_list),
            );
        }

        let get_btn = button(text("Get"))
            .on_press_maybe(self.download.is_none().then(|| {
                Message::Install(app.name.clone(), chosen_download)
            }))
            .padding([appearance::SPACE_S, appearance::SPACE_L])
            .style(appearance::p_button);
        right = right.push(get_btn);

        row![left, right]
            .spacing(appearance::SPACE_M)
            .align_y(Alignment::Center)
            .width(Fill)
            .into()
    }

    fn view_repo_health(&self) -> Element<'_, Message> {
        let rows: Vec<Element<'_, Message>> = self
            .entries
            .iter()
            .map(|entry| {
                let (kind, status_label) = match &entry.state {
                    None => (components::StatusKind::Info, "Loading…".to_string()),
                    Some(Ok(src)) => (
                        components::StatusKind::Ok,
                        format!("{} app(s)", src.apps.len()),
                    ),
                    Some(Err(_)) => (components::StatusKind::Danger, "Offline".to_string()),
                };
                let reload = button(text("Reload"))
                    .on_press(Message::RefreshSource(entry.url.clone()))
                    .style(appearance::s_button);
                row![
                    column![
                        text(entry.label.clone()).size(appearance::FONT_BODY),
                        text(entry.url.clone())
                            .size(appearance::FONT_CAPTION)
                            .font(appearance::mono_font())
                            .style(|t: &Theme| text::Style {
                                color: Some(appearance::muted_text(t)),
                            }),
                    ]
                    .spacing(2)
                    .width(Fill),
                    components::status_pill(kind, status_label),
                    reload,
                ]
                .spacing(appearance::SPACE_S)
                .align_y(Alignment::Center)
                .into()
            })
            .collect();

        components::section(
            "Connected Sources".to_string(),
            components::card(components::list(rows)),
        )
    }
}

fn filter_pill<'a>(label: String, active: bool, on_press: Message) -> Element<'a, Message> {
    button(text(label).size(appearance::FONT_CAPTION))
        .on_press(on_press)
        .padding([4, 10])
        .style(if active {
            appearance::p_button
        } else {
            appearance::s_button
        })
        .into()
}

fn short_label(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.chars().count() <= 22 {
        trimmed.to_string()
    } else {
        let mut s: String = trimmed.chars().take(21).collect();
        s.push('…');
        s
    }
}

fn title_case(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}
