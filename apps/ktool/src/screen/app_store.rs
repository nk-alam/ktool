//! Dynamic Apps Store: real app icons, cross-repo deduplication, rich details modal,
//! responsive 1/2/3-column card grid, source & category filters, and direct HTTPS downloads.

use std::collections::{BTreeSet, HashMap, HashSet};

use iced::widget::{
    button, column, container, image, pick_list, progress_bar, row, scrollable, stack, text,
    text_input,
};
use iced::{Alignment, Color, ContentFit, Element, Fill, Length, Task, Theme};
use ktool_utils::Package;
use rust_i18n::t;

use super::components;
use crate::appearance::{self, Icon};
use crate::icon_cache;
use crate::sources::{self, Download, Source, SourceApp};

const MAX_CARDS: usize = 120;

#[derive(Debug, Clone)]
pub enum Message {
    SearchChanged(String),
    ClearSearch,
    SelectSourceFilter(Option<String>),
    SelectCategory(Option<String>),
    ToggleDirectUrl,
    DirectUrlChanged(String),
    DownloadUrl,
    RefreshAll,
    RefreshSource(String),
    SourceLoaded(String, Result<Source, String>),
    IconLoaded(String, Option<image::Handle>),
    SelectAppVersion(String, String),
    OpenDetails(String),
    CloseDetails,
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
    label: String,
    url: String,
    state: Option<Result<Source, String>>,
}

struct DisplayItem<'a> {
    key: String,
    entry: &'a RepoEntry,
    app: &'a SourceApp,
    repo_count: usize,
}

pub struct AppStoreScreen {
    entries: Vec<RepoEntry>,
    icons: HashMap<String, Option<image::Handle>>,
    icons_in_flight: HashSet<String>,
    search: String,
    source_filter: Option<String>,
    category_filter: Option<String>,
    show_direct_url: bool,
    direct_url: String,
    selected_versions: HashMap<String, String>,
    details_key: Option<String>,
    download: Option<ActiveDownload>,
    error: Option<String>,
}

impl AppStoreScreen {
    /// Creates the screen from enabled `(name, url)` source configs and immediately starts fetching.
    pub fn new(configs: &[(String, String)]) -> (Self, Task<Message>) {
        let mut entries = Vec::new();
        let mut tasks = Vec::new();
        for (name, url) in configs {
            if sources::normalize_url(url).is_ok() {
                entries.push(RepoEntry {
                    label: name.clone(),
                    url: url.clone(),
                    state: None,
                });
                tasks.push(fetch_task(url.clone()));
            }
        }
        (
            Self {
                entries,
                icons: HashMap::new(),
                icons_in_flight: HashSet::new(),
                search: String::new(),
                source_filter: None,
                category_filter: None,
                show_direct_url: false,
                direct_url: String::new(),
                selected_versions: HashMap::new(),
                details_key: None,
                download: None,
                error: None,
            },
            Task::batch(tasks),
        )
    }

    pub fn is_loading(&self) -> bool {
        self.download.is_some()
            || self.entries.iter().any(|e| e.state.is_none())
            || !self.icons_in_flight.is_empty()
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SearchChanged(v) => self.search = v,
            Message::ClearSearch => self.search.clear(),
            Message::SelectSourceFilter(filter) => {
                self.source_filter = filter;
                self.details_key = None;
            }
            Message::SelectCategory(cat) => self.category_filter = cat,
            Message::ToggleDirectUrl => self.show_direct_url = !self.show_direct_url,
            Message::DirectUrlChanged(v) => {
                self.direct_url = v;
                self.error = None;
            }
            Message::DownloadUrl => {
                match sources::normalize_url(&self.direct_url) {
                    Ok(url) => {
                        let name = url
                            .rsplit('/')
                            .next()
                            .filter(|s| !s.is_empty())
                            .unwrap_or("app.ipa")
                            .to_string();
                        return self.start_download(name, Download { url, sha256: None });
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            Message::RefreshAll => {
                self.error = None;
                let mut tasks = Vec::new();
                for entry in &mut self.entries {
                    entry.state = None;
                    tasks.push(fetch_task(entry.url.clone()));
                }
                return Task::batch(tasks);
            }
            Message::RefreshSource(url) => {
                if let Some(entry) = self.entries.iter_mut().find(|e| e.url == url) {
                    entry.state = None;
                    return fetch_task(url);
                }
            }
            Message::SourceLoaded(url, result) => {
                let mut icon_tasks: Vec<Task<Message>> = Vec::new();
                if let Some(entry) = self.entries.iter_mut().find(|e| e.url == url) {
                    if let Ok(src) = &result {
                        if !src.name.trim().is_empty() && entry.label == entry.url {
                            entry.label = src.name.clone();
                        }
                        for app in &src.apps {
                            if let Some(icon_url) = &app.icon_url
                                && !self.icons.contains_key(icon_url)
                                && self.icons_in_flight.insert(icon_url.clone())
                            {
                                let u = icon_url.clone();
                                icon_tasks.push(Task::perform(
                                    icon_cache::load_or_fetch(u.clone()),
                                    move |handle| Message::IconLoaded(u, handle),
                                ));
                            }
                        }
                    }
                    entry.state = Some(result);
                }
                if !icon_tasks.is_empty() {
                    return Task::batch(icon_tasks);
                }
            }
            Message::IconLoaded(url, handle) => {
                self.icons_in_flight.remove(&url);
                self.icons.insert(url, handle);
            }
            Message::SelectAppVersion(app_key, version) => {
                self.selected_versions.insert(app_key, version);
            }
            Message::OpenDetails(key) => self.details_key = Some(key),
            Message::CloseDetails => self.details_key = None,
            Message::Install(name, download) => {
                self.details_key = None;
                return self.start_download(name, download);
            }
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
            Message::PackageReady(_) | Message::ManageSources => {}
        }
        Task::none()
    }

    fn start_download(&mut self, name: String, download: Download) -> Task<Message> {
        if self.download.is_some() {
            return Task::none();
        }
        self.error = None;
        let (tx, rx) = iced::futures::channel::mpsc::unbounded();
        std::thread::spawn(move || {
            let result = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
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

    fn collect_items(&self) -> Vec<DisplayItem<'_>> {
        let mut out: Vec<DisplayItem<'_>> = Vec::new();
        let mut index_by_dedup: HashMap<String, usize> = HashMap::new();
        let dedup_global = self.source_filter.is_none();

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
                let key = format!(
                    "{}::{}",
                    entry.url,
                    app.bundle_identifier.as_deref().unwrap_or(&app.name)
                );
                if dedup_global {
                    let dedup_id = app
                        .bundle_identifier
                        .as_deref()
                        .map(|b| format!("b:{}", b.to_lowercase()))
                        .unwrap_or_else(|| format!("n:{}", app.name.trim().to_lowercase()));
                    if let Some(&idx) = index_by_dedup.get(&dedup_id) {
                        out[idx].repo_count += 1;
                        continue;
                    }
                    index_by_dedup.insert(dedup_id, out.len());
                }
                out.push(DisplayItem {
                    key,
                    entry,
                    app,
                    repo_count: 1,
                });
            }
        }
        out
    }

    pub fn view(
        &self,
        layout: appearance::LayoutMode,
        spin_angle: f32,
        pulse_phase: f32,
    ) -> Element<'_, Message> {
        let refreshing = self.entries.iter().any(|e| e.state.is_none());
        let refresh_icon: Element<'_, Message> = if refreshing {
            appearance::svg_icon_spin(Icon::Refresh, 14.0, spin_angle, appearance::primary_text)
                .into()
        } else {
            appearance::svg_icon(Icon::Refresh, 14.0).into()
        };

        let header_actions: Vec<Element<'_, Message>> = vec![
            button(
                row![refresh_icon, text("Refresh").size(appearance::FONT_BODY)]
                    .spacing(appearance::SPACE_S)
                    .align_y(Alignment::Center),
            )
            .on_press(Message::RefreshAll)
            .style(appearance::s_button)
            .into(),
            button(appearance::icon_label(Icon::Globe, "Direct URL", 14.0))
                .on_press(Message::ToggleDirectUrl)
                .style(appearance::s_button)
                .into(),
            button(appearance::icon_label_light(
                Icon::Sliders,
                "Manage Sources",
                14.0,
            ))
            .on_press(Message::ManageSources)
            .style(appearance::p_button)
            .into(),
        ];

        let all_items = self.collect_items();
        let total_unique = all_items.len();

        let mut body = column![].spacing(appearance::SPACE_L);

        if let Some(download) = &self.download {
            body = body.push(self.view_download(download, spin_angle));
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
                Icon::Store,
                "No Apps Store sources enabled".to_string(),
                "Add or enable AltStore / SideStore JSON sources inside Settings → Sources to browse and install IPAs.".to_string(),
                Some(
                    button(appearance::icon_label_light(
                        Icon::Sliders,
                        "Open Settings → Sources",
                        14.0,
                    ))
                    .on_press(Message::ManageSources)
                    .style(appearance::p_button)
                    .into(),
                ),
            )));
        } else {
            body = body.push(self.view_toolbar(total_unique, refreshing, pulse_phase));
            body = body.push(self.view_catalog(&all_items, layout, spin_angle));
            body = body.push(self.view_repo_health(spin_angle));
        }

        let subtitle = if refreshing {
            format!(
                "Syncing {} repositories… ({total_unique} unique apps loaded)",
                self.entries.len()
            )
        } else {
            format!(
                "{total_unique} unique apps across {} verified HTTPS repositories · click any card for details.",
                self.entries.len()
            )
        };

        let page = components::page_with_max(
            "Apps Store".to_string(),
            Some(subtitle),
            header_actions,
            body.into(),
            layout.content_max_width(),
        );

        if let Some(details_key) = &self.details_key
            && let Some(item) = all_items.iter().find(|it| &it.key == details_key)
        {
            return stack![
                page,
                self.view_details_modal(item.app, item.entry, item.key.clone(), spin_angle)
            ]
            .into();
        }

        page
    }

    fn view_direct_url_card(&self) -> Element<'_, Message> {
        let has_url = !self.direct_url.trim().is_empty();
        components::card(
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
                    button(appearance::icon_label_light(
                        Icon::Download,
                        t!("sources_download_ipa").to_string(),
                        14.0,
                    ))
                    .on_press_maybe(
                        (has_url && self.download.is_none()).then_some(Message::DownloadUrl)
                    )
                    .style(appearance::p_button),
                ]
                .spacing(appearance::SPACE_S)
                .align_y(Alignment::Center)
                .into(),
            ),
        )
    }

    fn view_download<'a>(
        &'a self,
        download: &'a ActiveDownload,
        spin_angle: f32,
    ) -> Element<'a, Message> {
        let title = match download.percent {
            Some(percent) => format!("Downloading {} · {percent}%", download.name),
            None => format!("Downloading {}…", download.name),
        };
        components::card(
            column![
                row![
                    appearance::svg_icon_spin(
                        Icon::Loader,
                        16.0,
                        spin_angle,
                        appearance::primary_text,
                    ),
                    text(title)
                        .font(appearance::bold_font())
                        .size(appearance::FONT_BODY)
                        .width(Fill),
                    button(text(t!("cancel")))
                        .on_press(Message::CancelDownload)
                        .style(appearance::s_button),
                ]
                .spacing(appearance::SPACE_S)
                .align_y(Alignment::Center),
                progress_bar(0.0..=100.0, f32::from(download.percent.unwrap_or(0)))
                    .girth(6.0)
                    .style(appearance::s_progress_bar),
            ]
            .spacing(appearance::SPACE_S)
            .into(),
        )
    }

    fn view_toolbar(
        &self,
        total_unique: usize,
        refreshing: bool,
        pulse_phase: f32,
    ) -> Element<'_, Message> {
        let mut search_bar_row = row![
            appearance::svg_icon_themed(Icon::Search, 15.0, appearance::muted_text),
            text_input("Search apps, developers, or bundle IDs…", &self.search)
                .on_input(Message::SearchChanged)
                .padding(iced::Padding::ZERO.vertical(appearance::SPACE_XS))
                .style(|t: &Theme, _s| text_input::Style {
                    background: iced::Background::Color(Color::TRANSPARENT),
                    border: iced::Border::default(),
                    icon: appearance::muted_text(t),
                    placeholder: t.palette().text.scale_alpha(0.45),
                    value: t.palette().text,
                    selection: t.palette().primary.scale_alpha(0.35),
                })
                .width(Fill),
        ]
        .spacing(appearance::SPACE_S)
        .align_y(Alignment::Center);

        if !self.search.is_empty() {
            search_bar_row = search_bar_row.push(
                button(appearance::svg_icon_themed(
                    Icon::X,
                    14.0,
                    appearance::muted_text,
                ))
                .padding(4)
                .on_press(Message::ClearSearch)
                .style(appearance::ghost_button),
            );
        }
        if refreshing {
            search_bar_row = search_bar_row.push(components::pulse_dot(
                8.0,
                pulse_phase,
                appearance::primary_text,
            ));
        }

        let search_box = container(search_bar_row)
            .width(Fill)
            .padding([appearance::SPACE_XS + 2.0, appearance::SPACE_M])
            .style(|t: &Theme| container::Style {
                background: Some(iced::Background::Color(appearance::surface_card(t))),
                border: iced::Border {
                    width: 1.0,
                    color: appearance::border_color(t),
                    radius: appearance::RADIUS_M.into(),
                },
                ..Default::default()
            });

        // Source chips (soft tinted active state — won't compete with primary Get / Manage Sources buttons)
        let mut source_row = row![chip_pill(
            format!("All ({total_unique})"),
            self.source_filter.is_none(),
            Message::SelectSourceFilter(None),
        )]
        .spacing(appearance::SPACE_XS);

        for entry in &self.entries {
            let count = entry
                .state
                .as_ref()
                .and_then(|r| r.as_ref().ok())
                .map(|s| s.apps.len());
            let label = match count {
                Some(n) => format!("{} · {n}", short_label(&entry.label, 24)),
                None if entry.state.is_some() => format!("{} · !", short_label(&entry.label, 24)),
                None => format!("{} · …", short_label(&entry.label, 24)),
            };
            let active = self.source_filter.as_deref() == Some(entry.url.as_str());
            source_row = source_row.push(chip_pill(
                label,
                active,
                Message::SelectSourceFilter(Some(entry.url.clone())),
            ));
        }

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

        let mut toolbar = column![search_box, source_row.wrap()].spacing(appearance::SPACE_S);
        if !categories.is_empty() {
            let mut cat_row = row![chip_pill(
                "All Categories".to_string(),
                self.category_filter.is_none(),
                Message::SelectCategory(None),
            )]
            .spacing(appearance::SPACE_XS);
            for cat in categories.into_iter().take(10) {
                let active = self.category_filter.as_deref() == Some(cat.as_str());
                cat_row = cat_row.push(chip_pill(
                    title_case(&cat),
                    active,
                    Message::SelectCategory(Some(cat)),
                ));
            }
            toolbar = toolbar.push(cat_row.wrap());
        }

        toolbar.into()
    }

    fn view_catalog<'a>(
        &'a self,
        all_items: &[DisplayItem<'a>],
        layout: appearance::LayoutMode,
        spin_angle: f32,
    ) -> Element<'a, Message> {
        let q = self.search.trim().to_lowercase();
        let loading_any = self.entries.iter().any(|e| e.state.is_none());

        let filtered: Vec<&DisplayItem<'a>> = all_items
            .iter()
            .filter(|item| {
                if let Some(cat_f) = &self.category_filter {
                    let ok = item
                        .app
                        .category
                        .as_deref()
                        .is_some_and(|c| c.eq_ignore_ascii_case(cat_f));
                    if !ok {
                        return false;
                    }
                }
                if !q.is_empty() {
                    let haystack = format!(
                        "{} {} {} {} {}",
                        item.app.name,
                        item.app.developer.as_deref().unwrap_or(""),
                        item.app.bundle_identifier.as_deref().unwrap_or(""),
                        item.app.subtitle.as_deref().unwrap_or(""),
                        item.app.description.as_deref().unwrap_or(""),
                    )
                    .to_lowercase();
                    if !haystack.contains(&q) {
                        return false;
                    }
                }
                true
            })
            .collect();

        if filtered.is_empty() {
            return components::card(if loading_any {
                column![
                    appearance::svg_icon_spin(
                        Icon::Loader,
                        32.0,
                        spin_angle,
                        appearance::primary_text,
                    ),
                    text("Fetching apps from your repositories…")
                        .size(appearance::FONT_BODY)
                        .style(|t: &Theme| text::Style {
                            color: Some(appearance::muted_text(t)),
                        }),
                ]
                .width(Fill)
                .spacing(appearance::SPACE_M)
                .align_x(Alignment::Center)
                .padding(appearance::SPACE_XL)
                .into()
            } else {
                components::empty_state(
                    Icon::Search,
                    "No matching apps".to_string(),
                    "Try clearing your search or category filter, or add another HTTPS source."
                        .to_string(),
                    None,
                )
            });
        }

        let total_matches = filtered.len();
        let cols = layout.grid_columns();
        let cards: Vec<Element<'a, Message>> = filtered
            .into_iter()
            .take(MAX_CARDS)
            .map(|item| {
                self.view_app_card(
                    item.app,
                    item.entry,
                    item.key.clone(),
                    item.repo_count,
                    spin_angle,
                )
            })
            .collect();

        let mut grid = column![].spacing(appearance::SPACE_M);
        let mut iter = cards.into_iter();
        loop {
            let mut row_items: Vec<Element<'a, Message>> = Vec::with_capacity(cols);
            for _ in 0..cols {
                if let Some(card) = iter.next() {
                    row_items.push(card);
                }
            }
            if row_items.is_empty() {
                break;
            }
            while row_items.len() < cols {
                row_items.push(container(text("")).width(Fill).into());
            }
            grid = grid.push(row(row_items).spacing(appearance::SPACE_M).width(Fill));
        }

        if total_matches > MAX_CARDS {
            grid = grid.push(
                text(format!(
                    "+ {} more app(s) — refine your search or pick a source to narrow results.",
                    total_matches - MAX_CARDS
                ))
                .size(appearance::FONT_CAPTION)
                .style(|t: &Theme| text::Style {
                    color: Some(appearance::muted_text(t)),
                }),
            );
        }

        grid.into()
    }

    fn render_app_icon<'a>(
        &'a self,
        app: &'a SourceApp,
        size: f32,
        spin_angle: f32,
    ) -> Element<'a, Message> {
        if let Some(url) = &app.icon_url
            && let Some(Some(handle)) = self.icons.get(url)
        {
            return image(handle.clone())
                .width(Length::Fixed(size))
                .height(Length::Fixed(size))
                .content_fit(ContentFit::Cover)
                .into();
        }
        let bg = icon_cache::fallback_color(&app.name);
        if app
            .icon_url
            .as_ref()
            .is_some_and(|url| self.icons_in_flight.contains(url))
        {
            return container(appearance::svg_icon_spin(
                Icon::Loader,
                size * 0.4,
                spin_angle,
                |_theme| Color::WHITE,
            ))
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .center(Length::Fixed(size))
            .style(move |_theme: &Theme| container::Style {
                background: Some(iced::Background::Color(bg)),
                border: iced::Border {
                    radius: (size * 0.22).into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into();
        }
        let mono = icon_cache::monogram(&app.name);
        container(
            text(mono)
                .font(appearance::bold_font())
                .size(size * 0.36)
                .style(|_t: &Theme| text::Style {
                    color: Some(Color::WHITE),
                }),
        )
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .center(Length::Fixed(size))
        .style(move |_t: &Theme| container::Style {
            background: Some(iced::Background::Color(bg)),
            border: iced::Border {
                radius: (size * 0.22).into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    }

    fn view_app_card<'a>(
        &'a self,
        app: &'a SourceApp,
        entry: &'a RepoEntry,
        item_key: String,
        repo_count: usize,
        spin_angle: f32,
    ) -> Element<'a, Message> {
        let selected_version = self.selected_versions.get(&item_key);
        let chosen_download = if !app.versions.is_empty() {
            selected_version
                .and_then(|v| app.versions.iter().find(|ver| &ver.version == v))
                .unwrap_or(&app.versions[0])
                .download
                .clone()
        } else {
            app.download.clone()
        };

        let mut meta_parts: Vec<String> = Vec::new();
        if let Some(dev) = &app.developer {
            meta_parts.push(short_label(dev, 18));
        }
        if let Some(size) = app.size {
            meta_parts.push(format_size(size));
        }

        let header_btn = button(
            row![
                self.render_app_icon(app, 48.0, spin_angle),
                column![
                    text(short_label(&app.name, 22))
                        .font(appearance::bold_font())
                        .size(appearance::FONT_BODY),
                    text(if meta_parts.is_empty() {
                        short_label(&entry.label, 20)
                    } else {
                        meta_parts.join(" · ")
                    })
                    .size(appearance::FONT_CAPTION)
                    .style(|t: &Theme| text::Style {
                        color: Some(appearance::muted_text(t)),
                    }),
                    row![
                        components::status_pill(
                            components::StatusKind::Neutral,
                            app.category
                                .as_deref()
                                .map(title_case)
                                .unwrap_or_else(|| "App".to_string()),
                        ),
                    ]
                    .spacing(appearance::SPACE_XS),
                ]
                .spacing(3)
                .width(Fill),
            ]
            .spacing(appearance::SPACE_S + 2.0)
            .align_y(Alignment::Center),
        )
        .on_press(Message::OpenDetails(item_key.clone()))
        .padding(0)
        .width(Fill)
        .style(appearance::ghost_button);

        let desc_raw = app
            .subtitle
            .as_deref()
            .or(app.description.as_deref())
            .unwrap_or("Tap to view details and release notes.");
        let snippet: String = desc_raw
            .replace('\n', " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(88)
            .collect();
        let desc_text = if desc_raw.len() > 88 {
            format!("{snippet}…")
        } else {
            snippet
        };

        let desc_box = button(
            container(
                text(desc_text)
                    .size(appearance::FONT_CAPTION)
                    .style(|t: &Theme| text::Style {
                        color: Some(appearance::muted_text(t).scale_alpha(0.95)),
                    }),
            )
            .width(Fill)
            .height(Length::Fixed(36.0))
            .clip(true),
        )
        .on_press(Message::OpenDetails(item_key.clone()))
        .padding(0)
        .width(Fill)
        .style(appearance::ghost_button);

        let mut footer = row![].spacing(appearance::SPACE_S).align_y(Alignment::Center);

        if app.versions.len() > 1 {
            let choices: Vec<VersionChoice> = app
                .versions
                .iter()
                .take(12)
                .map(|v| VersionChoice {
                    version: v.version.clone(),
                    label: short_version(&v.version),
                    download: v.download.clone(),
                })
                .collect();
            let current = selected_version
                .and_then(|sel| choices.iter().find(|c| &c.version == sel).cloned())
                .or_else(|| choices.first().cloned());
            let key_owned = item_key.clone();
            footer = footer.push(
                container(
                    pick_list(choices, current, move |c: VersionChoice| {
                        Message::SelectAppVersion(key_owned.clone(), c.version)
                    })
                    .width(Fill)
                    .style(appearance::s_pick_list),
                )
                .width(Length::Fixed(104.0))
                .clip(true),
            );
        } else if let Some(ver) = &app.version {
            footer = footer.push(
                text(short_version(ver))
                    .size(appearance::FONT_CAPTION)
                    .font(appearance::mono_font())
                    .style(|t: &Theme| text::Style {
                        color: Some(appearance::muted_text(t)),
                    }),
            );
        }

        footer = footer.push(container(text("")).width(Fill));

        let get_btn = button(appearance::icon_label_light(Icon::Download, "Get", 13.0))
            .on_press_maybe(
                self.download
                    .is_none()
                    .then(|| Message::Install(app.name.clone(), chosen_download)),
            )
            .padding([appearance::SPACE_XS + 2.0, appearance::SPACE_M])
            .style(appearance::p_button);
        footer = footer.push(get_btn);

        let source_line = if repo_count > 1 {
            format!("{} · +{} repo", short_label(&entry.label, 16), repo_count - 1)
        } else {
            short_label(&entry.label, 22)
        };

        container(
            column![
                header_btn,
                desc_box,
                components::divider(),
                footer,
                text(source_line)
                    .size(11.0)
                    .style(|t: &Theme| text::Style {
                        color: Some(appearance::muted_text(t).scale_alpha(0.72)),
                    }),
            ]
            .spacing(appearance::SPACE_S)
            .width(Fill),
        )
        .width(Fill)
        .padding(appearance::SPACE_M)
        .style(|theme: &Theme| container::Style {
            background: Some(iced::Background::Color(appearance::surface_card(theme))),
            border: iced::Border {
                width: 1.0,
                color: appearance::border_color(theme),
                radius: appearance::RADIUS_L.into(),
            },
            ..Default::default()
        })
        .into()
    }

    fn view_details_modal<'a>(
        &'a self,
        app: &'a SourceApp,
        entry: &'a RepoEntry,
        item_key: String,
        spin_angle: f32,
    ) -> Element<'a, Message> {
        let selected_version = self.selected_versions.get(&item_key);
        let chosen_download = if !app.versions.is_empty() {
            selected_version
                .and_then(|v| app.versions.iter().find(|ver| &ver.version == v))
                .unwrap_or(&app.versions[0])
                .download
                .clone()
        } else {
            app.download.clone()
        };

        let header = row![
            self.render_app_icon(app, 64.0, spin_angle),
            column![
                text(app.name.clone())
                    .font(appearance::bold_font())
                    .size(appearance::FONT_TITLE),
                text(
                    app.developer
                        .clone()
                        .unwrap_or_else(|| entry.label.clone())
                )
                .size(appearance::FONT_BODY)
                .style(|t: &Theme| text::Style {
                    color: Some(appearance::muted_text(t)),
                }),
                row![
                    components::status_pill(
                        components::StatusKind::Info,
                        app.category
                            .as_deref()
                            .map(title_case)
                            .unwrap_or_else(|| "App".to_string()),
                    ),
                    components::status_pill(
                        components::StatusKind::Neutral,
                        app.size.map(format_size).unwrap_or_else(|| "IPA".to_string()),
                    ),
                ]
                .spacing(appearance::SPACE_XS),
            ]
            .spacing(3)
            .width(Fill),
            button(appearance::svg_icon_themed(Icon::X, 16.0, appearance::muted_text))
                .padding(6)
                .on_press(Message::CloseDetails)
                .style(appearance::ghost_button),
        ]
        .spacing(appearance::SPACE_M)
        .align_y(Alignment::Center);

        let mut body = column![header, components::divider()].spacing(appearance::SPACE_M);

        if let Some(bid) = &app.bundle_identifier {
            body = body.push(
                text(format!("Bundle ID: {bid}"))
                    .font(appearance::mono_font())
                    .size(appearance::FONT_CAPTION)
                    .style(|t: &Theme| text::Style {
                        color: Some(appearance::muted_text(t)),
                    }),
            );
        }

        if let Some(desc) = &app.description {
            body = body.push(
                column![
                    text("About")
                        .font(appearance::bold_font())
                        .size(appearance::FONT_BODY),
                    container(
                        scrollable(text(desc.clone()).size(appearance::FONT_BODY))
                            .direction(appearance::thin_scrollbar())
                            .style(appearance::s_scrollable)
                            .height(Length::Fixed(140.0)),
                    )
                    .width(Fill),
                ]
                .spacing(appearance::SPACE_XS),
            );
        }

        if let Some(notes) = &app.version_description {
            body = body.push(
                column![
                    text("What's New")
                        .font(appearance::bold_font())
                        .size(appearance::FONT_BODY),
                    container(
                        scrollable(text(notes.clone()).size(appearance::FONT_CAPTION))
                            .direction(appearance::thin_scrollbar())
                            .style(appearance::s_scrollable)
                            .height(Length::Fixed(90.0)),
                    )
                    .width(Fill),
                ]
                .spacing(appearance::SPACE_XS),
            );
        }

        let mut action_row = row![
            button(text("Close"))
                .on_press(Message::CloseDetails)
                .style(appearance::s_button),
            container(text("")).width(Fill),
        ]
        .spacing(appearance::SPACE_S)
        .align_y(Alignment::Center);

        if app.versions.len() > 1 {
            let choices: Vec<VersionChoice> = app
                .versions
                .iter()
                .take(15)
                .map(|v| VersionChoice {
                    version: v.version.clone(),
                    label: short_version(&v.version),
                    download: v.download.clone(),
                })
                .collect();
            let current = selected_version
                .and_then(|sel| choices.iter().find(|c| &c.version == sel).cloned())
                .or_else(|| choices.first().cloned());
            let key_owned = item_key.clone();
            action_row = action_row.push(
                pick_list(choices, current, move |c: VersionChoice| {
                    Message::SelectAppVersion(key_owned.clone(), c.version)
                })
                .style(appearance::s_pick_list),
            );
        }

        action_row = action_row.push(
            button(appearance::icon_label_light(
                Icon::Download,
                "Download & Sign",
                14.0,
            ))
            .on_press_maybe(
                self.download
                    .is_none()
                    .then(|| Message::Install(app.name.clone(), chosen_download)),
            )
            .style(appearance::p_button),
        );

        body = body.push(components::divider()).push(action_row);
        components::modal(body.into())
    }

    fn view_repo_health(&self, spin_angle: f32) -> Element<'_, Message> {
        let rows: Vec<Element<'_, Message>> = self
            .entries
            .iter()
            .map(|entry| {
                let is_loading = entry.state.is_none();
                let (kind, status_label) = match &entry.state {
                    None => (components::StatusKind::Info, "Loading…".to_string()),
                    Some(Ok(src)) => (
                        components::StatusKind::Ok,
                        format!("{} app(s)", src.apps.len()),
                    ),
                    Some(Err(_)) => (components::StatusKind::Danger, "Offline".to_string()),
                };
                let reload_icon: Element<'_, Message> = if is_loading {
                    appearance::svg_icon_spin(
                        Icon::Refresh,
                        13.0,
                        spin_angle,
                        appearance::primary_text,
                    )
                    .into()
                } else {
                    appearance::svg_icon(Icon::Refresh, 13.0).into()
                };
                let reload = button(
                    row![reload_icon, text("Reload").size(appearance::FONT_CAPTION)]
                        .spacing(appearance::SPACE_XS)
                        .align_y(Alignment::Center),
                )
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

fn fetch_task(url: String) -> Task<Message> {
    let url_clone = url.clone();
    crate::subscriptions::run_in_background(
        move || async move { sources::fetch(&url_clone).await },
        move |res| Message::SourceLoaded(url, res),
    )
}

fn chip_pill<'a>(label: String, active: bool, on_press: Message) -> Element<'a, Message> {
    button(text(label).size(appearance::FONT_CAPTION))
        .on_press(on_press)
        .padding([4, 10])
        .style(move |theme: &Theme, status: button::Status| {
            let palette = theme.palette();
            let (bg, fg, border_c) = if active {
                (
                    palette.primary.scale_alpha(0.18),
                    appearance::primary_text(theme),
                    appearance::primary_text(theme).scale_alpha(0.65),
                )
            } else if matches!(status, button::Status::Hovered) {
                (
                    appearance::raised(theme, 0.08),
                    palette.text,
                    palette.text.scale_alpha(0.22),
                )
            } else {
                (
                    appearance::surface_card(theme),
                    appearance::muted_text(theme),
                    appearance::border_color(theme),
                )
            };
            button::Style {
                background: Some(iced::Background::Color(bg)),
                text_color: fg,
                border: iced::Border {
                    width: 1.0,
                    color: border_c,
                    radius: 999.0.into(),
                },
                ..Default::default()
            }
        })
        .into()
}

fn short_label(raw: &str, max_chars: usize) -> String {
    let trimmed = raw.trim();
    if trimmed.chars().count() <= max_chars {
        trimmed.to_string()
    } else {
        let mut s: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
        s.push('…');
        s
    }
}

fn short_version(raw: &str) -> String {
    let trimmed = raw.trim().trim_start_matches('v');
    let label = format!("v{trimmed}");
    short_label(&label, 11)
}

fn title_case(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn format_size(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    const KB: f64 = 1024.0;
    if bytes as f64 >= MB {
        format!("{:.1} MB", bytes as f64 / MB)
    } else {
        format!("{:.0} KB", bytes as f64 / KB)
    }
}
