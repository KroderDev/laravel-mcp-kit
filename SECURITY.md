# Security

Report suspected vulnerabilities through the repository's **Security → Report a vulnerability** private reporting channel, if enabled. If it is unavailable, open a minimal issue asking for a private contact channel; do not post exploit details, credentials, or data from affected applications. Include the CLI/template version, Laravel and `rmcp` versions, and a minimal reproduction in the private report.

The generated app defaults to loopback, rejects unapproved Origins, and validates Host through the SDK. Non-loopback bindings require both application authentication enabled in source and explicit runtime configuration. A loopback endpoint is accessible to local processes and can be exposed by a proxy; enable application authentication before proxying it. Review every tool's access to Laravel services and enforce your own authorization policies. Web middleware and web session identity do not apply to MCP calls.

See [deployment](docs/deployment.md) for the trusted internal integration seam and the additional requirements for standards-compliant external MCP authorization. Tools are application code: timeouts are cooperative and do not undo side effects.

Generated source is owned by its application. Template advisories must be applied to the copied source even if the CLI is updated or removed. Keep the application's dependency lockfile and deployed SDK reviewed separately.
