use std::sync::Arc;

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{Implementation, ServerCapabilities, ServerConfig};
use rmcp::transport::stdio;
use rmcp::{ServerHandler, ServiceExt, tool, tool_handler, tool_router};

use crate::ops::{self, Answer, EditParams, ReadParams, VerifyParams};
use crate::review::{self, DiffParams, OutlineParams, SearchParams};
use crate::store::Workspace;

const INSTRUCTIONS: &str = "\
Read and edit source files with verified anchors. Prefer these tools to full-file reads and to edits that repeat old text.
Outputs start with `path @version`. Lines are `42:ab|text`: `42:ab` is the anchor, `text` is the code.
Workflow: anchor_outline or anchor_search, then anchor_read of the necessary symbols, then one anchor_edit for all changes in all files, with the `version` of each file.
For a small change use `substitute` (`find` and `text`), and do not send the function again. A symbol name is a valid anchor (`User::save`). Use the new version from each edit for the next one, and do not read the file again. If an answer says `changed after your version`, read those changes with `since` before you edit there.
If a different agent moved the code, old anchors still work when the code did not change. If an edit is rejected, the error has the reason.\n\
To create, rename, or remove files, use `create`, `rename_to`, or `remove` in the same call.";

#[derive(Clone)]
struct Server {
    ws: Arc<Workspace>,
}

#[tool_router]
impl Server {
    #[tool(
        description = "Structure of files or directories: symbols, signatures, line ranges",
        annotations(read_only_hint = true)
    )]
    fn anchor_outline(&self, Parameters(p): Parameters<OutlineParams>) -> Answer {
        review::outline(&self.ws, &p)
    }

    #[tool(
        description = "Read files, line ranges, or symbols, with anchors for anchor_edit",
        annotations(read_only_hint = true)
    )]
    fn anchor_read(&self, Parameters(p): Parameters<ReadParams>) -> Answer {
        ops::read(&self.ws, &p)
    }

    #[tool(
        description = "Search files. Matches have anchors for anchor_edit, no read necessary",
        annotations(read_only_hint = true)
    )]
    fn anchor_search(&self, Parameters(p): Parameters<SearchParams>) -> Answer {
        review::search(&self.ws, &p)
    }

    #[tool(
        description = "Edit, create, rename, or remove files in one call: all or nothing. substitute: change only some words in a symbol, lines, or a file. replace, delete, insert_before, insert_after: full lines or a symbol. replace_body: the code inside the braces. Rejects stale anchors and new syntax errors",
        annotations(read_only_hint = false, destructive_hint = true)
    )]
    fn anchor_edit(&self, Parameters(p): Parameters<EditParams>) -> Answer {
        ops::edit(&self.ws, &p)
    }

    #[tool(
        description = "Symbols added, removed, renamed, or changed since a Git revision",
        annotations(read_only_hint = true)
    )]
    fn anchor_diff(&self, Parameters(p): Parameters<DiffParams>) -> Answer {
        review::diff(&self.ws, &p)
    }

    #[tool(
        description = "Check if anchors are still valid, find moved ones, and list syntax errors",
        annotations(read_only_hint = true)
    )]
    fn anchor_verify(&self, Parameters(p): Parameters<VerifyParams>) -> Answer {
        ops::verify(&self.ws, &p)
    }
}

#[tool_handler]
impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        let mut info = ServerConfig::new(ServerCapabilities::builder().enable_tools().build());
        info.server_info = Implementation::new("anchor", env!("CARGO_PKG_VERSION"));
        info.instructions = Some(INSTRUCTIONS.into());
        info
    }
}

#[tokio::main]
pub async fn serve(ws: Workspace) -> Result<(), String> {
    let server = Server { ws: Arc::new(ws) };
    let running = server.serve(stdio()).await.map_err(|e| e.to_string())?;
    running.waiting().await.map_err(|e| e.to_string())?;
    Ok(())
}
