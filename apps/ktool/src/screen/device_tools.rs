//! The developer section of the device tools: disk image, screenshots, JIT and logs.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::Duration;

use iced::widget::{button, column, container, row, scrollable, text, text_input};
use iced::{Element, Fill, Task};
use ktool_utils::{DeveloperStatus, Device, InstalledApp};
use rust_i18n::t;

use super::components::{self, StatusKind};
use crate::appearance;
use crate::subscriptions::run_in_background;

/// A device logs hundreds of lines per second.
const MAX_LOG_LINES: usize = 5000;
const MAX_SHOWN_LINES: usize = 300;

#[derive(Debug, Clone)]
pub enum Message {
    StatusLoaded(Result<DeveloperStatus, String>),
    Mount,
    Mounted(Result<(), String>),
    Screenshot,
    /// `None` when the user cancelled the file dialog.
    ScreenshotSaved(Result<Option<PathBuf>, String>),
    EnableJit(InstalledApp),
    JitEnabled(String, Result<(), String>),
    StartLogs,
    StopLogs,
    LogLines(Vec<String>),
    LogsFailed(String),
    FilterChanged(String),
    ClearLogs,
    CopyLogs,
}

#[derive(Debug, Clone)]
pub struct DeveloperTools {
    device: Device,
    /// `None` while loading.
    status: Option<Result<DeveloperStatus, String>>,
    busy: bool,
    notice: Option<Result<String, String>>,
    log_lines: VecDeque<String>,
    log_filter: String,
    /// Stops the log when it is dropped.
    log_task: Option<iced::task::Handle>,
}

impl DeveloperTools {
    pub fn new(device: Device) -> Self {
        Self {
            device,
            status: None,
            busy: false,
            notice: None,
            log_lines: VecDeque::new(),
            log_filter: String::new(),
            log_task: None,
        }
    }

    pub fn load_status(&mut self) -> Task<Message> {
        self.status = None;
        let device = self.device.clone();
        run_in_background(
            move || {
                with_timeout(30, async move {
                    device.developer_status().await.map_err(|e| e.to_string())
                })
            },
            Message::StatusLoaded,
        )
    }

    /// Screenshots and JIT need the developer image.
    pub fn is_ready(&self) -> bool {
        !self.busy && matches!(&self.status, Some(Ok(status)) if status.image_mounted)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::StatusLoaded(status) => self.status = Some(status),
            Message::Mount => {
                if let Some(Ok(status)) = &self.status {
                    let (device, version) = (self.device.clone(), status.version);
                    self.start();
                    return run_in_background(
                        move || with_timeout(600, crate::developer_image::mount(device, version)),
                        Message::Mounted,
                    );
                }
            }
            Message::Mounted(result) => {
                self.finish(result.map(|()| None));
                return self.load_status();
            }
            Message::Screenshot => {
                let device = self.device.clone();
                self.start();
                return run_in_background(
                    move || async move {
                        let image = with_timeout(60, async {
                            device.screenshot().await.map_err(|e| e.to_string())
                        })
                        .await?;
                        save_screenshot(image).await
                    },
                    Message::ScreenshotSaved,
                );
            }
            Message::ScreenshotSaved(result) => self.finish(result.map(|path| {
                path.map(|path| t!("dev_screenshot_saved", path = path.display()).to_string())
            })),
            Message::EnableJit(app) => {
                let device = self.device.clone();
                self.start();
                return run_in_background(
                    move || {
                        with_timeout(60, async move {
                            device
                                .enable_jit(&app.bundle_id)
                                .await
                                .map_err(|e| e.to_string())
                        })
                    },
                    move |result| Message::JitEnabled(app.name, result),
                );
            }
            Message::JitEnabled(name, result) => {
                self.finish(result.map(|()| Some(t!("dev_jit_enabled", name = name).to_string())));
            }
            Message::StartLogs => {
                self.log_lines.clear();
                let (task, handle) = Task::run(stream_logs(self.device.clone()), |m| m).abortable();
                self.log_task = Some(handle.abort_on_drop());
                return task;
            }
            Message::StopLogs => self.log_task = None,
            Message::LogLines(lines) => {
                self.log_lines.extend(lines);
                let excess = self.log_lines.len().saturating_sub(MAX_LOG_LINES);
                self.log_lines.drain(..excess);
            }
            Message::LogsFailed(error) => {
                self.log_task = None;
                self.notice = Some(Err(error));
            }
            Message::FilterChanged(filter) => self.log_filter = filter,
            Message::ClearLogs => self.log_lines.clear(),
            Message::CopyLogs => {
                let lines: Vec<&str> = self.matching_lines().collect();
                return iced::clipboard::write(lines.join("\n"));
            }
        }
        Task::none()
    }

    fn start(&mut self) {
        self.busy = true;
        self.notice = None;
    }

    fn finish(&mut self, result: Result<Option<String>, String>) {
        self.busy = false;
        self.notice = result.transpose();
    }

    fn matching_lines(&self) -> impl DoubleEndedIterator<Item = &str> {
        let filter = self.log_filter.to_lowercase();
        self.log_lines
            .iter()
            .map(String::as_str)
            .filter(move |line| filter.is_empty() || line.to_lowercase().contains(&filter))
    }

    pub fn view(&self, spin_angle: f32) -> Element<'_, Message> {
        let mut rows = vec![
            self.view_image(spin_angle),
            components::list_row(
                None,
                "Screenshot".to_string(),
                None,
                Some(
                    button(text("Capture…"))
                        .on_press_maybe(self.is_ready().then_some(Message::Screenshot))
                        .style(appearance::s_button)
                        .into(),
                ),
            ),
            self.view_logs(),
        ];
        match &self.notice {
            Some(Ok(message)) => rows.push(
                text(message)
                    .size(appearance::FONT_CAPTION)
                    .style(|theme: &iced::Theme| text::Style {
                        color: Some(theme.palette().success),
                    })
                    .into(),
            ),
            Some(Err(e)) => rows.push(components::copyable_error(
                e.clone(),
                appearance::FONT_CAPTION,
            )),
            None => {}
        }
        components::section(
            "Developer".to_string(),
            components::card(components::list(rows)),
        )
    }

    fn view_image(&self, spin_angle: f32) -> Element<'_, Message> {
        let title = "Developer Disk Image".to_string();
        let status = match &self.status {
            None => {
                return components::list_row(
                    None,
                    title,
                    Some("Checking…".to_string()),
                    Some(
                        appearance::svg_icon_spin(
                            appearance::Icon::Loader,
                            15.0,
                            spin_angle,
                            appearance::primary_text,
                        )
                        .into(),
                    ),
                );
            }
            Some(Err(e)) => return components::copyable_error(e.clone(), appearance::FONT_CAPTION),
            Some(Ok(status)) => status,
        };
        let is_off = status.developer_mode == Some(false);
        let subtitle = if is_off {
            "Developer Mode is off on this device."
        } else {
            "Required for screenshots and JIT."
        };
        let action = if status.image_mounted {
            components::status_pill(StatusKind::Ok, "Mounted".to_string())
        } else {
            let label = if self.busy { "Mounting…" } else { "Mount" };
            button(text(label))
                .on_press_maybe((!self.busy && !is_off).then_some(Message::Mount))
                .style(appearance::s_button)
                .into()
        };
        components::list_row(None, title, Some(subtitle.to_string()), Some(action))
    }

    fn view_logs(&self) -> Element<'_, Message> {
        let (label, message) = if self.log_task.is_some() {
            ("Stop", Message::StopLogs)
        } else {
            ("Start", Message::StartLogs)
        };
        let header = components::list_row(
            None,
            "Live Logs".to_string(),
            None,
            Some(
                button(text(label))
                    .on_press(message)
                    .style(appearance::s_button)
                    .into(),
            ),
        );
        if self.log_task.is_none() && self.log_lines.is_empty() {
            return header;
        }

        let mut lines: Vec<&str> = self.matching_lines().rev().take(MAX_SHOWN_LINES).collect();
        lines.reverse();
        let log = text(lines.join("\n"))
            .font(appearance::mono_font())
            .size(12.0);
        column![
            header,
            row![
                text_input("Filter logs…", &self.log_filter)
                    .on_input(Message::FilterChanged)
                    .style(appearance::s_text_input)
                    .padding(appearance::SPACE_S)
                    .width(Fill),
                button(text("Clear"))
                    .on_press(Message::ClearLogs)
                    .style(appearance::ghost_button),
                button(appearance::icon_label(
                    appearance::Icon::Copy,
                    "Copy",
                    13.0,
                ))
                .on_press(Message::CopyLogs)
                .style(appearance::s_button),
            ]
            .spacing(appearance::SPACE_S),
            container(
                scrollable(log)
                    .direction(appearance::thin_scrollbar())
                    .style(appearance::s_scrollable)
                    .width(Fill)
                    .height(Fill)
                    .anchor_bottom(),
            )
            .width(Fill)
            .height(280)
            .padding(appearance::SPACE_S)
            .style(|theme: &iced::Theme| container::Style {
                background: Some(iced::Background::Color(appearance::raised(theme, 0.02))),
                border: iced::Border {
                    width: 1.0,
                    color: appearance::border_color(theme),
                    radius: appearance::RADIUS_M.into(),
                },
                ..Default::default()
            }),
        ]
        .spacing(appearance::SPACE_S)
        .into()
    }
}

/// A device that is locked or unplugged can leave a request without an answer.
async fn with_timeout<T>(
    seconds: u64,
    work: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    tokio::time::timeout(Duration::from_secs(seconds), work)
        .await
        .unwrap_or_else(|_| Err(t!("dev_timeout").to_string()))
}

fn stream_logs(device: Device) -> impl futures::Stream<Item = Message> {
    let (tx, rx) = futures::channel::mpsc::unbounded();
    std::thread::spawn(move || {
        let result = tokio::runtime::Runtime::new()
            .map_err(|e| e.to_string())
            .and_then(|runtime| {
                runtime
                    .block_on(device.stream_logs(|lines| {
                        // Closed once the user stops the log or leaves the screen.
                        !tx.is_closed()
                            && (lines.is_empty()
                                || tx.unbounded_send(Message::LogLines(lines)).is_ok())
                    }))
                    .map_err(|e| e.to_string())
            });
        if let Err(e) = result {
            let _ = tx.unbounded_send(Message::LogsFailed(e));
        }
    });
    rx
}

async fn save_screenshot(image: Vec<u8>) -> Result<Option<PathBuf>, String> {
    let extension = if image.starts_with(b"\x89PNG") {
        "png"
    } else {
        "tiff"
    };
    let file = rfd::AsyncFileDialog::new()
        .set_title(t!("dev_screenshot_save"))
        .set_file_name(format!("screenshot.{extension}"))
        .save_file()
        .await;
    let Some(file) = file else {
        return Ok(None);
    };
    std::fs::write(file.path(), image).map_err(|e| e.to_string())?;
    Ok(Some(file.path().to_path_buf()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_is_bounded_and_filtered_without_case() {
        let mut tools = DeveloperTools::new(Device {
            name: String::new(),
            udid: String::new(),
            device_id: 0,
            usbmuxd_device: None,
            is_mac: false,
        });
        let lines = (0..MAX_LOG_LINES + 10).map(|i| format!("App line {i}"));
        let _ = tools.update(Message::LogLines(lines.collect()));
        assert_eq!(tools.matching_lines().count(), MAX_LOG_LINES);
        assert_eq!(tools.matching_lines().next(), Some("App line 10"));

        let _ = tools.update(Message::FilterChanged("aPP LINE 5009".to_string()));
        assert_eq!(tools.matching_lines().collect::<Vec<_>>(), ["App line 5009"]);
    }
}
