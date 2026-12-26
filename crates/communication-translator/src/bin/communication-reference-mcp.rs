use communication_translator::{
    McpServer, ReferenceSending, ReferenceTool, Serving as _, ToolReading as _,
};

fn main() -> std::process::ExitCode {
    let configuration = match ReferenceTool::from_arguments(std::env::args().skip(1)) {
        Ok(configuration) => configuration,
        Err(refusal) => {
            eprintln!("{refusal}");
            return std::process::ExitCode::from(2);
        }
    };
    let server = McpServer {
        sending: ReferenceSending {
            faculty: configuration.faculty,
            sending: configuration.tool.socket_path.clone(),
        },
        tool: configuration.tool,
    };
    match server.serve(std::io::stdin().lock(), std::io::stdout().lock()) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(refusal) => {
            eprintln!("{refusal}");
            std::process::ExitCode::FAILURE
        }
    }
}
