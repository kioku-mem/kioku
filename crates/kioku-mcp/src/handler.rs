//! What the server answers: its announcement, its one tool and the call of that tool.

use crate::{announce, arguments, command, gate, outcome};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, JsonObject, ListToolsResult,
    PaginatedRequestParams, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler};
use std::future::Future;

/// The server. It holds nothing: every call reads its caller and its house anew.
pub struct Kioku;

/// Runs one call of the tool: reads the arguments closed, looks at the caller and at the command, and runs it.
async fn call(arguments: Option<&JsonObject>) -> CallToolResult {
    let request = match arguments::read(arguments) {
        Ok(request) => request,
        Err(cause) => return outcome::refusal(&cause, arguments::HINT),
    };
    if let Some(refusal) = gate::check(std::env::var_os(gate::AGENT_VAR), &request.args) {
        return refusal;
    }
    command::execute(request).await
}

impl ServerHandler for Kioku {
    fn get_info(&self) -> ServerConfig {
        announce::config()
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, ErrorData>> + Send + '_ {
        std::future::ready(Ok(ListToolsResult::with_all_items(vec![announce::tool()])))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        if request.name != announce::TOOL_NAME {
            return Err(ErrorData::invalid_params("tool not found", None));
        }
        Ok(call(request.arguments.as_ref()).await.into())
    }
}
