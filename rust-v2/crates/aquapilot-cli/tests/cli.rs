use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_aquapilot-v2")
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

#[test]
fn validate_and_simulate_cli_produce_json_snapshot() {
    let validate = Command::new(bin())
        .arg("validate")
        .arg(fixture("single-aerobic.json"))
        .output()
        .expect("run validate");
    assert!(
        validate.status.success(),
        "validate failed: {}",
        String::from_utf8_lossy(&validate.stderr)
    );

    let simulated = Command::new(bin())
        .args(["simulate"])
        .arg(fixture("single-aerobic.json"))
        .args(["--minutes", "10", "--json"])
        .output()
        .expect("run simulate");
    assert!(
        simulated.status.success(),
        "simulate failed: {}",
        String::from_utf8_lossy(&simulated.stderr)
    );
    let snapshot: serde_json::Value =
        serde_json::from_slice(&simulated.stdout).expect("simulate emits JSON");
    assert_eq!(
        snapshot["reactors"].as_array().map(Vec::len),
        Some(1),
        "{snapshot}"
    );
    assert_eq!(snapshot["step_count"], 10);
    assert!(
        snapshot["effluent"]["cod"]
            .as_f64()
            .is_some_and(f64::is_finite),
        "effluent COD must be finite: {snapshot}"
    );
}

/// Minimal one-request HTTP stub for the MCP bridge test.
fn spawn_stub_api(
    expected_path: &'static str,
    token: &'static str,
) -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind stub");
    let addr = listener.local_addr().expect("stub addr");
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept stub request");
        let mut buffer = [0_u8; 8192];
        let read = stream.read(&mut buffer).expect("read stub request");
        let request = String::from_utf8_lossy(&buffer[..read]).to_string();
        let first_line = request.lines().next().unwrap_or_default();
        assert!(
            first_line.starts_with(&format!("GET {expected_path} ")),
            "unexpected request line: {first_line}"
        );
        assert!(
            request
                .to_ascii_lowercase()
                .contains(&format!("authorization: bearer {token}")),
            "MCP did not forward bearer token: {request}"
        );
        let body = r#"{"items":[{"id":"exp-mcp-1","status":"succeeded"}],"next_cursor":null}"#;
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        )
        .expect("write stub response");
    });
    (format!("http://{addr}"), handle)
}

#[test]
fn mcp_stdio_handshake_lists_tools_and_forwards_bearer_token() {
    let (api, stub) = spawn_stub_api("/api/v1/experiments?limit=5", "mcp-test-token");
    let mut child = Command::new(bin())
        .args(["mcp", "--api", &api, "--token", "mcp-test-token"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn mcp");
    {
        let stdin = child.stdin.as_mut().expect("mcp stdin");
        for line in [
            "not-json".to_owned(),
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#.to_owned(),
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#.to_owned(),
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"aquapilot_list_experiments","arguments":{"limit":5}}}"#.to_owned(),
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"aquapilot_unknown_tool","arguments":{}}}"#.to_owned(),
            r#"{"jsonrpc":"2.0","id":5,"method":"ping","params":{}}"#.to_owned(),
        ] {
            writeln!(stdin, "{line}").expect("write mcp request");
        }
    }
    child.stdin.take();
    let output = child.wait_with_output().expect("wait mcp");
    stub.join().expect("stub server");
    assert!(
        output.status.success(),
        "mcp failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let responses: Vec<serde_json::Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("mcp response is JSON"))
        .collect();
    assert_eq!(responses.len(), 6, "{responses:?}");
    assert_eq!(responses[0]["error"]["code"], -32700);
    assert_eq!(responses[1]["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(
        responses[1]["result"]["serverInfo"]["version"],
        env!("CARGO_PKG_VERSION")
    );
    let tools = responses[2]["result"]["tools"]
        .as_array()
        .expect("tools array");
    assert_eq!(tools.len(), 11, "MCP tool list changed");
    assert!(tools
        .iter()
        .any(|tool| tool["name"] == "aquapilot_run_experiment"));
    let call = &responses[3]["result"];
    assert_eq!(call["isError"], false, "{call}");
    let payload: serde_json::Value = serde_json::from_str(
        call["content"][0]["text"]
            .as_str()
            .expect("tool text result"),
    )
    .expect("tool text is pretty JSON");
    assert_eq!(payload["items"][0]["id"], "exp-mcp-1");
    assert_eq!(responses[4]["result"]["isError"], true);
    assert!(responses[4]["result"]["content"][0]["text"]
        .as_str()
        .expect("error text")
        .contains("unknown tool"));
    assert_eq!(responses[5]["result"], serde_json::json!({}));
}
