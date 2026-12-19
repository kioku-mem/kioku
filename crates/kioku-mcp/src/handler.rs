//! What the server answers: its announcement, its tools and the call of one of them.

use crate::{announce, catalog, command, fields, gate, outcome};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, JsonObject, ListToolsResult,
    PaginatedRequestParams, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler};
use std::future::Future;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// The server. It holds only the name of the session it made when it started: every call reads its caller and its
/// house anew.
pub struct Kioku {
    own: Arc<str>,
}

/// The metadata key under `CallToolRequest.params._meta` where `OpenCode` passes the active session id.
const OPENCODE_SESSION_META: &str = "ai.opencode/sessionID";

/// Extracts a valid session name from MCP request metadata (reading `context.meta` first because `rmcp` moves
/// `params._meta` into `context.meta` before calling `call_tool`, with `request.meta` as fallback).
fn meta_session(
    context: &RequestContext<RoleServer>,
    request: &CallToolRequestParams,
) -> Option<String> {
    let raw = context
        .meta
        .get(OPENCODE_SESSION_META)
        .or_else(|| {
            request
                .meta
                .as_ref()
                .and_then(|meta| meta.get(OPENCODE_SESSION_META))
        })
        .and_then(serde_json::Value::as_str)?;
    kioku_cli::served::is_session_name(raw).then(|| raw.to_owned())
}

impl Kioku {
    /// The server, with a session of its own named after this process and the moment it started.
    #[must_use]
    pub fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let own = format!("mcp-{:x}-{nanos:x}", std::process::id());
        Self { own: own.into() }
    }

    /// Runs one call of a named tool: looks at the caller, reads the fields closed, turns them into the words of the
    /// command and runs it.
    async fn call(
        &self,
        name: &'static str,
        spec: &crate::spec::Spec,
        arguments: Option<&JsonObject>,
        meta_session: Option<String>,
    ) -> CallToolResult {
        if let Some(refusal) = gate::check(std::env::var_os(gate::AGENT_VAR)) {
            return refusal;
        }
        let values = match fields::read(spec.fields, arguments) {
            Ok(values) => values,
            Err(cause) => return outcome::refusal(&cause, &fields::hint(name, spec.fields)),
        };
        match spec.words.run(&values) {
            Ok(run) => command::execute(run, meta_session, Arc::clone(&self.own)).await,
            Err(refused) => outcome::refusal(&refused.cause, &refused.hint),
        }
    }
}

impl Default for Kioku {
    fn default() -> Self {
        Self::new()
    }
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
        std::future::ready(Ok(ListToolsResult::with_all_items(catalog::tools())))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let Some((name, spec)) = catalog::find(&request.name) else {
            return Err(ErrorData::invalid_params("tool not found", None));
        };
        let session = meta_session(&context, &request);
        Ok(self
            .call(name, spec, request.arguments.as_ref(), session)
            .await
            .into())
    }
}
