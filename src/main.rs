// Copyright (c) 2026 Mus. Licensed under the MIT License.
// See LICENSE file for full license text.

mod cli;
#[cfg(feature = "tui")]
mod tui;

#[tokio::main]
async fn main() {
    use clap::CommandFactory;
    clap_complete::CompleteEnv::with_factory(cli::Cli::command).complete();
    if !cli::handle_cli().await {
        cli::Cli::command().print_help().unwrap();
    }
}
