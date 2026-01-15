use crossterm::{
    cursor::{MoveTo, Show, Hide},
    event::{self, Event, KeyCode, KeyEvent, KeyModifiers},
    execute,
    style::Print,
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};
use std::io::{self, Write};
use std::path::PathBuf;

/// Editor state: buffer, cursor position, and file path
struct Editor {
    /// Text buffer: each String is a line
    buffer: Vec<String>,
    /// Cursor row (0-indexed)
    row: usize,
    /// Cursor column (0-indexed, in characters, not bytes)
    col: usize,
    /// Path to the file being edited
    file_path: Option<PathBuf>,
}

impl Editor {
    fn new() -> Self {
        Editor {
            buffer: vec![String::new()], // Start with one empty line
            row: 0,
            col: 0,
            file_path: None,
        }
    }

    /// Load a file into the buffer
    fn load_file(&mut self, path: &str) -> io::Result<()> {
        let content = std::fs::read_to_string(path)?;
        if content.is_empty() {
            self.buffer = vec![String::new()];
        } else {
            // Split by newlines, preserving empty lines
            self.buffer = content.lines().map(|s| s.to_string()).collect();
            // If file doesn't end with newline, add empty line at end
            if !content.ends_with('\n') && !self.buffer.is_empty() {
                // Last line already exists, but we might want to ensure it's there
            } else if content.ends_with('\n') {
                self.buffer.push(String::new());
            }
        }
        self.file_path = Some(PathBuf::from(path));
        self.row = 0;
        self.col = 0;
        Ok(())
    }

    /// Save buffer to file
    fn save_file(&self) -> io::Result<()> {
        if let Some(ref path) = self.file_path {
            let content = self.buffer.join("\n");
            std::fs::write(path, content)?;
        }
        Ok(())
    }

    /// Get current line length (in characters)
    fn current_line_len(&self) -> usize {
        if self.row < self.buffer.len() {
            self.buffer[self.row].len()
        } else {
            0
        }
    }

    /// Insert a character at cursor position
    fn insert_char(&mut self, c: char) {
        if self.row >= self.buffer.len() {
            // Pad with empty lines if needed
            while self.buffer.len() <= self.row {
                self.buffer.push(String::new());
            }
        }
        let line = &mut self.buffer[self.row];
        let col = self.col.min(line.len()); // Clamp column to line length
        line.insert(col, c);
        self.col += 1;
    }

    /// Split line at cursor position (for Enter key)
    fn split_line(&mut self) {
        if self.row >= self.buffer.len() {
            // Pad with empty lines if needed
            while self.buffer.len() <= self.row {
                self.buffer.push(String::new());
            }
        }
        let line = &mut self.buffer[self.row];
        let col = self.col.min(line.len());
        let remainder = line[col..].to_string();
        line.truncate(col);
        self.buffer.insert(self.row + 1, remainder);
        self.row += 1;
        self.col = 0;
    }

    /// Delete character before cursor (backspace)
    fn delete_backward(&mut self) {
        if self.col > 0 {
            // Delete within current line
            let line = &mut self.buffer[self.row];
            let col = self.col.min(line.len());
            if col > 0 {
                line.remove(col - 1);
                self.col -= 1;
            }
        } else if self.row > 0 {
            // Move to end of previous line
            let current_line = self.buffer.remove(self.row);
            self.row -= 1;
            self.col = self.buffer[self.row].len();
            self.buffer[self.row].push_str(&current_line);
        }
    }

    /// Move cursor up
    fn move_up(&mut self) {
        if self.row > 0 {
            self.row -= 1;
            self.col = self.col.min(self.current_line_len());
        }
    }

    /// Move cursor down
    fn move_down(&mut self) {
        if self.row < self.buffer.len().saturating_sub(1) {
            self.row += 1;
            self.col = self.col.min(self.current_line_len());
        }
    }

    /// Move cursor left
    fn move_left(&mut self) {
        if self.col > 0 {
            self.col -= 1;
        } else if self.row > 0 {
            // Move to end of previous line
            self.row -= 1;
            self.col = self.current_line_len();
        }
    }

    /// Move cursor right
    fn move_right(&mut self) {
        let line_len = self.current_line_len();
        if self.col < line_len {
            self.col += 1;
        } else if self.row < self.buffer.len().saturating_sub(1) {
            // Move to start of next line
            self.row += 1;
            self.col = 0;
        }
    }
}

/// Terminal rendering functions
struct Terminal;

impl Terminal {
    /// Initialize terminal (raw mode, alternate screen)
    fn init() -> io::Result<()> {
        terminal::enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen, Hide)?;
        Ok(())
    }

    /// Cleanup terminal (restore normal mode)
    fn cleanup() -> io::Result<()> {
        let mut stdout = io::stdout();
        execute!(stdout, Show, LeaveAlternateScreen)?;
        terminal::disable_raw_mode()?;
        Ok(())
    }

    /// Clear screen and render buffer
    fn render(editor: &Editor) -> io::Result<()> {
        let mut stdout = io::stdout();
        execute!(stdout, Clear(ClearType::All), MoveTo(0, 0))?;

        // Render each line
        for (i, line) in editor.buffer.iter().enumerate() {
            execute!(stdout, MoveTo(0, i as u16), Print(line))?;
        }

        // Position cursor
        let row = editor.row.min(editor.buffer.len().saturating_sub(1));
        let col = editor.col.min(editor.buffer[row].len());
        execute!(stdout, MoveTo(col as u16, row as u16))?;

        stdout.flush()?;
        Ok(())
    }
}

fn main() -> io::Result<()> {
    // Initialize terminal
    Terminal::init()?;

    // Create editor
    let mut editor = Editor::new();

    // Load file if provided as argument
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 {
        if let Err(e) = editor.load_file(&args[1]) {
            // If file doesn't exist, create empty buffer
            editor.file_path = Some(PathBuf::from(&args[1]));
            eprintln!("Warning: Could not load file: {}", e);
        }
    }

    // Main editor loop
    loop {
        // Render current state
        Terminal::render(&editor)?;

        // Wait for key event
        match event::read()? {
            Event::Key(KeyEvent {
                code: KeyCode::Char('q'),
                modifiers: KeyModifiers::CONTROL,
                ..
            }) => {
                // Ctrl+Q to quit
                break;
            }
            Event::Key(KeyEvent {
                code: KeyCode::Char('s'),
                modifiers: KeyModifiers::CONTROL,
                ..
            }) => {
                // Ctrl+S to save
                editor.save_file()?;
            }
            Event::Key(KeyEvent {
                code: KeyCode::Up,
                ..
            }) => {
                editor.move_up();
            }
            Event::Key(KeyEvent {
                code: KeyCode::Down,
                ..
            }) => {
                editor.move_down();
            }
            Event::Key(KeyEvent {
                code: KeyCode::Left,
                ..
            }) => {
                editor.move_left();
            }
            Event::Key(KeyEvent {
                code: KeyCode::Right,
                ..
            }) => {
                editor.move_right();
            }
            Event::Key(KeyEvent {
                code: KeyCode::Backspace,
                ..
            }) => {
                editor.delete_backward();
            }
            Event::Key(KeyEvent {
                code: KeyCode::Enter,
                ..
            }) => {
                editor.split_line();
            }
            Event::Key(KeyEvent {
                code: KeyCode::Char(c),
                ..
            }) => {
                editor.insert_char(c);
            }
            _ => {}
        }
    }

    // Cleanup terminal
    Terminal::cleanup()?;
    Ok(())
}
