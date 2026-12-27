# Database-backed tools

Start with the generated `src/mcp/tools/example.rs` for `Parameters`, the input struct and the router. Prefer the app's authorized lookup service. When querying directly, bind parameters and project only fields visible to the caller. Validate values in Rust even when the schema describes their limits.

`Parameters` deserializes before the method runs. Missing required fields and wrong types can fail there, and the error may include the supplied value. Test with synthetic inputs. To reject extra fields too, use `#[serde(crate = "rmcp::serde", deny_unknown_fields)]` on the input struct.

For example, in a SQLite app with a public catalog, use the following pattern inside the generated tool router. Adapt the table, visibility rule and connection to the app. Import `crate::mcp::error::tool_failure` and `rmcp::{ErrorData, model::{CallToolResponse, CallToolResult, ContentBlock}}`; `Lookup` has an `id: i64` field.

```rust
#[tool(description = "Look up a public product name by positive ID")]
async fn find_product(&self, Parameters(input): Parameters<Lookup>) -> Result<CallToolResponse, ErrorData> {
    if input.id <= 0 {
        return tool_failure("Expected a positive ID");
    }
    let Ok(db) = laravel::db::connection("sqlite") else {
        return tool_failure("Catalog unavailable");
    };
    match db.query("SELECT name FROM products WHERE id = ? AND is_public = 1")
        .bind(input.id).scalar::<String>().await
    {
        Ok(Some(name)) => Ok(CallToolResult::success(vec![ContentBlock::text(name)]).into()),
        Ok(None) => tool_failure("Product not found"),
        Err(_) => tool_failure("Catalog unavailable"),
    }
}
```

`tool_failure` returns an MCP result with `isError: true`. Use the same response for absent and inaccessible records. Keep SQL errors and credentials out of the response.

For an isolated **SQLite-enabled** test app, set `DB_CONNECTION=sqlite DATABASE_URL=sqlite::memory:` on the server process. `DB_DATABASE=:memory:` alone may not configure the URL. A separate seeding process cannot populate that in-memory database: use synthetic data in the same connection or a test query with a `WITH … VALUES` clause. Call the tool to verify the connection; `doctor` can pass before the first query runs.
