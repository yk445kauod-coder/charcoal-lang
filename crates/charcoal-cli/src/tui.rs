use std::io::{self, Stdout};
use std::path::PathBuf;
use std::time::Duration;

use charcoal_pkg::{
    FrameworkTemplate, Manifest, PackageManager, PackageRecord, PluginTemplate, catalog, find_root,
    frameworks, plugins,
};
use charcoal_runtime::run_source_capture;
use charcoal_vm::Value;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Frame;
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{
    Block, BorderType, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap,
};
use unicode_width::UnicodeWidthStr;

const BG: Color = Color::Rgb(17, 15, 14);
const PANEL: Color = Color::Rgb(24, 21, 19);
const BORDER: Color = Color::Rgb(72, 58, 48);
const EMBER: Color = Color::Rgb(251, 146, 60);
const TEXT: Color = Color::Rgb(231, 229, 228);
const MUTED: Color = Color::Rgb(168, 162, 158);

const LOGO: &str = include_str!("../assets/charcoal-logo.txt");
const COMPACT_HEADER_HEIGHT: u16 = 4;
const GREEN: Color = Color::Rgb(134, 239, 172);
const CYAN: Color = Color::Rgb(103, 232, 249);
const RED: Color = Color::Rgb(252, 165, 165);
const YELLOW: Color = Color::Rgb(253, 224, 71);

pub fn run() -> io::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    let result = run_app(&mut terminal);
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    result
}

fn run_app(terminal: &mut Terminal<CrosstermBackend<Stdout>>) -> io::Result<()> {
    let mut app = App::new();
    loop {
        terminal.draw(|frame| ui(frame, &mut app))?;
        if event::poll(Duration::from_millis(120))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press && !app.handle_key(key) {
                    return Ok(());
                }
                if app.quit {
                    return Ok(());
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OutputKind {
    Prompt,
    Output,
    Value,
    Error,
    Info,
}

#[derive(Clone, Debug)]
struct OutputLine {
    kind: OutputKind,
    text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Repl,
    Packages,
    Frameworks,
    Plugins,
}

impl Tab {
    const ALL: [Tab; 4] = [Tab::Repl, Tab::Packages, Tab::Frameworks, Tab::Plugins];

    fn title(self) -> &'static str {
        match self {
            Tab::Repl => "REPL",
            Tab::Packages => "Packages",
            Tab::Frameworks => "Frameworks",
            Tab::Plugins => "Plugins",
        }
    }

    fn index(self) -> usize {
        match self {
            Tab::Repl => 0,
            Tab::Packages => 1,
            Tab::Frameworks => 2,
            Tab::Plugins => 3,
        }
    }

    fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    fn previous(self) -> Self {
        Self::ALL[(self.index() + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

struct ProjectInfo {
    name: String,
    version: String,
    entry: String,
    root: String,
    root_path: Option<PathBuf>,
    dependencies: Vec<String>,
    found: bool,
}

impl ProjectInfo {
    fn detect() -> Self {
        let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
        let root = find_root(&cwd);
        let (name, version, entry, dependencies, found) = root
            .as_ref()
            .and_then(|root| Manifest::load(root).ok().map(|manifest| (root, manifest)))
            .map(|(_root, manifest)| {
                (
                    manifest.name,
                    manifest.version,
                    manifest.entry,
                    manifest.dependencies.keys().cloned().collect::<Vec<_>>(),
                    true,
                )
            })
            .unwrap_or_else(|| {
                (
                    "scratch".into(),
                    env!("CARGO_PKG_VERSION").into(),
                    "main.coal".into(),
                    Vec::new(),
                    false,
                )
            });
        Self {
            name,
            version,
            entry,
            root: root
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| cwd.display().to_string()),
            root_path: root,
            dependencies,
            found,
        }
    }
}

struct App {
    input: Vec<char>,
    cursor: usize,
    output: Vec<OutputLine>,
    history: Vec<String>,
    history_pos: Option<usize>,
    scroll: u16,
    auto_scroll: bool,
    project: ProjectInfo,
    status: String,
    help: bool,
    header_large: bool,
    quit: bool,
    tab: Tab,
    package_filter: String,
    package_selected: usize,
    package_searching: bool,
    framework_selected: usize,
    plugin_selected: usize,
}

impl App {
    fn new() -> Self {
        let project = ProjectInfo::detect();
        let mut app = Self {
            input: Vec::new(),
            cursor: 0,
            output: Vec::new(),
            history: Vec::new(),
            history_pos: None,
            scroll: 0,
            auto_scroll: true,
            project,
            status: "ready".into(),
            help: false,
            header_large: true,
            quit: false,
            tab: Tab::Repl,
            package_filter: String::new(),
            package_selected: 0,
            package_searching: false,
            framework_selected: 0,
            plugin_selected: 0,
        };
        app.push_info(format!(
            "CharCoal {} · native REPL · type :help for commands",
            env!("CARGO_PKG_VERSION")
        ));
        app.push_info("Enter runs · Ctrl+J inserts a newline · F1 opens help");
        app
    }

    fn input_text(&self) -> String {
        self.input.iter().collect()
    }

    fn set_input(&mut self, text: String) {
        self.input = text.chars().collect();
        self.cursor = self.input.len();
    }

    fn push(&mut self, kind: OutputKind, text: String) {
        for line in text.split('\n') {
            self.output.push(OutputLine {
                kind,
                text: line.to_string(),
            });
        }
        self.auto_scroll = true;
    }

    fn push_info(&mut self, text: impl Into<String>) {
        self.push(OutputKind::Info, text.into());
    }

    fn push_prompt(&mut self, source: &str) {
        for (index, line) in source.lines().enumerate() {
            let prefix = if index == 0 { ">>> " } else { "... " };
            self.output.push(OutputLine {
                kind: OutputKind::Prompt,
                text: format!("{prefix}{line}"),
            });
        }
        self.auto_scroll = true;
    }

    fn submit(&mut self) {
        let source = self.input_text();
        if source.trim().is_empty() {
            return;
        }
        if !self.history.last().is_some_and(|last| last == &source) {
            self.history.push(source.clone());
        }
        self.history_pos = None;
        self.input.clear();
        self.cursor = 0;
        if let Some(command) = source.trim().strip_prefix(':') {
            self.command(command);
            return;
        }
        self.push_prompt(&source);
        self.evaluate(&source);
    }

    fn evaluate(&mut self, source: &str) {
        match run_source_capture(source, "<repl>") {
            Ok(result) => {
                if !result.output.is_empty() {
                    self.push(OutputKind::Output, trim_trailing_newline(&result.output));
                }
                if !matches!(result.value, Value::Null) {
                    self.push(
                        OutputKind::Value,
                        format!("= {}", format_value(result.value)),
                    );
                }
                self.status = "ok".into();
            }
            Err(failure) => {
                if !failure.output.is_empty() {
                    self.push(OutputKind::Output, trim_trailing_newline(&failure.output));
                }
                for diagnostic in failure.diagnostics {
                    let line = diagnostic
                        .line
                        .map(|line| format!(" (line {line})"))
                        .unwrap_or_default();
                    self.push(
                        OutputKind::Error,
                        format!(
                            "{}: {}{} / {}",
                            diagnostic.code, diagnostic.message_en, line, diagnostic.message_ar
                        ),
                    );
                }
                self.status = "error".into();
            }
        }
    }

    fn command(&mut self, command: &str) {
        let mut parts = command.splitn(2, char::is_whitespace);
        let name = parts.next().unwrap_or_default();
        let argument = parts.next().unwrap_or_default().trim();
        match name {
            "help" | "h" | "?" => self.help = true,
            "clear" | "cls" => {
                self.output.clear();
                self.scroll = 0;
                self.status = "cleared".into();
            }
            "logo" => {
                for line in logo_lines() {
                    self.push_info(line.to_string());
                }
                self.push_info(format!("CharCoal {}", env!("CARGO_PKG_VERSION")));
                self.status = "logo".into();
            }
            "header" => {
                self.header_large = !self.header_large;
                self.status = if self.header_large {
                    "header: large".into()
                } else {
                    "header: compact".into()
                };
            }
            "quit" | "q" | "exit" => {
                self.status = "bye".into();
                self.quit = true;
            }
            "project" | "p" => {
                self.push_info(format!("project: {}", self.project.name));
                self.push_info(format!("root: {}", self.project.root));
                self.push_info(format!("entry: {}", self.project.entry));
                self.push_info(format!("packages: {}", self.project.dependencies.len()));
            }
            "packages" | "pkgs" => {
                self.tab = Tab::Packages;
                self.status = "packages".into();
            }
            "frameworks" | "fw" => {
                self.tab = Tab::Frameworks;
                self.status = "frameworks".into();
            }
            "plugins" | "pl" => {
                self.tab = Tab::Plugins;
                self.status = "plugins".into();
            }
            "load" | "open" if !argument.is_empty() => match std::fs::read_to_string(argument) {
                Ok(source) => {
                    self.set_input(source);
                    self.status = format!("loaded {argument}");
                }
                Err(error) => {
                    self.push(
                        OutputKind::Error,
                        format!("cannot load {argument}: {error}"),
                    );
                    self.status = "error".into();
                }
            },
            "" => {}
            other => {
                self.push(OutputKind::Error, format!("unknown command :{other}"));
                self.push_info(
                    "commands: :help :clear :logo :header :project :packages :frameworks :plugins :load <file> :quit",
                );
                self.status = "error".into();
            }
        }
    }

    fn refresh_project(&mut self) {
        self.project = ProjectInfo::detect();
    }

    fn visible_packages(&self) -> Vec<PackageRecord> {
        let query = self.package_filter.to_lowercase();
        catalog()
            .into_iter()
            .filter(|record| {
                query.is_empty()
                    || record.name.to_lowercase().contains(&query)
                    || record.category.to_lowercase().contains(&query)
                    || record.description_en.to_lowercase().contains(&query)
                    || record.description_ar.contains(query.as_str())
            })
            .collect()
    }

    fn selected_package(&self) -> Option<PackageRecord> {
        self.visible_packages().get(self.package_selected).copied()
    }

    fn install_selected_package(&mut self) {
        let Some(record) = self.selected_package() else {
            self.status = "no package selected".into();
            return;
        };
        let Some(root) = self.project.root_path.clone() else {
            self.status = "open a project to install packages".into();
            return;
        };
        match PackageManager::open(&root).and_then(|mut manager| manager.install(record.name)) {
            Ok(result) => {
                self.refresh_project();
                self.status = format!("installed {} {}", result.name, result.version);
            }
            Err(error) => self.status = error.to_string(),
        }
    }

    fn remove_selected_package(&mut self) {
        let Some(record) = self.selected_package() else {
            self.status = "no package selected".into();
            return;
        };
        let Some(root) = self.project.root_path.clone() else {
            self.status = "open a project to remove packages".into();
            return;
        };
        match PackageManager::open(&root).and_then(|mut manager| manager.remove(record.name)) {
            Ok(true) => {
                self.refresh_project();
                self.status = format!("removed {}", record.name);
            }
            Ok(false) => self.status = format!("{} is not installed", record.name),
            Err(error) => self.status = error.to_string(),
        }
    }

    fn selected_framework(&self) -> Option<&'static FrameworkTemplate> {
        frameworks().get(self.framework_selected)
    }

    fn selected_plugin(&self) -> Option<&'static PluginTemplate> {
        plugins().get(self.plugin_selected)
    }

    fn plugin_state(&self, name: &str) -> Option<(bool, usize)> {
        let root = self.project.root_path.as_ref()?;
        let manifest = Manifest::load(root).ok()?;
        manifest
            .plugins
            .iter()
            .find(|plugin| plugin.name == name)
            .map(|plugin| (plugin.enabled, plugin.hooks.len()))
    }

    fn add_selected_plugin(&mut self) {
        let Some(template) = self.selected_plugin() else {
            self.status = "no plugin selected".into();
            return;
        };
        let Some(root) = self.project.root_path.clone() else {
            self.status = "open a project to add plugins".into();
            return;
        };
        match charcoal_pkg::plugins::add_to_project(&root, template.name) {
            Ok(_) => {
                self.refresh_project();
                self.status = format!("added plugin {}", template.name);
            }
            Err(error) => self.status = error.to_string(),
        }
    }

    fn remove_selected_plugin(&mut self) {
        let Some(template) = self.selected_plugin() else {
            self.status = "no plugin selected".into();
            return;
        };
        let Some(root) = self.project.root_path.clone() else {
            self.status = "open a project to remove plugins".into();
            return;
        };
        match charcoal_pkg::plugins::remove_from_project(&root, template.name) {
            Ok(true) => {
                self.refresh_project();
                self.status = format!("removed plugin {}", template.name);
            }
            Ok(false) => self.status = format!("{} is not configured", template.name),
            Err(error) => self.status = error.to_string(),
        }
    }

    fn toggle_selected_plugin(&mut self) {
        let Some(template) = self.selected_plugin() else {
            self.status = "no plugin selected".into();
            return;
        };
        let Some(root) = self.project.root_path.clone() else {
            self.status = "open a project to toggle plugins".into();
            return;
        };
        let mut manifest = match Manifest::load(&root) {
            Ok(manifest) => manifest,
            Err(error) => {
                self.status = error.to_string();
                return;
            }
        };
        let Some(plugin) = manifest
            .plugins
            .iter_mut()
            .find(|plugin| plugin.name == template.name)
        else {
            self.status = format!("{} is not configured", template.name);
            return;
        };
        plugin.enabled = !plugin.enabled;
        let enabled = plugin.enabled;
        match manifest.save(&root) {
            Ok(()) => {
                self.refresh_project();
                self.status = format!(
                    "{} plugin {}",
                    if enabled { "enabled" } else { "disabled" },
                    template.name
                );
            }
            Err(error) => self.status = error.to_string(),
        }
    }

    fn handle_key(&mut self, key: KeyEvent) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if key.code == KeyCode::F(1) {
            self.help = !self.help;
            return true;
        }
        if key.code == KeyCode::F(4) {
            self.header_large = !self.header_large;
            return true;
        }
        if self.help {
            if key.code == KeyCode::Esc {
                self.help = false;
            }
            return true;
        }
        if ctrl {
            let target = match key.code {
                KeyCode::Char('1') | KeyCode::Char('r') => Some(Tab::Repl),
                KeyCode::Char('2') | KeyCode::Char('p') | KeyCode::Char('@') => Some(Tab::Packages),
                KeyCode::Char('3') | KeyCode::Char('f') => Some(Tab::Frameworks),
                KeyCode::Char('4') | KeyCode::Char('g') => Some(Tab::Plugins),
                KeyCode::Tab => Some(self.tab.next()),
                KeyCode::BackTab => Some(self.tab.previous()),
                _ => None,
            };
            if let Some(tab) = target {
                self.tab = tab;
                return true;
            }
        }
        match key.code {
            KeyCode::F(2) => {
                self.tab = self.tab.next();
                return true;
            }
            KeyCode::F(3) => {
                self.tab = self.tab.previous();
                return true;
            }
            _ => {}
        }
        if self.tab != Tab::Repl {
            return self.handle_tab_key(key);
        }
        match (key.code, ctrl) {
            (KeyCode::Char('c'), true) => {
                if self.input.is_empty() {
                    return false;
                }
                self.input.clear();
                self.cursor = 0;
                self.status = "input cleared".into();
            }
            (KeyCode::Char('d'), true) if self.input.is_empty() => return false,
            (KeyCode::Char('l'), true) => {
                self.output.clear();
                self.scroll = 0;
                self.status = "cleared".into();
            }
            (KeyCode::Char('j'), true) => self.insert_char('\n'),
            (KeyCode::Char('a'), true) => self.cursor = 0,
            (KeyCode::Char('e'), true) => self.cursor = self.input.len(),
            (KeyCode::Char('u'), true) => {
                self.input.clear();
                self.cursor = 0;
                self.status = "input cleared".into();
            }
            (KeyCode::Esc, _) => {
                if !self.input.is_empty() {
                    self.input.clear();
                    self.cursor = 0;
                    self.status = "input cleared".into();
                }
            }
            (KeyCode::Enter, _) => {
                if needs_more_input(&self.input_text()) {
                    self.insert_char('\n');
                } else {
                    self.submit();
                }
            }
            (KeyCode::Backspace, _) => self.backspace(),
            (KeyCode::Delete, _) => {
                if self.cursor < self.input.len() {
                    self.input.remove(self.cursor);
                }
            }
            (KeyCode::Left, _) => self.cursor = self.cursor.saturating_sub(1),
            (KeyCode::Right, _) => self.cursor = (self.cursor + 1).min(self.input.len()),
            (KeyCode::Home, _) => self.cursor = 0,
            (KeyCode::End, _) => self.cursor = self.input.len(),
            (KeyCode::Up, _) => self.history_previous(),
            (KeyCode::Down, _) => self.history_next(),
            (KeyCode::PageUp, _) => {
                self.auto_scroll = false;
                self.scroll = self.scroll.saturating_sub(5);
            }
            (KeyCode::PageDown, _) => {
                self.scroll = self.scroll.saturating_add(5);
                self.auto_scroll = false;
            }
            (KeyCode::Tab, _) => {
                self.insert_char(' ');
                self.insert_char(' ');
            }
            (KeyCode::Char(character), false) => self.insert_char(character),
            _ => {}
        }
        true
    }

    fn handle_tab_key(&mut self, key: KeyEvent) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl {
            match key.code {
                KeyCode::Char('c') | KeyCode::Char('d') => return false,
                _ => {}
            }
        }
        match key.code {
            KeyCode::Tab => {
                self.tab = self.tab.next();
                return true;
            }
            KeyCode::BackTab => {
                self.tab = self.tab.previous();
                return true;
            }
            _ => {}
        }
        match self.tab {
            Tab::Repl => {}
            Tab::Packages => {
                if self.package_searching {
                    match key.code {
                        KeyCode::Esc | KeyCode::Enter => self.package_searching = false,
                        KeyCode::Backspace => {
                            self.package_filter.pop();
                            self.clamp_package_selection();
                        }
                        KeyCode::Char(character) if !ctrl => {
                            self.package_filter.push(character);
                            self.clamp_package_selection();
                        }
                        KeyCode::Up => {
                            self.package_selected = self.package_selected.saturating_sub(1)
                        }
                        KeyCode::Down => self.package_selected += 1,
                        _ => {}
                    }
                    self.clamp_package_selection();
                    return true;
                }
                match key.code {
                    KeyCode::Esc => self.tab = Tab::Repl,
                    KeyCode::Char('/') => self.package_searching = true,
                    KeyCode::Up => self.package_selected = self.package_selected.saturating_sub(1),
                    KeyCode::Down => self.package_selected += 1,
                    KeyCode::PageUp => {
                        self.package_selected = self.package_selected.saturating_sub(8)
                    }
                    KeyCode::PageDown => self.package_selected += 8,
                    KeyCode::Home => self.package_selected = 0,
                    KeyCode::End => {
                        self.package_selected = self.visible_packages().len().saturating_sub(1)
                    }
                    KeyCode::Char('i') | KeyCode::Enter => self.install_selected_package(),
                    KeyCode::Char('r') => self.remove_selected_package(),
                    _ => {}
                }
                self.clamp_package_selection();
            }
            Tab::Frameworks => match key.code {
                KeyCode::Esc => self.tab = Tab::Repl,
                KeyCode::Up => self.framework_selected = self.framework_selected.saturating_sub(1),
                KeyCode::Down => {
                    self.framework_selected =
                        (self.framework_selected + 1).min(frameworks().len().saturating_sub(1))
                }
                _ => {}
            },
            Tab::Plugins => match key.code {
                KeyCode::Esc => self.tab = Tab::Repl,
                KeyCode::Up => self.plugin_selected = self.plugin_selected.saturating_sub(1),
                KeyCode::Down => {
                    self.plugin_selected =
                        (self.plugin_selected + 1).min(plugins().len().saturating_sub(1))
                }
                KeyCode::Char('a') | KeyCode::Enter => self.add_selected_plugin(),
                KeyCode::Char('r') => self.remove_selected_plugin(),
                KeyCode::Char('t') => self.toggle_selected_plugin(),
                _ => {}
            },
        }
        true
    }

    fn clamp_package_selection(&mut self) {
        let count = self.visible_packages().len();
        self.package_selected = self.package_selected.min(count.saturating_sub(1));
    }

    fn insert_char(&mut self, character: char) {
        self.input.insert(self.cursor, character);
        self.cursor += 1;
        self.history_pos = None;
    }

    fn backspace(&mut self) {
        if self.cursor > 0 {
            self.cursor -= 1;
            self.input.remove(self.cursor);
            self.history_pos = None;
        }
    }

    fn history_previous(&mut self) {
        if self.history.is_empty() {
            return;
        }
        let next = match self.history_pos {
            None => self.history.len() - 1,
            Some(0) => 0,
            Some(index) => index - 1,
        };
        self.history_pos = Some(next);
        self.set_input(self.history[next].clone());
    }

    fn history_next(&mut self) {
        let Some(index) = self.history_pos else {
            return;
        };
        if index + 1 < self.history.len() {
            self.history_pos = Some(index + 1);
            self.set_input(self.history[index + 1].clone());
        } else {
            self.history_pos = None;
            self.input.clear();
            self.cursor = 0;
        }
    }
}

fn ui(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    frame.render_widget(Block::default().style(Style::default().bg(BG)), area);
    let header = header_height(area.width, area.height, app.header_large);
    let large_header = header > COMPACT_HEADER_HEIGHT;
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(header),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .split(area);
    render_header(frame, chunks[0], app, large_header);
    match app.tab {
        Tab::Repl => {
            let body = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(73), Constraint::Percentage(27)])
                .split(chunks[1]);
            let input_height = (app.input_text().lines().count().max(1) + 2).clamp(5, 11) as u16;
            let main = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Min(5), Constraint::Length(input_height)])
                .split(body[0]);
            render_output(frame, main[0], app);
            render_input(frame, main[1], app);
            render_sidebar(frame, body[1], app);
        }
        Tab::Packages => render_packages(frame, chunks[1], app),
        Tab::Frameworks => render_frameworks(frame, chunks[1], app),
        Tab::Plugins => render_plugins(frame, chunks[1], app),
    }
    render_footer(frame, chunks[2], app);
    if app.help {
        render_help(frame, area);
    }
}

fn render_header(frame: &mut Frame, area: Rect, app: &App, large: bool) {
    let block = Block::default()
        .borders(Borders::BOTTOM)
        .border_style(Style::default().fg(BORDER))
        .style(Style::default().bg(PANEL));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    frame.render_widget(
        Paragraph::new(Text::from(header_lines(app, large, inner.width))),
        inner,
    );
}

fn logo_lines() -> Vec<&'static str> {
    LOGO.lines()
        .map(str::trim_end)
        .filter(|line| !line.trim().is_empty())
        .collect()
}

/// Height of the header in rows. Large only when the terminal is wide/tall
/// enough and the logo never takes more than ~40% of the screen.
fn header_height(width: u16, height: u16, prefer_large: bool) -> u16 {
    if !prefer_large || width < 90 || height < 32 {
        return COMPACT_HEADER_HEIGHT;
    }
    let wanted = logo_lines().len() as u16 + 4;
    let cap = (height * 40 / 100).max(COMPACT_HEADER_HEIGHT);
    if wanted <= cap {
        wanted
    } else {
        COMPACT_HEADER_HEIGHT
    }
}

fn centered(text: &str, width: u16) -> String {
    let pad = (width as usize).saturating_sub(text.chars().count()) / 2;
    format!("{}{text}", " ".repeat(pad))
}

fn project_label(app: &App) -> String {
    if app.project.found {
        format!("{} · v{}", app.project.name, app.project.version)
    } else {
        "scratch session".into()
    }
}

fn tab_spans(app: &App) -> Vec<Span<'static>> {
    let mut tabs = vec![Span::raw("  ")];
    for (index, tab) in Tab::ALL.iter().enumerate() {
        let active = *tab == app.tab;
        tabs.push(Span::styled(
            format!(" {} {} ", index + 1, tab.title()),
            if active {
                Style::default()
                    .fg(BG)
                    .bg(EMBER)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(MUTED).bg(PANEL)
            },
        ));
        tabs.push(Span::raw(" "));
    }
    tabs
}

fn header_lines(app: &App, large: bool, width: u16) -> Vec<Line<'static>> {
    let project = project_label(app);
    let tabs = tab_spans(app);
    let project_line = Line::from(vec![
        Span::styled("  ", Style::default()),
        Span::styled("◇", Style::default().fg(EMBER)),
        Span::styled(
            format!(
                "  {}  ·  entry {}",
                ellipsize(&app.project.root, 46),
                app.project.entry
            ),
            Style::default().fg(MUTED),
        ),
    ]);
    if large {
        let logo = logo_lines();
        let logo_width = logo
            .iter()
            .map(|line| line.chars().count())
            .max()
            .unwrap_or(0);
        let pad = (width as usize).saturating_sub(logo_width) / 2;
        let mut lines: Vec<Line<'static>> = logo
            .iter()
            .map(|line| {
                Line::from(Span::styled(
                    format!("{}{}", " ".repeat(pad), line),
                    Style::default().fg(EMBER).add_modifier(Modifier::BOLD),
                ))
            })
            .collect();
        lines.push(Line::from(Span::styled(
            centered(
                &format!("CharCoal {} · {}", env!("CARGO_PKG_VERSION"), project),
                width,
            ),
            Style::default().fg(TEXT).add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(tabs));
        lines.push(project_line);
        lines
    } else {
        vec![
            Line::from(vec![
                Span::styled(
                    "  CharCoal",
                    Style::default().fg(EMBER).add_modifier(Modifier::BOLD),
                ),
                Span::styled("  native tools", Style::default().fg(MUTED)),
                Span::raw("    "),
                Span::styled(project, Style::default().fg(TEXT)),
            ]),
            Line::from(tabs),
            project_line,
        ]
    }
}

fn render_output(frame: &mut Frame, area: Rect, app: &mut App) {
    let lines: Vec<Line<'static>> = app.output.iter().map(style_output).collect();
    let block = panel(" Output ");
    let inner = block.inner(area);
    let max_scroll = lines.len().saturating_sub(inner.height as usize) as u16;
    if app.auto_scroll {
        app.scroll = max_scroll;
        app.auto_scroll = false;
    }
    app.scroll = app.scroll.min(max_scroll);
    let paragraph = Paragraph::new(Text::from(lines))
        .block(block)
        .wrap(Wrap { trim: false })
        .scroll((app.scroll, 0));
    frame.render_widget(paragraph, area);
}

fn render_input(frame: &mut Frame, area: Rect, app: &mut App) {
    let text = Text::from(highlight(&app.input_text()));
    let block = panel(" Source ").title_bottom(Line::from(Span::styled(
        " Enter run · Ctrl+J newline ",
        Style::default().fg(MUTED),
    )));
    let inner = block.inner(area);
    frame.render_widget(Paragraph::new(text).block(block), area);
    let before: String = app.input[..app.cursor].iter().collect();
    let line = before
        .chars()
        .filter(|character| *character == '\n')
        .count() as u16;
    let column = before.rsplit('\n').next().unwrap_or_default();
    let x = inner
        .x
        .saturating_add(UnicodeWidthStr::width(column) as u16)
        .min(inner.right().saturating_sub(1));
    let y = inner
        .y
        .saturating_add(line)
        .min(inner.bottom().saturating_sub(1));
    frame.set_cursor_position((x, y));
}

fn render_sidebar(frame: &mut Frame, area: Rect, app: &App) {
    let mut lines = vec![
        section("PROJECT"),
        kv("name", &app.project.name),
        kv("root", &ellipsize(&app.project.root, 30)),
        kv("entry", &app.project.entry),
        kv("packages", &app.project.dependencies.len().to_string()),
        Line::from(""),
        section("COMMANDS"),
        command_line(":help", "this panel"),
        command_line(":clear", "clear output"),
        command_line(":project", "project details"),
        command_line(":packages", "package catalog"),
        command_line(":frameworks", "framework catalog"),
        command_line(":plugins", "plugin catalog"),
        command_line(":load <file>", "open a source file"),
        command_line(":quit", "leave the REPL"),
        Line::from(""),
        section("KEYS"),
        command_line("Enter", "run source"),
        command_line("Ctrl+J", "new line"),
        command_line("Up/Down", "history"),
        command_line("PgUp/PgDn", "scroll"),
        command_line("F1", "help"),
        command_line("F2/F3", "next/previous tab"),
        command_line("Ctrl+1..4", "jump to tab"),
        command_line("Ctrl+C", "quit"),
    ];
    if !app.project.dependencies.is_empty() {
        lines.push(Line::from(""));
        lines.push(section("INSTALLED"));
        for dependency in app.project.dependencies.iter().take(6) {
            lines.push(Line::from(vec![
                Span::styled("  • ", Style::default().fg(EMBER)),
                Span::styled(dependency.clone(), Style::default().fg(MUTED)),
            ]));
        }
    }
    let block = panel(" Session ");
    frame.render_widget(
        Paragraph::new(Text::from(lines))
            .block(block)
            .wrap(Wrap { trim: false }),
        area,
    );
}

fn render_packages(frame: &mut Frame, area: Rect, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(64), Constraint::Percentage(36)])
        .split(area);
    let packages = app.visible_packages();
    let selected = if packages.is_empty() {
        None
    } else {
        Some(app.package_selected.min(packages.len() - 1))
    };
    let items: Vec<ListItem<'static>> = packages
        .iter()
        .map(|record| {
            let installed = app
                .project
                .dependencies
                .iter()
                .any(|dependency| dependency == record.name);
            ListItem::new(vec![
                Line::from(vec![
                    Span::styled(
                        if installed { "● " } else { "○ " },
                        Style::default().fg(if installed { GREEN } else { BORDER }),
                    ),
                    Span::styled(
                        record.name.to_string(),
                        Style::default()
                            .fg(if installed { GREEN } else { TEXT })
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(format!("  {}", record.version), Style::default().fg(MUTED)),
                    Span::styled(
                        format!("  {}", record.category),
                        Style::default().fg(YELLOW),
                    ),
                ]),
                Line::from(Span::styled(
                    format!("   {}", record.description_en),
                    Style::default().fg(MUTED),
                )),
            ])
        })
        .collect();
    let title = if app.package_filter.is_empty() {
        " Catalog ".to_string()
    } else {
        format!(" Catalog · /{} ", app.package_filter)
    };
    let hint = if app.package_searching {
        " type to filter · Esc close "
    } else {
        " / search · ↑↓ select · i install · r remove "
    };
    let list = List::new(items)
        .block(
            panel(&title).title_bottom(Line::from(Span::styled(hint, Style::default().fg(MUTED)))),
        )
        .highlight_style(
            Style::default()
                .bg(Color::Rgb(52, 42, 35))
                .fg(TEXT)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▌ ");
    let mut state = ListState::default();
    state.select(selected);
    frame.render_stateful_widget(list, chunks[0], &mut state);

    let detail = match selected.and_then(|index| packages.get(index)) {
        Some(record) => {
            let installed = app
                .project
                .dependencies
                .iter()
                .any(|dependency| dependency == record.name);
            Text::from(vec![
                Line::from(Span::styled(
                    record.name.to_string(),
                    Style::default().fg(EMBER).add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    format!("version {} · {}", record.version, record.category),
                    Style::default().fg(MUTED),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    record.description_en,
                    Style::default().fg(TEXT),
                )),
                Line::from(Span::styled(
                    record.description_ar,
                    Style::default().fg(MUTED),
                )),
                Line::from(""),
                kv("installed", if installed { "yes" } else { "no" }),
                Line::from(Span::styled(
                    format!("source: packages/{}.coal", record.name),
                    Style::default().fg(MUTED),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    if installed {
                        "r removes it from this project"
                    } else {
                        "i installs it into this project"
                    },
                    Style::default().fg(CYAN),
                )),
            ])
        }
        None => Text::from(vec![
            Line::from(Span::styled(
                "No packages match the filter.",
                Style::default().fg(MUTED),
            )),
            Line::from(""),
            Line::from(Span::styled(
                "Press / and type another name or category.",
                Style::default().fg(CYAN),
            )),
        ]),
    };
    frame.render_widget(
        Paragraph::new(detail)
            .block(panel(" Package "))
            .wrap(Wrap { trim: false }),
        chunks[1],
    );
}

fn render_frameworks(frame: &mut Frame, area: Rect, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(42), Constraint::Percentage(58)])
        .split(area);
    let templates = frameworks();
    let selected = app
        .framework_selected
        .min(templates.len().saturating_sub(1));
    let items: Vec<ListItem<'static>> = templates
        .iter()
        .map(|template| {
            ListItem::new(vec![
                Line::from(vec![
                    Span::styled(
                        template.name.to_string(),
                        Style::default().fg(EMBER).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!("  {}", template.version),
                        Style::default().fg(MUTED),
                    ),
                ]),
                Line::from(Span::styled(
                    format!("   {}", template.description_en),
                    Style::default().fg(MUTED),
                )),
            ])
        })
        .collect();
    let list = List::new(items)
        .block(panel(" Frameworks ").title_bottom(Line::from(Span::styled(
            " ↑↓ select · Esc back to REPL ",
            Style::default().fg(MUTED),
        ))))
        .highlight_style(
            Style::default()
                .bg(Color::Rgb(52, 42, 35))
                .fg(TEXT)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▌ ");
    let mut state = ListState::default();
    state.select(Some(selected));
    frame.render_stateful_widget(list, chunks[0], &mut state);

    let detail = if let Some(template) = app.selected_framework() {
        let mut lines = vec![
            Line::from(Span::styled(
                template.name.to_string(),
                Style::default().fg(EMBER).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                format!("version {}", template.version),
                Style::default().fg(MUTED),
            )),
            Line::from(""),
            Line::from(Span::styled(
                template.description_en,
                Style::default().fg(TEXT),
            )),
            Line::from(Span::styled(
                template.description_ar,
                Style::default().fg(MUTED),
            )),
            Line::from(""),
            section("DEPENDENCIES"),
        ];
        if template.dependencies.is_empty() {
            lines.push(Line::from(Span::styled(
                "  none",
                Style::default().fg(MUTED),
            )));
        } else {
            for dependency in template.dependencies {
                lines.push(Line::from(vec![
                    Span::styled("  • ", Style::default().fg(EMBER)),
                    Span::styled(*dependency, Style::default().fg(TEXT)),
                ]));
            }
        }
        lines.push(Line::from(""));
        lines.push(section("FILES"));
        for (path, _) in template.files {
            lines.push(Line::from(vec![
                Span::styled("  • ", Style::default().fg(EMBER)),
                Span::styled(*path, Style::default().fg(MUTED)),
            ]));
        }
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            format!("charcoal new my-app --framework {}", template.name),
            Style::default().fg(CYAN),
        )));
        Text::from(lines)
    } else {
        Text::from("No framework selected.")
    };
    frame.render_widget(
        Paragraph::new(detail)
            .block(panel(" Framework "))
            .wrap(Wrap { trim: false }),
        chunks[1],
    );
}

fn render_plugins(frame: &mut Frame, area: Rect, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(48), Constraint::Percentage(52)])
        .split(area);
    let templates = plugins();
    let selected = app.plugin_selected.min(templates.len().saturating_sub(1));
    let items: Vec<ListItem<'static>> = templates
        .iter()
        .map(|template| {
            let state = app.plugin_state(template.name);
            let (marker, color) = match state {
                Some((true, _)) => ("● ", GREEN),
                Some((false, _)) => ("○ ", YELLOW),
                None => ("· ", BORDER),
            };
            ListItem::new(vec![
                Line::from(vec![
                    Span::styled(marker, Style::default().fg(color)),
                    Span::styled(
                        template.name.to_string(),
                        Style::default().fg(color).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!("  {}", template.version),
                        Style::default().fg(MUTED),
                    ),
                ]),
                Line::from(Span::styled(
                    format!("   {}", template.description_en),
                    Style::default().fg(MUTED),
                )),
            ])
        })
        .collect();
    let list = List::new(items)
        .block(panel(" Plugins ").title_bottom(Line::from(Span::styled(
            " ↑↓ select · a add · r remove · t toggle ",
            Style::default().fg(MUTED),
        ))))
        .highlight_style(
            Style::default()
                .bg(Color::Rgb(52, 42, 35))
                .fg(TEXT)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▌ ");
    let mut state = ListState::default();
    state.select(Some(selected));
    frame.render_stateful_widget(list, chunks[0], &mut state);

    let detail = if let Some(template) = app.selected_plugin() {
        let configured = app.plugin_state(template.name);
        let mut lines = vec![
            Line::from(Span::styled(
                template.name.to_string(),
                Style::default().fg(EMBER).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                format!("version {}", template.version),
                Style::default().fg(MUTED),
            )),
            Line::from(""),
            Line::from(Span::styled(
                template.description_en,
                Style::default().fg(TEXT),
            )),
            Line::from(Span::styled(
                template.description_ar,
                Style::default().fg(MUTED),
            )),
            Line::from(""),
            section("HOOKS"),
        ];
        for hook in template.hooks {
            lines.push(Line::from(vec![
                Span::styled("  • ", Style::default().fg(EMBER)),
                Span::styled(*hook, Style::default().fg(TEXT)),
            ]));
        }
        lines.push(Line::from(""));
        lines.push(section("STATUS"));
        match configured {
            Some((true, count)) => lines.push(Line::from(Span::styled(
                format!("  enabled · {count} hooks"),
                Style::default().fg(GREEN),
            ))),
            Some((false, count)) => lines.push(Line::from(Span::styled(
                format!("  disabled · {count} hooks"),
                Style::default().fg(YELLOW),
            ))),
            None => lines.push(Line::from(Span::styled(
                "  not configured in this project",
                Style::default().fg(MUTED),
            ))),
        }
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "a add · r remove · t toggle",
            Style::default().fg(CYAN),
        )));
        Text::from(lines)
    } else {
        Text::from("No plugin selected.")
    };
    frame.render_widget(
        Paragraph::new(detail)
            .block(panel(" Plugin "))
            .wrap(Wrap { trim: false }),
        chunks[1],
    );
}

fn render_footer(frame: &mut Frame, area: Rect, app: &App) {
    let hint = match app.tab {
        Tab::Repl => "Ctrl+L clear",
        Tab::Packages if app.package_searching => "typing filter · Esc close",
        Tab::Packages => "i install · r remove · / search",
        Tab::Frameworks => "↑↓ select · F2/F3 tabs",
        Tab::Plugins => "a add · r remove · t toggle",
    };
    let line = Line::from(vec![
        Span::styled(" Ctrl+C ", key_style()),
        Span::styled("quit  ", Style::default().fg(MUTED)),
        Span::styled(" F1 ", key_style()),
        Span::styled("help  ", Style::default().fg(MUTED)),
        Span::styled(" F2/F3 ", key_style()),
        Span::styled("tabs  ", Style::default().fg(MUTED)),
        Span::styled(" F4 ", key_style()),
        Span::styled("header  ", Style::default().fg(MUTED)),
        Span::styled(format!(" {hint} "), Style::default().fg(CYAN)),
        Span::styled("  status: ", Style::default().fg(MUTED)),
        Span::styled(
            app.status.clone(),
            Style::default().fg(if app.status == "error" { RED } else { GREEN }),
        ),
    ]);
    frame.render_widget(
        Paragraph::new(line)
            .alignment(Alignment::Left)
            .style(Style::default().bg(PANEL)),
        area,
    );
}

fn render_help(frame: &mut Frame, area: Rect) {
    let area = centered_rect(78, 78, area);
    frame.render_widget(Clear, area);
    let lines = vec![
        Line::from(vec![
            Span::styled(
                "CharCoal",
                Style::default().fg(EMBER).add_modifier(Modifier::BOLD),
            ),
            Span::styled("  quick reference", Style::default().fg(MUTED)),
        ]),
        Line::from(""),
        section("RUNNING CODE"),
        command_line("Enter", "run the current source"),
        command_line("Ctrl+J", "insert a newline without running"),
        command_line("Up/Down", "walk through submitted history"),
        command_line("F1 / Esc", "close this panel"),
        Line::from(""),
        section("TABS"),
        command_line("F2 / F3", "next / previous tab"),
        command_line("F4", "toggle large / compact header"),
        command_line("Ctrl+1..4", "jump to a tab"),
        command_line("Ctrl+R/P/F/G", "REPL / packages / frameworks / plugins"),
        command_line("Tab / Shift+Tab", "cycle tabs outside the REPL"),
        command_line("Esc", "return to the REPL"),
        Line::from(""),
        section("COMMANDS"),
        command_line(":help", "show this panel"),
        command_line(":clear", "clear the output pane"),
        command_line(":logo", "reprint the wordmark"),
        command_line(":header", "toggle large / compact header"),
        command_line(":project", "show project metadata"),
        command_line(":packages", "open the package catalog"),
        command_line(":frameworks", "open the framework catalog"),
        command_line(":plugins", "open the plugin catalog"),
        command_line(":load <file>", "load a .coal file into the editor"),
        command_line(":quit", "leave the REPL"),
        Line::from(""),
        section("SYNTAX"),
        Line::from(Span::styled(
            "  func add a b:\n    return a + b\n\n  for each item in [1, 2, 3] {\n    show item\n  }",
            Style::default().fg(TEXT),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "  Packages: charcoal pkg install <name>",
            Style::default().fg(MUTED),
        )),
    ];
    let block = panel(" Help ")
        .border_style(Style::default().fg(EMBER))
        .title_bottom(Line::from(Span::styled(
            " Esc closes ",
            Style::default().fg(MUTED),
        )));
    frame.render_widget(
        Paragraph::new(Text::from(lines))
            .block(block)
            .wrap(Wrap { trim: false }),
        area,
    );
}

fn panel(title: &str) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(BORDER))
        .title(Line::from(Span::styled(
            format!(" {title} "),
            Style::default().fg(EMBER).add_modifier(Modifier::BOLD),
        )))
        .style(Style::default().bg(PANEL))
}

fn section(title: &str) -> Line<'static> {
    Line::from(Span::styled(
        format!("  {title}"),
        Style::default().fg(EMBER).add_modifier(Modifier::BOLD),
    ))
}

fn kv(label: &str, value: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("  {label:<10}"), Style::default().fg(MUTED)),
        Span::styled(value.to_string(), Style::default().fg(TEXT)),
    ])
}

fn command_line(command: &str, description: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("  {command:<12}"), Style::default().fg(CYAN)),
        Span::styled(description.to_string(), Style::default().fg(MUTED)),
    ])
}

fn key_style() -> Style {
    Style::default()
        .fg(TEXT)
        .bg(Color::Rgb(52, 42, 35))
        .add_modifier(Modifier::BOLD)
}

fn style_output(line: &OutputLine) -> Line<'static> {
    match line.kind {
        OutputKind::Prompt => {
            let (prefix, rest) = line.text.split_at(line.text.len().min(4));
            Line::from(vec![
                Span::styled(
                    prefix.to_string(),
                    Style::default().fg(EMBER).add_modifier(Modifier::BOLD),
                ),
                Span::styled(rest.to_string(), Style::default().fg(TEXT)),
            ])
        }
        OutputKind::Output => {
            Line::from(Span::styled(line.text.clone(), Style::default().fg(TEXT)))
        }
        OutputKind::Value => Line::from(Span::styled(line.text.clone(), Style::default().fg(CYAN))),
        OutputKind::Error => Line::from(Span::styled(line.text.clone(), Style::default().fg(RED))),
        OutputKind::Info => Line::from(Span::styled(line.text.clone(), Style::default().fg(MUTED))),
    }
}

fn highlight(source: &str) -> Vec<Line<'static>> {
    if source.is_empty() {
        return vec![Line::from("")];
    }
    source.lines().map(highlight_line).collect()
}

fn highlight_line(line: &str) -> Line<'static> {
    let characters: Vec<char> = line.chars().collect();
    let mut spans = Vec::new();
    let mut index = 0;
    while index < characters.len() {
        let character = characters[index];
        if character == '/' && characters.get(index + 1) == Some(&'/') {
            spans.push(Span::styled(
                characters[index..].iter().collect::<String>(),
                Style::default().fg(MUTED),
            ));
            break;
        }
        if character == '"' || character == '\'' {
            let quote = character;
            let start = index;
            index += 1;
            while index < characters.len() {
                if characters[index] == '\\' {
                    index += 2;
                    continue;
                }
                let current = characters[index];
                index += 1;
                if current == quote {
                    break;
                }
            }
            spans.push(Span::styled(
                characters[start..index.min(characters.len())]
                    .iter()
                    .collect::<String>(),
                Style::default().fg(GREEN),
            ));
            continue;
        }
        if character.is_ascii_digit() {
            let start = index;
            index += 1;
            while index < characters.len()
                && (characters[index].is_ascii_digit()
                    || characters[index] == '.'
                    || characters[index] == '_')
            {
                index += 1;
            }
            spans.push(Span::styled(
                characters[start..index].iter().collect::<String>(),
                Style::default().fg(CYAN),
            ));
            continue;
        }
        if character.is_alphabetic() || character == '_' {
            let start = index;
            index += 1;
            while index < characters.len()
                && (characters[index].is_alphanumeric() || characters[index] == '_')
            {
                index += 1;
            }
            let word: String = characters[start..index].iter().collect();
            let style = if is_keyword(&word) {
                Style::default().fg(EMBER).add_modifier(Modifier::BOLD)
            } else if matches!(word.as_str(), "true" | "false" | "null") {
                Style::default().fg(YELLOW)
            } else {
                Style::default().fg(TEXT)
            };
            spans.push(Span::styled(word, style));
            continue;
        }
        let style = if "{}[]()".contains(character) {
            Style::default().fg(YELLOW)
        } else if "=+-*/<>!&|:,".contains(character) {
            Style::default().fg(EMBER)
        } else {
            Style::default().fg(TEXT)
        };
        spans.push(Span::styled(character.to_string(), style));
        index += 1;
    }
    Line::from(spans)
}

fn is_keyword(word: &str) -> bool {
    matches!(
        word,
        "func"
            | "fn"
            | "function"
            | "method"
            | "return"
            | "ret"
            | "if"
            | "else"
            | "otherwise"
            | "then"
            | "while"
            | "repeat"
            | "for"
            | "each"
            | "in"
            | "from"
            | "to"
            | "loop"
            | "break"
            | "continue"
            | "show"
            | "print"
            | "set"
            | "let"
            | "try"
            | "match"
            | "catch"
            | "throw"
            | "raise"
            | "class"
            | "inherit"
            | "me"
            | "input"
            | "use"
            | "and"
            | "or"
            | "not"
            | "is"
    )
}

fn needs_more_input(source: &str) -> bool {
    let trimmed = source.trim_end();
    if trimmed.ends_with(':') {
        return true;
    }
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut characters = trimmed.chars().peekable();
    while let Some(character) = characters.next() {
        if let Some(active) = quote {
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == active {
                quote = None;
            }
            continue;
        }
        if character == '/' && characters.peek() == Some(&'/') {
            break;
        }
        match character {
            '"' | '\'' => quote = Some(character),
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
    }
    depth > 0
}

fn trim_trailing_newline(text: &str) -> String {
    text.trim_end_matches('\n').to_string()
}

fn format_value(value: Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(value) => value.to_string(),
        Value::Int(value) => value.to_string(),
        Value::Float(value) => value.to_string(),
        Value::Obj(_) => "<object>".into(),
    }
}

fn ellipsize(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let tail: String = text
        .chars()
        .rev()
        .take(max.saturating_sub(1))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("…{tail}")
}

fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1])[1]
}

#[cfg(test)]
mod tests {
    use super::{App, Tab, needs_more_input, ui};
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    #[test]
    fn renders_dashboard_without_panicking() {
        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::new();
        terminal.draw(|frame| ui(frame, &mut app)).unwrap();
    }

    #[test]
    fn switches_tabs_with_f2_and_ctrl_digits() {
        let mut app = App::new();
        app.handle_key(KeyEvent::new(KeyCode::F(2), KeyModifiers::NONE));
        assert_eq!(app.tab, Tab::Packages);
        app.handle_key(KeyEvent::new(KeyCode::F(2), KeyModifiers::NONE));
        assert_eq!(app.tab, Tab::Frameworks);
        app.handle_key(KeyEvent::new(KeyCode::Char('4'), KeyModifiers::CONTROL));
        assert_eq!(app.tab, Tab::Plugins);
        app.handle_key(KeyEvent::new(KeyCode::F(3), KeyModifiers::NONE));
        assert_eq!(app.tab, Tab::Frameworks);
    }

    fn buffer_text(terminal: &Terminal<TestBackend>) -> String {
        terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect()
    }

    fn has_braille(text: &str) -> bool {
        text.chars().any(|c| ('\u{2800}'..='\u{28ff}').contains(&c))
    }

    #[test]
    fn header_is_large_only_when_it_fits() {
        assert_eq!(super::header_height(120, 40, true), 10);
        assert_eq!(super::header_height(80, 24, true), 4);
        assert_eq!(super::header_height(120, 40, false), 4);
        assert_eq!(super::header_height(120, 20, true), 4);
    }

    #[test]
    fn renders_large_logo_at_120x40() {
        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::new();
        terminal.draw(|frame| ui(frame, &mut app)).unwrap();
        let text = buffer_text(&terminal);
        assert!(
            has_braille(&text),
            "large header shows the Braille wordmark"
        );
        assert!(text.contains("CharCoal"));
        assert!(text.contains("Packages"));
        app.handle_key(KeyEvent::new(KeyCode::F(2), KeyModifiers::NONE));
        assert_eq!(app.tab, Tab::Packages);
    }

    #[test]
    fn falls_back_to_compact_header_at_80x24() {
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = App::new();
        terminal.draw(|frame| ui(frame, &mut app)).unwrap();
        let text = buffer_text(&terminal);
        assert!(!has_braille(&text), "compact header hides the wordmark");
        assert!(text.contains("native tools"));
        assert!(text.contains("Packages"));
    }

    #[test]
    fn logo_and_header_commands_and_f4() {
        let mut app = App::new();
        app.command("logo");
        assert!(app.output.iter().any(|line| has_braille(&line.text)));
        let before = app.header_large;
        app.command("header");
        assert_eq!(app.header_large, !before);
        app.handle_key(KeyEvent::new(KeyCode::F(4), KeyModifiers::NONE));
        assert_eq!(app.header_large, before);
    }

    #[test]
    #[ignore = "writes preview snapshots"]
    fn write_preview_snapshots() {
        for (width, height, name) in [
            (120u16, 40u16, "tui-large.txt"),
            (80, 24, "tui-compact.txt"),
        ] {
            let backend = TestBackend::new(width, height);
            let mut terminal = Terminal::new(backend).unwrap();
            let mut app = App::new();
            terminal.draw(|frame| ui(frame, &mut app)).unwrap();
            let buffer = terminal.backend().buffer();
            let mut out = String::new();
            for row in buffer.content().chunks(width as usize) {
                for cell in row {
                    out.push_str(cell.symbol());
                }
                out.push('\n');
            }
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../preview");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(name), out).unwrap();
        }
    }

    #[test]
    fn detects_open_blocks() {
        assert!(needs_more_input("func add a b:"));
        assert!(needs_more_input("if true {"));
        assert!(needs_more_input("func add a b {\n  return a + b"));
        assert!(!needs_more_input("show 1 + 2"));
        assert!(!needs_more_input("show \"{\""));
        assert!(!needs_more_input("if true {\n  show 1\n}"));
    }
}
