mod app;
mod daemon;
mod ipc;
mod platform;
mod storage;
mod ui;

use anyhow::Result;
use app::App;
use clap::{Parser, Subcommand};
use crossterm::event::{self, Event};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ipc::{send_request, IpcRequest, IpcResponse};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use std::io;
use std::path::PathBuf;
use std::process::Command;

#[derive(Parser)]
#[command(name = "clipkey", about = "Minimal, keyboard-first clipboard manager")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the background clipboard watcher daemon
    Daemon {
        /// Maximum number of unpinned items to keep in history
        #[arg(long, default_value_t = 500)]
        max_items: usize,
        /// Regex patterns to ignore (e.g. secrets/tokens)
        #[arg(long = "ignore-regex")]
        ignore_regex: Vec<String>,
    },
    /// Open the TUI clipboard history selector
    Ui {
        /// Maximum number of items to display
        #[arg(long, default_value_t = 500)]
        limit: usize,
        /// Automatically paste after selecting an item
        #[arg(long)]
        paste: bool,
    },
    /// Print clipboard history items to stdout
    List {
        /// Maximum number of items to print
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
}

fn default_db_path() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("clipkey")
        .join("clipkey.db")
}

fn edit_in_editor(id: i64, text: &str) -> Result<Option<String>> {
    let editor = std::env::var("EDITOR").unwrap_or_else(|_| "vi".to_string());
    let tmp_path = std::env::temp_dir().join(format!("clipkey_edit_{}.txt", id));
    std::fs::write(&tmp_path, text)?;

    let status = Command::new(&editor).arg(&tmp_path).status()?;
    if status.success() {
        let updated = std::fs::read_to_string(&tmp_path)?;
        let _ = std::fs::remove_file(&tmp_path);
        return Ok(Some(updated));
    }
    let _ = std::fs::remove_file(&tmp_path);
    Ok(None)
}

fn run_ui(limit: usize, auto_paste: bool) -> Result<()> {
    let mut app = App::load(limit, auto_paste)?;

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let res = (|| -> Result<()> {
        while !app.should_quit {
            terminal.draw(|f| ui::render(f, &mut app))?;
            if let Event::Key(key) = event::read()? {
                app.handle_key(key)?;
                if let Some((id, text)) = app.edit_requested.take() {
                    disable_raw_mode()?;
                    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
                    terminal.show_cursor()?;

                    if let Ok(Some(updated)) = edit_in_editor(id, &text) {
                        if let Ok(IpcResponse::Ok) =
                            send_request(&IpcRequest::UpdateText { id, text: updated.clone() })
                        {
                            if let Some(item) = app.items.iter_mut().find(|it| it.id == id) {
                                item.text_content = Some(updated);
                            }
                            let _ = send_request(&IpcRequest::Select { id });
                        }
                    }

                    enable_raw_mode()?;
                    execute!(terminal.backend_mut(), EnterAlternateScreen)?;
                    terminal.clear()?;
                }
            }
        }
        Ok(())
    })();

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    res
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Daemon {
            max_items,
            ignore_regex,
        } => daemon::run_daemon(&default_db_path(), max_items, ignore_regex),
        Commands::Ui { limit, paste } => run_ui(limit, paste),
        Commands::List { limit } => {
            match send_request(&IpcRequest::List { limit })? {
                IpcResponse::Items(items) => {
                    for (i, item) in items.iter().enumerate() {
                        let pin = if item.is_pinned { "[PIN] " } else { "" };
                        let preview = match item.content_type {
                            storage::ContentType::Text => item
                                .text_content
                                .as_deref()
                                .unwrap_or("")
                                .lines()
                                .next()
                                .unwrap_or("")
                                .to_string(),
                            storage::ContentType::ImagePng => {
                                format!("[IMG png {} bytes]", item.blob_len)
                            }
                            storage::ContentType::ImageJpeg => {
                                format!("[IMG jpeg {} bytes]", item.blob_len)
                            }
                        };
                        println!("{:>3}. {}{}", i + 1, pin, preview);
                    }
                }
                IpcResponse::Error(e) => anyhow::bail!("Daemon error: {}", e),
                _ => {}
            }
            Ok(())
        }
    }
}
