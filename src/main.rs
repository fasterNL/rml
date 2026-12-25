// Copyright (c) 2026 Mus. Licensed under the MIT License.
// See LICENSE file for full license text.

mod cli;
#[cfg(feature = "gui")]
mod gui;
mod icons;
#[cfg(any(feature = "tui", feature = "gui"))]
mod shared;
mod themes;
#[cfg(feature = "tui")]
mod tui;

fn main() {
    cli::pipe::guard(run);
}

#[tokio::main]
async fn run() {
    use clap::CommandFactory;
    // Before anything reads the config, completion included
    cli::apply_path_environment();
    clap_complete::CompleteEnv::with_factory(cli::Cli::command)
        .shells(cli::powershell::SHELLS)
        .complete();
    if !cli::handle_cli().await {
        // Fails only if the output is gone
        let _ = cli::Cli::command().print_help();
    }
}
