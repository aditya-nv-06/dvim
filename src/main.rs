mod ai;
mod api;
mod buffer;
mod clipboard;
mod editor;
mod extensions;
mod folds;
mod git;
mod input;
mod jobs;
mod layout;
mod lsp;
mod picker;
mod syntax;
mod terminal;
mod theme;
mod toolbox;
mod tree;
mod user_state;
mod view;

use editor::Editor;
use std::env;
use std::path::PathBuf;

fn main() {
    toolbox::prepare_tool_path();
    let mut args = env::args_os().skip(1);
    let path = args.next().map(PathBuf::from);
    let mut editor = Editor::new(path);
    if let Err(error) = editor.run() {
        eprintln!("dvim: {error}");
        std::process::exit(1);
    }
}
