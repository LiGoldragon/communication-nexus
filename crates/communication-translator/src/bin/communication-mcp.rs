use communication_translator::{McpServer, Serving as _, Tool, ToolReading as _};

fn main() -> std::process::ExitCode {
    let tool = match Tool::from_arguments(std::env::args().skip(1)) {
        Ok(tool) => tool,
        Err(refusal) => {
            eprintln!("{refusal}");
            return std::process::ExitCode::from(2);
        }
    };
    let server = McpServer {
        sending: tool.socket_path.clone(),
        tool,
    };
    match server.serve(std::io::stdin().lock(), std::io::stdout().lock()) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}
