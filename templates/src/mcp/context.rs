use laravel::Application;

pub(super) async fn scope<T>(app: &Application, run: impl AsyncFnOnce() -> T) -> T {
    // An MCP caller is not a logged-in Laravel web user. Establish a fresh scope,
    // then resolve and authorize an application-specific identity in that scope.
    app.scope(run).await
}
