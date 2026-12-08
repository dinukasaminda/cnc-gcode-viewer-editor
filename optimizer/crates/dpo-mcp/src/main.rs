//! `dpo-mcp`: the Dhorix MCP server over stdio, plus CLI parity commands.
//!
//! stdout carries only protocol messages (or a `call` result); diagnostics go
//! to stderr.
use clap::{Parser, Subcommand};
use dpo_mcp::workspace::Workspace;
use dpo_mcp::{tools, Server, MAX_MESSAGE_BYTES};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "dpo-mcp",
    version,
    about = "Dhorix Print Optimizer MCP server (stdio) for Claude and other agents"
)]
struct Args {
    /// Folder the client may read and create files in (created if missing).
    #[arg(long, global = true)]
    workspace: Option<PathBuf>,
    /// Refuse every tool that writes files.
    #[arg(long, global = true)]
    read_only: bool,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Serve MCP over stdin/stdout (the default).
    Stdio,
    /// Check that the workspace opens and the tools load, then exit.
    Healthcheck,
    /// Run one tool and print its JSON result, without an MCP client.
    Call {
        tool: String,
        /// Tool arguments as a JSON object.
        #[arg(default_value = "{}")]
        arguments: String,
    },
    /// List the tools with their input schemas.
    Tools,
}

/// Reads one line of at most `MAX_MESSAGE_BYTES`; `None` at end of input.
fn read_message(input: &mut impl BufRead) -> std::io::Result<Option<Result<String, ()>>> {
    let mut line = Vec::new();
    let mut oversized = false;
    loop {
        let buffer = input.fill_buf()?;
        if buffer.is_empty() {
            return Ok((!line.is_empty() || oversized).then(|| decode(line, oversized)));
        }
        let (chunk, done) = match buffer.iter().position(|b| *b == b'\n') {
            Some(i) => (&buffer[..i], Some(i + 1)),
            None => (buffer, None),
        };
        if line.len() + chunk.len() > MAX_MESSAGE_BYTES {
            oversized = true;
            line.clear();
        } else if !oversized {
            line.extend_from_slice(chunk);
        }
        let used = done.unwrap_or(buffer.len());
        input.consume(used);
        if done.is_some() {
            return Ok(Some(decode(line, oversized)));
        }
    }
}

fn decode(line: Vec<u8>, oversized: bool) -> Result<String, ()> {
    if oversized {
        return Err(());
    }
    String::from_utf8(line).map_err(|_| ())
}

fn serve(workspace: Workspace) -> std::io::Result<()> {
    eprintln!(
        "dpo-mcp: serving workspace {}{}",
        workspace.root().display(),
        if workspace.read_only() {
            " (read-only)"
        } else {
            ""
        }
    );
    let mut server = Server::new(workspace);
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    let mut output = std::io::stdout().lock();
    while let Some(message) = read_message(&mut input)? {
        let reply = match message {
            Ok(line) if line.trim().is_empty() => None,
            Ok(line) => server.handle_line(line.trim_end_matches('\r')),
            // Too long or not UTF-8: answer with a parse error.
            Err(()) => server.handle_line("\u{0}"),
        };
        if let Some(reply) = reply {
            writeln!(output, "{reply}")?;
            output.flush()?;
        }
    }
    Ok(())
}

fn run(args: Args) -> Result<(), String> {
    let root = args
        .workspace
        .ok_or("--workspace <folder> is required (the only folder clients may use)")?;
    let workspace = Workspace::open(&root, args.read_only)
        .map_err(|e| format!("cannot open workspace {}: {e}", root.display()))?;
    match args.command.unwrap_or(Command::Stdio) {
        Command::Stdio => serve(workspace).map_err(|e| e.to_string()),
        Command::Healthcheck => {
            eprintln!(
                "dpo-mcp {}: workspace {} ok, {} tools",
                env!("CARGO_PKG_VERSION"),
                workspace.root().display(),
                tools::catalog().len()
            );
            Ok(())
        }
        Command::Tools => {
            let list =
                serde_json::to_string_pretty(&tools::catalog()).map_err(|e| e.to_string())?;
            println!("{list}");
            Ok(())
        }
        Command::Call { tool, arguments } => {
            let arguments: serde_json::Value =
                serde_json::from_str(&arguments).map_err(|e| format!("arguments: {e}"))?;
            if !tools::catalog().iter().any(|t| t["name"] == tool.as_str()) {
                return Err(format!("unknown tool {tool}"));
            }
            match tools::call(&workspace, &tool, &arguments) {
                Ok(result) => {
                    let envelope = tools::envelope(&tool, result);
                    let text =
                        serde_json::to_string_pretty(&envelope).map_err(|e| e.to_string())?;
                    println!("{text}");
                    Ok(())
                }
                Err(e) => Err(format!("{}: {e}", e.class())),
            }
        }
    }
}

fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("dpo-mcp: {message}");
            ExitCode::FAILURE
        }
    }
}
