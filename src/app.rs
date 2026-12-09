use crate::ipc::{send_request, ClipItemSummary, IpcRequest, IpcResponse};
use crate::platform;
use crate::storage::ContentType;
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};
use ratatui_image::picker::Picker;
use ratatui_image::protocol::StatefulProtocol;
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    All,
    Pinned,
    Images,
    Text,
}

impl ActiveTab {
    pub fn next(self) -> Self {
        match self {
            ActiveTab::All => ActiveTab::Pinned,
            ActiveTab::Pinned => ActiveTab::Images,
            ActiveTab::Images => ActiveTab::Text,
            ActiveTab::Text => ActiveTab::All,
        }
    }
}

pub struct App {
    pub items: Vec<ClipItemSummary>,
    pub filtered_indices: Vec<usize>,
    pub selected: usize,
    pub query: String,
    pub search_mode: bool,
    pub should_quit: bool,
    pub active_tab: ActiveTab,
    pub auto_paste: bool,
    pub edit_requested: Option<(i64, String)>,
    pub picker: Picker,
    pub image_state: Option<(i64, StatefulProtocol)>,
    matcher: Matcher,
}

impl App {
    pub fn load(limit: usize, auto_paste: bool) -> Result<Self> {
        let items = match send_request(&IpcRequest::List { limit })? {
            IpcResponse::Items(items) => items,
            IpcResponse::Error(e) => anyhow::bail!("Daemon error: {}", e),
            _ => Vec::new(),
        };

        let picker = Picker::from_query_stdio().unwrap_or_else(|_| Picker::from_fontsize((8, 12)));
        let filtered_indices = (0..items.len()).collect();
        let mut app = Self {
            items,
            filtered_indices,
            selected: 0,
            query: String::new(),
            search_mode: false,
            should_quit: false,
            active_tab: ActiveTab::All,
            auto_paste,
            edit_requested: None,
            picker,
            image_state: None,
            matcher: Matcher::new(Config::DEFAULT),
        };
        app.sync_image_preview();
        Ok(app)
    }

    pub fn sync_image_preview(&mut self) {
        let Some(item) = self.selected_item() else {
            self.image_state = None;
            return;
        };
        let id = item.id;
        let is_image = matches!(
            item.content_type,
            ContentType::ImagePng | ContentType::ImageJpeg
        );
        if !is_image {
            self.image_state = None;
            return;
        }
        if let Some((cached_id, _)) = &self.image_state {
            if *cached_id == id {
                return;
            }
        }
        if let Ok(IpcResponse::Blob(bytes)) = send_request(&IpcRequest::GetBlob { id }) {
            if let Ok(dyn_img) = image::load_from_memory(&bytes) {
                let proto = self.picker.new_resize_protocol(dyn_img);
                self.image_state = Some((id, proto));
                return;
            }
        }
        self.image_state = None;
    }

    pub fn selected_item(&self) -> Option<&ClipItemSummary> {
        self.filtered_indices
            .get(self.selected)
            .and_then(|&idx| self.items.get(idx))
    }

    pub fn refilter(&mut self) {
        let (type_filter, text_query) = if let Some(rest) = self.query.strip_prefix(":pin") {
            (Some(ActiveTab::Pinned), rest.trim())
        } else if let Some(rest) = self.query.strip_prefix(":img") {
            (Some(ActiveTab::Images), rest.trim())
        } else if let Some(rest) = self.query.strip_prefix(":txt") {
            (Some(ActiveTab::Text), rest.trim())
        } else {
            (None, self.query.as_str())
        };

        let effective_tab = type_filter.unwrap_or(self.active_tab);

        let tab_matches = |item: &ClipItemSummary| -> bool {
            match effective_tab {
                ActiveTab::All => true,
                ActiveTab::Pinned => item.is_pinned,
                ActiveTab::Images => {
                    matches!(item.content_type, ContentType::ImagePng | ContentType::ImageJpeg)
                }
                ActiveTab::Text => item.content_type == ContentType::Text,
            }
        };

        if text_query.is_empty() {
            self.filtered_indices = self
                .items
                .iter()
                .enumerate()
                .filter(|(_, item)| tab_matches(item))
                .map(|(idx, _)| idx)
                .collect();
        } else {
            let pattern = Pattern::parse(
                text_query,
                CaseMatching::Smart,
                Normalization::Smart,
            );
            let mut buf = Vec::new();
            let mut scored: Vec<(usize, u32)> = self
                .items
                .iter()
                .enumerate()
                .filter(|(_, item)| tab_matches(item))
                .filter_map(|(idx, item)| {
                    let haystack = match item.content_type {
                        ContentType::Text => item.text_content.as_deref().unwrap_or(""),
                        ContentType::ImagePng => "[IMG] image/png",
                        ContentType::ImageJpeg => "[IMG] image/jpeg",
                    };
                    buf.clear();
                    let hay = Utf32Str::new(haystack, &mut buf);
                    pattern.score(hay, &mut self.matcher).map(|s| (idx, s))
                })
                .collect();

            scored.sort_by(|a, b| b.1.cmp(&a.1));
            self.filtered_indices = scored.into_iter().map(|(idx, _)| idx).collect();
        }

        if self.filtered_indices.is_empty() {
            self.selected = 0;
        } else if self.selected >= self.filtered_indices.len() {
            self.selected = self.filtered_indices.len() - 1;
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> Result<()> {
        if self.search_mode {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => {
                    self.search_mode = false;
                }
                KeyCode::Backspace => {
                    self.query.pop();
                    self.refilter();
                }
                KeyCode::Char(c) => {
                    if key.modifiers.contains(KeyModifiers::CONTROL) && c == 'c' {
                        self.should_quit = true;
                    } else {
                        self.query.push(c);
                        self.refilter();
                    }
                }
                _ => {}
            }
            return Ok(());
        }

        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => {
                self.should_quit = true;
            }
            KeyCode::Char('/') => {
                self.search_mode = true;
            }
            KeyCode::Tab => {
                self.active_tab = self.active_tab.next();
                self.refilter();
            }
            KeyCode::Char('1') => {
                self.active_tab = ActiveTab::All;
                self.refilter();
            }
            KeyCode::Char('2') => {
                self.active_tab = ActiveTab::Pinned;
                self.refilter();
            }
            KeyCode::Char('3') => {
                self.active_tab = ActiveTab::Images;
                self.refilter();
            }
            KeyCode::Char('4') => {
                self.active_tab = ActiveTab::Text;
                self.refilter();
            }
            KeyCode::Char('j') | KeyCode::Down => {
                if !self.filtered_indices.is_empty()
                    && self.selected + 1 < self.filtered_indices.len()
                {
                    self.selected += 1;
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if self.selected > 0 {
                    self.selected -= 1;
                }
            }
            KeyCode::Char('g') => {
                self.selected = 0;
            }
            KeyCode::Char('G') => {
                if !self.filtered_indices.is_empty() {
                    self.selected = self.filtered_indices.len() - 1;
                }
            }
            KeyCode::Char('p') => {
                if let Some(item) = self.selected_item() {
                    let id = item.id;
                    if let Ok(IpcResponse::Pinned(pinned)) =
                        send_request(&IpcRequest::TogglePin { id })
                    {
                        if let Some(&real_idx) = self.filtered_indices.get(self.selected) {
                            if let Some(it) = self.items.get_mut(real_idx) {
                                it.is_pinned = pinned;
                            }
                        }
                        self.refilter();
                    }
                }
            }
            KeyCode::Char('d') => {
                if let Some(item) = self.selected_item() {
                    let id = item.id;
                    if let Ok(IpcResponse::Ok) = send_request(&IpcRequest::Delete { id }) {
                        if let Some(&real_idx) = self.filtered_indices.get(self.selected) {
                            self.items.remove(real_idx);
                            self.refilter();
                        }
                    }
                }
            }
            KeyCode::Char('D') => {
                if let Ok(IpcResponse::Ok) = send_request(&IpcRequest::ClearUnpinned) {
                    self.items.retain(|it| it.is_pinned);
                    self.refilter();
                }
            }
            KeyCode::Char('e') => {
                if let Some(item) = self.selected_item() {
                    if item.content_type == ContentType::Text {
                        let id = item.id;
                        let text = item.text_content.clone().unwrap_or_default();
                        self.edit_requested = Some((id, text));
                    }
                }
            }
            KeyCode::Char('o') => {
                if let Some(item) = self.selected_item() {
                    let ext = match item.content_type {
                        ContentType::ImagePng => Some("png"),
                        ContentType::ImageJpeg => Some("jpg"),
                        ContentType::Text => None,
                    };
                    if let Some(ext) = ext {
                        let id = item.id;
                        if let Ok(IpcResponse::Blob(bytes)) =
                            send_request(&IpcRequest::GetBlob { id })
                        {
                            let tmp_path =
                                std::env::temp_dir().join(format!("clipkey_preview.{}", ext));
                            if std::fs::write(&tmp_path, &bytes).is_ok() {
                                #[cfg(target_os = "linux")]
                                {
                                    if Command::new("imv").arg(&tmp_path).spawn().is_err() {
                                        let _ = Command::new("xdg-open").arg(&tmp_path).spawn();
                                    }
                                }
                                #[cfg(target_os = "macos")]
                                {
                                    let _ = Command::new("open").arg(&tmp_path).spawn();
                                }
                            }
                        }
                    }
                }
            }
            KeyCode::Char('P') => {
                if let Some(item) = self.selected_item() {
                    let id = item.id;
                    let _ = send_request(&IpcRequest::Select { id });
                    let _ = platform::paste_clipboard();
                    self.should_quit = true;
                }
            }
            KeyCode::Enter => {
                if let Some(item) = self.selected_item() {
                    let id = item.id;
                    let _ = send_request(&IpcRequest::Select { id });
                    if self.auto_paste {
                        let _ = platform::paste_clipboard();
                    }
                    self.should_quit = true;
                }
            }
            _ => {}
        }
        self.sync_image_preview();
        Ok(())
    }
}
