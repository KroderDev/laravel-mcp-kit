# Security

Report suspected vulnerabilities through the repository's **Security → Report a vulnerability** private reporting channel, if enabled. If it is unavailable, open a minimal issue asking for a private contact channel; do not post exploit details, credentials, or data from affected applications. Include the CLI/template version, Laravel and `rmcp` versions, and a minimal reproduction in the private report.

The generated app binds to loopback only, rejects unapproved Origins, and retains the SDK's host validation. A loopback endpoint is accessible to other local processes and can be exposed unintentionally by a proxy. Before external exposure, add application-specific authentication and authorization, configure TLS and intentional host/Origin policy, and review every tool's access to Laravel services. Do not assume that web middleware or web session identity applies to MCP calls.

Generated source is owned by its application. Template advisories must be applied to the copied source even if the CLI is updated or removed. Keep the application's dependency lockfile and deployed SDK reviewed separately.
