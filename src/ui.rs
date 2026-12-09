use crate::app::{ActiveTab, App};
use crate::storage::ContentType;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::Frame;
use ratatui_image::StatefulImage;

pub fn render(frame: &mut Frame, app: &mut App) {
    let root_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(1)])
        .split(frame.area());

    // Tab bar (All, Pinned, Images, Text)
    let tab_span = |tab: ActiveTab, label: &str| {
        if app.active_tab == tab {
            Span::styled(
                format!(" {} ", label),
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )
        } else {
            Span::styled(format!(" {} ", label), Style::default().fg(Color::DarkGray))
        }
    };
    let tabs_line = Line::from(vec![
        tab_span(ActiveTab::All, "1:All"),
        Span::raw(" "),
        tab_span(ActiveTab::Pinned, "2:Pinned"),
        Span::raw(" "),
        tab_span(ActiveTab::Images, "3:Images"),
        Span::raw(" "),
        tab_span(ActiveTab::Text, "4:Text"),
        Span::styled(
            "   (Tab: switch | D: clear | e: edit | P: paste)",
            Style::default().fg(Color::DarkGray),
        ),
    ]);
    frame.render_widget(Paragraph::new(tabs_line), root_chunks[0]);

    let main_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(45), Constraint::Percentage(55)])
        .split(root_chunks[1]);

    let left_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(1)])
        .split(main_chunks[0]);

    // Search bar
    let search_title = if app.search_mode {
        " Search (ESC/Enter to finish) "
    } else {
        " Search (/ to filter) "
    };
    let search_style = if app.search_mode {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    let search_box = Paragraph::new(app.query.as_str())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(search_title)
                .border_style(search_style),
        )
        .style(Style::default().fg(Color::White));
    frame.render_widget(search_box, left_chunks[0]);

    // History list
    let list_items: Vec<ListItem> = app
        .filtered_indices
        .iter()
        .filter_map(|&idx| app.items.get(idx))
        .enumerate()
        .map(|(pos, item)| {
            let num_prefix = format!("{:>3}. ", pos + 1);
            let pin_prefix = if item.is_pinned { "[PIN] " } else { "" };
            let badge = item.content_type.badge();
            let preview = match item.content_type {
                ContentType::Text => item
                    .text_content
                    .as_deref()
                    .unwrap_or("")
                    .lines()
                    .next()
                    .unwrap_or("")
                    .chars()
                    .take(60)
                    .collect::<String>(),
                ContentType::ImagePng => format!("PNG Image ({} bytes)", item.blob_len),
                ContentType::ImageJpeg => format!("JPEG Image ({} bytes)", item.blob_len),
            };

            let line = Line::from(vec![
                Span::styled(num_prefix, Style::default().fg(Color::DarkGray)),
                Span::styled(pin_prefix, Style::default().fg(Color::Yellow)),
                Span::styled(
                    format!("{} ", badge),
                    Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                ),
                Span::raw(preview),
            ]);
            ListItem::new(line)
        })
        .collect();

    let list = List::new(list_items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" History (j/k: nav, p: pin, d: del, Enter: copy) "),
        )
        .highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("> ");

    let mut list_state = ListState::default();
    if !app.filtered_indices.is_empty() {
        list_state.select(Some(app.selected));
    }
    frame.render_stateful_widget(list, left_chunks[1], &mut list_state);

    // Preview pane
    let preview_block = Block::default().borders(Borders::ALL).title(" Preview (o: open image) ");
    let preview_inner = preview_block.inner(main_chunks[1]);

    let selected_id = app.selected_item().map(|it| it.id);
    if let Some((cached_id, ref mut proto)) = app.image_state {
        if selected_id == Some(cached_id) {
            frame.render_widget(preview_block, main_chunks[1]);
            frame.render_stateful_widget(StatefulImage::new(None), preview_inner, proto);
            return;
        }
    }

    let preview_text = match app.selected_item() {
        Some(item) => match item.content_type {
            ContentType::Text => item.text_content.clone().unwrap_or_default(),
            ContentType::ImagePng => format!(
                "Type: image/png\nSize: {} bytes\nPinned: {}",
                item.blob_len, item.is_pinned
            ),
            ContentType::ImageJpeg => format!(
                "Type: image/jpeg\nSize: {} bytes\nPinned: {}",
                item.blob_len, item.is_pinned
            ),
        },
        None => "No item selected.".to_string(),
    };

    let preview = Paragraph::new(preview_text)
        .block(preview_block)
        .wrap(Wrap { trim: false });
    frame.render_widget(preview, main_chunks[1]);
}
