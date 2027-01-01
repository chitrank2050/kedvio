//! Real child-process protocol fixtures verify connectivity independently of --help output.
#![allow(clippy::unwrap_used)]
use kedvio::{catalog::schema::McpEntry, integrations::context7::probe};
use std::{collections::BTreeMap, time::Duration};

const SERVER: &str = r#"
import json,sys,os,time
mode=sys.argv[1]
with open(sys.argv[2], 'w') as f: f.write(str(os.getpid()))
if mode=='hang': time.sleep(30)
if mode=='oversized':
    sys.stdout.write('x' * (2 * 1024 * 1024)); sys.stdout.flush(); time.sleep(30)
for line in sys.stdin:
    message=json.loads(line)
    if 'id' not in message: continue
    method=message['method']
    with open(sys.argv[3], 'a') as f: f.write(method+'\n')
    if method=='initialize': result={'protocolVersion':'2025-11-25','capabilities':{'tools':{}}}
    elif method=='tools/list': result={'tools':[{'name':name} for name in (['resolve-library-id'] if mode=='missing' else ['resolve-library-id','query-docs'])]}
    elif message['params']['name']=='resolve-library-id': result={'content':[{'type':'text','text':'Library ID: /rust-lang/rust'}]}
    elif mode=='auth-error': result={'isError':True,'content':[{'type':'text','text':'PRIVATE_SERVER_DETAIL_NOT_FOR_DIAGNOSTICS'}]}
    else: result={'content':[{'type':'text','text':'### Rust Option\nSource: https://doc.rust-lang.org/\nAn optional value.'}]}
    print(json.dumps({'jsonrpc':'2.0','id':message['id'],'result':result}),flush=True)
"#;

async fn run(
    mode: &str,
    online: bool,
) -> (
    Result<probe::ProbeReport, kedvio::core::error::KedvioError>,
    String,
) {
    let temp = tempfile::tempdir().unwrap();
    let script = temp.path().join("server.py");
    let pid = temp.path().join("pid");
    let methods = temp.path().join("methods");
    std::fs::write(&script, SERVER).unwrap();
    let entry = McpEntry {
        command: "/usr/bin/python3".into(),
        args: vec![
            script.display().to_string(),
            mode.into(),
            pid.display().to_string(),
            methods.display().to_string(),
        ],
        base_args: vec![],
        env: BTreeMap::new(),
        env_var: None,
    };
    // Python can take seconds to start on a busy machine, so only the hanging server gets a short limit.
    let limit = Duration::from_secs(if mode == "hang" { 5 } else { 30 });
    let result = probe::check(&entry, online, limit).await;
    let calls = std::fs::read_to_string(methods).unwrap_or_default();
    {
        let pid = std::fs::read_to_string(pid).unwrap();
        assert!(
            !std::process::Command::new("/bin/kill")
                .args(["-0", &pid])
                .stderr(std::process::Stdio::null())
                .status()
                .unwrap()
                .success(),
            "Probe left its child running"
        );
    }
    (result, calls)
}

#[tokio::test]
async fn discovery_does_not_claim_documentation_access() {
    let (result, calls) = run("ok", false).await;
    let report = result.unwrap();
    assert!(report.mcp_connected && report.tools_available);
    assert_eq!(report.documentation_lookup, None);
    assert!(!calls.contains("tools/call"));
}

#[tokio::test]
async fn online_probe_checks_both_documentation_tools() {
    let (result, calls) = run("ok", true).await;
    assert_eq!(result.unwrap().documentation_lookup, Some(true));
    assert_eq!(calls.matches("tools/call").count(), 2);
}

#[tokio::test]
async fn missing_tools_auth_errors_and_unbounded_servers_fail_safely() {
    for (mode, message, expected) in [
        ("missing", "does not advertise", "initialize\ntools/list\n"),
        (
            "auth-error",
            "documentation tool failed",
            "initialize\ntools/list\ntools/call\ntools/call\n",
        ),
        ("oversized", "exceeded the verification output limit", ""),
        ("hang", "verification timed out", ""),
    ] {
        let (result, calls) = run(mode, true).await;
        assert_eq!(calls, expected, "{mode}");
        let error = result.unwrap_err().to_string();
        assert!(error.contains(message), "{mode}: {error}");
        assert!(!error.contains("PRIVATE_SERVER_DETAIL"));
        assert!(!error.contains("xxxxx"));
    }
}

#[test]
fn check_command_probes_selected_client_and_refuses_disabled_opencode() {
    use kedvio::clients::ClientAdapter;
    use kedvio::commands::mcp::{McpAction, McpClientAdapters, run_with_adapters};
    let temp = tempfile::tempdir().unwrap();
    let paths = kedvio::core::paths::KedvioPaths::from_root(temp.path().join("state"));
    paths.ensure_dirs().unwrap();
    let adapters = McpClientAdapters::with_home(temp.path().join("home"), &paths);
    let script = temp.path().join("server.py");
    std::fs::write(&script, SERVER).unwrap();
    let clients: [&dyn ClientAdapter; 3] = [&adapters.claude, &adapters.codex, &adapters.opencode];
    for adapter in clients {
        let calls = temp.path().join(format!("{}-calls", adapter.id()));
        let pid = temp.path().join(format!("{}-pid", adapter.id()));
        let entry = McpEntry {
            command: "/usr/bin/python3".into(),
            args: vec![
                script.display().to_string(),
                "ok".into(),
                pid.display().to_string(),
                calls.display().to_string(),
            ],
            base_args: vec![],
            env: BTreeMap::new(),
            env_var: None,
        };
        adapter.write_mcp_entry("context7", &entry).unwrap();
        for online in [false, true] {
            run_with_adapters(
                &paths,
                McpAction::Check {
                    tool: "context7".into(),
                    client: adapter.id().into(),
                    online,
                },
                &adapters,
            )
            .unwrap();
        }
        assert_eq!(
            std::fs::read_to_string(calls)
                .unwrap()
                .matches("tools/call")
                .count(),
            2
        );
    }
    adapters
        .opencode
        .set_mcp_enabled("context7", false)
        .unwrap();
    let calls = temp.path().join("opencode-calls");
    let previous = std::fs::read(&calls).unwrap();
    let error = run_with_adapters(
        &paths,
        McpAction::Check {
            tool: "context7".into(),
            client: "opencode".into(),
            online: true,
        },
        &adapters,
    )
    .unwrap_err();
    assert!(error.to_string().contains("disabled"));
    assert_eq!(std::fs::read(calls).unwrap(), previous);
}
