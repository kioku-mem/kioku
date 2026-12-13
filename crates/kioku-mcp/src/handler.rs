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
    ) -> CallToolResult {
        if let Some(refusal) = gate::check(std::env::var_os(gate::AGENT_VAR)) {
            return refusal;
        }
        let values = match fields::read(spec.fields, arguments) {
            Ok(values) => values,
            Err(cause) => return outcome::refusal(&cause, &fields::hint(name, spec.fields)),
        };
        match spec.words.run(&values) {
            Ok(run) => command::execute(run, Arc::clone(&self.own)).await,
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
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let Some((name, spec)) = catalog::find(&request.name) else {
            return Err(ErrorData::invalid_params("tool not found", None));
        };
        Ok(self
            .call(name, spec, request.arguments.as_ref())
            .await
            .into())
    }
}
