use rmcp::{ErrorData, model::{CallToolResponse, CallToolResult, ContentBlock}};

pub(super) fn tool_failure(message: &'static str) -> Result<CallToolResponse, ErrorData> {
    Ok(CallToolResult::error(vec![ContentBlock::text(message)]).into())
}
