use std::io::{self, Stdout};
use std::time::Duration;

use charcoal_pkg::{Manifest, find_root};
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
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap};
use unicode_width::UnicodeWidthStr;

const BG: Color = Color::Rgb(17, 15, 14);
const PANEL: Color = Color::Rgb(24, 21, 19);
const BORDER: Color = Color::Rgb(72, 58, 48);
const EMBER: Color = Color::Rgb(251, 146, 60);
const TEXT: Color = Color::Rgb(231, 229, 228);
const MUTED: Color = Color::Rgb(168, 162, 158);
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

struct ProjectInfo {
    name: String,
    version: String,
    entry: String,
    root: String,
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
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| cwd.display().to_string()),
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
    quit: bool,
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
            quit: false,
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
                if self.project.dependencies.is_empty() {
                    self.push_info("no packages installed in this project");
                } else {
                    self.push_info(format!(
                        "installed packages ({}):",
                        self.project.dependencies.len()
                    ));
                    let dependencies = self.project.dependencies.clone();
                    for dependency in dependencies {
                        self.push_info(format!("  {dependency}"));
                    }
                }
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
                self.push_info("commands: :help :clear :project :packages :load <file> :quit");
                self.status = "error".into();
            }
        }
    }

    fn handle_key(&mut self, key: KeyEvent) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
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
            (KeyCode::F(1), _) => self.help = !self.help,
            (KeyCode::Esc, _) => {
                if self.help {
                    self.help = false;
                } else if !self.input.is_empty() {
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
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .split(area);
    render_header(frame, chunks[0], app);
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
    render_footer(frame, chunks[2], app);
    if app.help {
        render_help(frame, area);
    }
}

fn render_header(frame: &mut Frame, area: Rect, app: &App) {
    let block = Block::default()
        .borders(Borders::BOTTOM)
        .border_style(Style::default().fg(BORDER))
        .style(Style::default().bg(PANEL));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let project = if app.project.found {
        format!("{} · v{}", app.project.name, app.project.version)
    } else {
        "scratch session".into()
    };
    let lines = Text::from(vec![
        Line::from(vec![
            Span::styled(
                "  CharCoal",
                Style::default().fg(EMBER).add_modifier(Modifier::BOLD),
            ),
            Span::styled("  native REPL", Style::default().fg(MUTED)),
            Span::raw("    "),
            Span::styled(project, Style::default().fg(TEXT)),
        ]),
        Line::from(vec![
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
        ]),
    ]);
    frame.render_widget(Paragraph::new(lines), inner);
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
        command_line(":packages", "installed packages"),
        command_line(":load <file>", "open a source file"),
        command_line(":quit", "leave the REPL"),
        Line::from(""),
        section("KEYS"),
        command_line("Enter", "run source"),
        command_line("Ctrl+J", "new line"),
        command_line("Up/Down", "history"),
        command_line("PgUp/PgDn", "scroll"),
        command_line("F1", "help"),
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

fn render_footer(frame: &mut Frame, area: Rect, app: &App) {
    let line = Line::from(vec![
        Span::styled(" Ctrl+C ", key_style()),
        Span::styled("quit  ", Style::default().fg(MUTED)),
        Span::styled(" F1 ", key_style()),
        Span::styled("help  ", Style::default().fg(MUTED)),
        Span::styled(" Ctrl+L ", key_style()),
        Span::styled("clear  ", Style::default().fg(MUTED)),
        Span::styled(" status: ", Style::default().fg(MUTED)),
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
        section("COMMANDS"),
        command_line(":help", "show this panel"),
        command_line(":clear", "clear the output pane"),
        command_line(":project", "show project metadata"),
        command_line(":packages", "list installed packages"),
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
    use super::{App, needs_more_input, ui};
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
    fn detects_open_blocks() {
        assert!(needs_more_input("func add a b:"));
        assert!(needs_more_input("if true {"));
        assert!(needs_more_input("func add a b {\n  return a + b"));
        assert!(!needs_more_input("show 1 + 2"));
        assert!(!needs_more_input("show \"{\""));
        assert!(!needs_more_input("if true {\n  show 1\n}"));
    }
}
