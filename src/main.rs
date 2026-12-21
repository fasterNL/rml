// Copyright (c) 2026 Mus. Licensed under the MIT License.
// See LICENSE file for full license text.

mod cli;

#[tokio::main]
async fn main() {
    if !cli::handle_cli().await {
        use clap::CommandFactory;
        cli::Cli::command().print_help().unwrap();
    }
}
