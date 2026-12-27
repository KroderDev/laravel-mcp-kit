use std::{collections::BTreeSet, fs, path::Path};

use anyhow::{Context, Result, ensure};
use syn::{Expr, Item, Stmt, ext::IdentExt, visit::Visit};

use crate::project::Project;

pub const MODULES: &[(&str, &str)] = &[
    ("src/lib.rs", "mod mcp;"),
    ("src/config/mod.rs", "pub mod mcp;"),
    ("src/console/mod.rs", "mod mcp;"),
];
pub const TOOLS: &str = "src/mcp/tools/mod.rs";

pub fn bootstrap(project: &Project) -> Result<()> {
    let main = syn::parse_file(&project.require("src/main.rs")?).context("parsing src/main.rs")?;
    let dispatch = main.items.iter().any(|item| {
        let Item::Fn(f) = item else { return false };
        let [Stmt::Expr(Expr::MethodCall(call), None)] = f.block.stmts.as_slice() else { return false };
        f.sig.ident == "main" && f.sig.asyncness.is_none() && call.method == "run" && call.args.is_empty()
            && matches!(call.receiver.as_ref(), Expr::Call(configure) if invoke(configure, "app", "configure"))
    });
    ensure!(
        dispatch,
        "expected Laravel's synchronous `app::configure().run()` in src/main.rs; integrate customized bootstraps manually"
    );
    let app = syn::parse_file(&project.require("src/app.rs")?).context("parsing src/app.rs")?;
    ensure!(
        app.items
            .iter()
            .any(|item| matches!(item, Item::Fn(f) if f.sig.ident == "configure")),
        "missing Laravel configure function in src/app.rs"
    );
    let lib = syn::parse_file(&project.require("src/lib.rs")?).context("parsing src/lib.rs")?;
    for name in ["app", "config", "console"] {
        ensure!(lib.items.iter().any(|item| matches!(item, Item::Mod(m) if m.ident == name && m.content.is_none() && m.attrs.is_empty())),
            "expected an unconditional external `{name}` module in src/lib.rs");
    }
    Ok(())
}

fn invoke(call: &syn::ExprCall, module: &str, function: &str) -> bool {
    let Expr::Path(path) = call.func.as_ref() else {
        return false;
    };
    call.args.is_empty()
        && path.qself.is_none()
        && path.path.leading_colon.is_none()
        && path.path.segments.len() == 2
        && path.path.segments[0].ident == module
        && path.path.segments[1].ident == function
        && path.path.segments.iter().all(|s| s.arguments.is_none())
}

pub fn add_module(source: &str, path: &str, declaration: &str) -> Result<String> {
    let syntax = syn::parse_file(source).with_context(|| format!("parsing {path}"))?;
    ensure!(
        !syntax
            .items
            .iter()
            .any(|item| matches!(item, Item::Mod(m) if m.ident.unraw() == "mcp")),
        "existing `mcp` module in {path}; no changes made"
    );
    Ok(append(source, declaration))
}

fn append(source: &str, line: &str) -> String {
    let newline = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let separator = if source.ends_with('\n') { "" } else { newline };
    format!("{source}{separator}{line}{newline}")
}

pub fn add_tool(project: &Project, name: &str) -> Result<(String, String)> {
    const MANUAL_ROUTER: &str = "cannot edit this router automatically; add a native `#[tool]` in a `#[tool_router]` impl and compose its routes manually";
    check_server_wiring(project).context(MANUAL_ROUTER)?;
    let original = project.require(TOOLS).context(MANUAL_ROUTER)?;
    let (updated, modules) = register_tool(&original, name).context(MANUAL_ROUTER)?;
    check_tool_names(project, modules, name)?;
    Ok((original, updated))
}

fn check_server_wiring(project: &Project) -> Result<()> {
    for (path, names) in [
        ("src/lib.rs", &["mcp"][..]),
        ("src/mcp/mod.rs", &["server", "tools"][..]),
    ] {
        let syntax =
            syn::parse_file(&project.require(path)?).with_context(|| format!("parsing {path}"))?;
        for name in names {
            ensure!(syntax.items.iter().any(|item| matches!(item, Item::Mod(m) if m.ident == *name && m.content.is_none() && m.attrs.is_empty())),
                "expected an unconditional external `{name}` module in {path}");
        }
    }
    // A tools module can survive a refactor that switches the server to a different router.
    let server = syn::parse_file(&project.require("src/mcp/server.rs")?)
        .context("parsing src/mcp/server.rs")?;
    ensure!(server.items.iter().any(|item| {
        let Item::Impl(imp) = item else { return false };
        imp.trait_.is_none() && imp.attrs.is_empty()
            && matches!(&*imp.self_ty, syn::Type::Path(path) if path.qself.is_none() && path.path.is_ident("Server"))
            && imp.items.iter().any(|item| {
                let syn::ImplItem::Fn(f) = item else { return false };
                f.sig.ident == "new" && f.attrs.is_empty()
                    && matches!(f.block.stmts.last(), Some(Stmt::Expr(Expr::Struct(init), None))
                        if init.path.is_ident("Self") && init.fields.iter().any(|field|
                            matches!(&field.member, syn::Member::Named(field) if field == "tool_router")
                            && matches!(&field.expr, Expr::Call(call) if invoke(call, "tools", "router"))))
            })
    }), "expected `Server::new` to use `tools::router()` in src/mcp/server.rs");

    Ok(())
}

fn register_tool(source: &str, name: &str) -> Result<(String, BTreeSet<String>)> {
    let syntax = syn::parse_file(source).with_context(|| format!("parsing {TOOLS}"))?;
    let mut modules = BTreeSet::new();
    let mut router = None;
    for item in &syntax.items {
        match item {
            Item::Mod(m) => ensure!(
                m.content.is_none() && m.attrs.is_empty() && modules.insert(m.ident.to_string()),
                "expected unique unconditional external tool modules in {TOOLS}"
            ),
            Item::Fn(f) if f.sig.ident == "router" => {
                let [Stmt::Expr(expr, None)] = f.block.stmts.as_slice() else {
                    anyhow::bail!("unsupported router body in {TOOLS}");
                };
                ensure!(
                    f.attrs.is_empty() && router.replace(expr).is_none(),
                    "expected one unconditional router in {TOOLS}"
                );
            }
            _ => (),
        }
    }
    let expr = router.with_context(|| format!("missing router function in {TOOLS}"))?;
    let mut left = expr;
    let mut routes = BTreeSet::new();
    loop {
        let (route, rest) = match left {
            Expr::Binary(binary) if matches!(binary.op, syn::BinOp::Add(_)) => {
                (binary.right.as_ref(), Some(binary.left.as_ref()))
            }
            _ => (left, None),
        };
        let Expr::Call(call) = route else {
            anyhow::bail!("unsupported router composition in {TOOLS}");
        };
        if rest.is_none() && invoke(call, "ToolRouter", "new") {
            break;
        }
        let Expr::Path(path) = call.func.as_ref() else {
            anyhow::bail!("unsupported router call in {TOOLS}");
        };
        let function = path
            .path
            .segments
            .last()
            .context("empty router call")?
            .ident
            .to_string();
        let tool = function
            .strip_suffix("_routes")
            .context("expected `Server::<module>_routes()`")?;
        ensure!(
            invoke(call, "Server", &function) && routes.insert(tool.to_owned()),
            "expected unique native `Server::<module>_routes()` registrations in {TOOLS}"
        );
        let Some(rest) = rest else { break };
        left = rest;
    }
    ensure!(
        modules == routes,
        "tool modules and native rmcp router registrations do not match in {TOOLS}"
    );
    let mut updated = source.to_owned();
    // Use the final call's closing parenthesis so comments and handwritten formatting survive.
    let tail = if let Expr::Binary(binary) = expr {
        binary.right.as_ref()
    } else {
        expr
    };
    let Expr::Call(call) = tail else {
        unreachable!("validated router calls")
    };
    // syn locates spans after stripping the optional BOM and shebang.
    let preamble = usize::from(source.starts_with('\u{feff}')) * '\u{feff}'.len_utf8()
        + syntax.shebang.as_deref().map_or(0, str::len);
    let pos = preamble + call.paren_token.span.close().byte_range().end;
    ensure!(
        source
            .get(..pos)
            .is_some_and(|prefix| prefix.ends_with(')')),
        "could not locate the end of the native tool composition in {TOOLS}"
    );
    updated.insert_str(pos, &format!(" + Server::{name}_routes()"));
    Ok((append(&updated, &format!("mod {name};")), modules))
}

#[derive(Default)]
struct Registrations {
    commands: usize,
    tools: Vec<String>,
}

fn is_mcp_serve(expr: &Expr) -> bool {
    matches!(expr, Expr::Lit(value) if matches!(&value.lit,
        syn::Lit::Str(value) if value.value() == "mcp:serve"))
}

fn registers_mcp_serve(index: usize, arg: &Expr) -> bool {
    if let Expr::Assign(assign) = arg
        && let Expr::Path(key) = assign.left.as_ref()
    {
        let key = &key.path;
        if key.is_ident("aliases") || key.is_ident("visible_aliases") {
            return matches!(assign.right.as_ref(), Expr::Array(values)
                if values.elems.iter().any(is_mcp_serve));
        }
        return ["name", "alias", "visible_alias"]
            .iter()
            .any(|k| key.is_ident(k))
            && is_mcp_serve(&assign.right);
    }
    index == 0 && is_mcp_serve(arg)
}

impl<'ast> Visit<'ast> for Registrations {
    fn visit_attribute(&mut self, attr: &'ast syn::Attribute) {
        if attr
            .path()
            .segments
            .last()
            .is_some_and(|segment| segment.ident.unraw() == "command")
        {
            let args = attr.parse_args_with(
                syn::punctuated::Punctuated::<Expr, syn::Token![,]>::parse_terminated,
            );
            if let Ok(args) = args {
                for (index, arg) in args.iter().enumerate() {
                    if registers_mcp_serve(index, arg) {
                        self.commands += 1;
                    }
                }
            }
        }
        syn::visit::visit_attribute(self, attr);
    }

    fn visit_impl_item_fn(&mut self, function: &'ast syn::ImplItemFn) {
        for attr in function.attrs.iter().filter(|attr| {
            attr.path()
                .segments
                .last()
                .is_some_and(|s| s.ident == "tool")
        }) {
            let mut name = function.sig.ident.to_string();
            let _ = attr.parse_nested_meta(|meta| {
                if meta.input.peek(syn::Token![=]) {
                    let value: Expr = meta.value()?.parse()?;
                    if meta.path.is_ident("name")
                        && let Expr::Lit(value) = value
                        && let syn::Lit::Str(value) = value.lit
                    {
                        name = value.value();
                    }
                } else if meta.input.peek(syn::token::Paren) {
                    let content;
                    syn::parenthesized!(content in meta.input);
                    let _: proc_macro2::TokenStream = content.parse()?;
                }
                Ok(())
            });
            self.tools.push(name);
        }
        syn::visit::visit_impl_item_fn(self, function);
    }
}

pub fn integration_present(project: &Project) -> Result<bool> {
    let mut registrations = Registrations::default();
    fn scan(dir: &Path, registrations: &mut Registrations) -> Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                scan(&entry.path(), registrations)?;
            } else if kind.is_file() && entry.path().extension().is_some_and(|ext| ext == "rs") {
                let source = fs::read_to_string(entry.path())?;
                // The attribute's string literal may spell the command with Rust escapes.
                if source.contains("command") {
                    registrations.visit_file(
                        &syn::parse_file(&source)
                            .with_context(|| format!("parsing {}", entry.path().display()))?,
                    );
                }
            }
        }
        Ok(())
    }
    scan(&project.root.join("src"), &mut registrations)?;
    let has_rmcp = project
        .package
        .dependencies
        .iter()
        .any(|dep| dep.name == "rmcp" || dep.rename.as_deref() == Some("rmcp"));
    if !has_rmcp && registrations.commands == 0 {
        return Ok(false);
    }
    ensure!(
        has_rmcp && registrations.commands == 1,
        "conflicting or incomplete MCP integration: found {} registrations of `mcp:serve` in src/ and {}; review the dependency and command manually",
        registrations.commands,
        if has_rmcp {
            "an rmcp dependency"
        } else {
            "no rmcp dependency"
        },
    );
    Ok(true)
}

fn check_tool_names(project: &Project, modules: BTreeSet<String>, new: &str) -> Result<()> {
    ensure!(
        !modules.contains(new),
        "tool module `{new}` is already registered; edit the existing module or choose another name"
    );
    let mut registrations = Registrations::default();
    for module in modules {
        let flat = format!("src/mcp/tools/{module}.rs");
        let nested = format!("src/mcp/tools/{module}/mod.rs");
        let source = match (project.read(&flat)?, project.read(&nested)?) {
            (Some(source), None) | (None, Some(source)) => source,
            _ => anyhow::bail!(
                "expected exactly one source file for registered tool module `{module}`"
            ),
        };
        registrations.visit_file(
            &syn::parse_file(&source).with_context(|| format!("parsing tool module {module}"))?,
        );
    }
    let mut unique = BTreeSet::new();
    for tool in registrations.tools {
        ensure!(
            unique.insert(tool.clone()),
            "duplicate rmcp tool name `{tool}`"
        );
    }
    ensure!(
        !unique.contains(new),
        "an rmcp tool named `{new}` already exists; edit the existing tool or choose another name"
    );
    Ok(())
}
