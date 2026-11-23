use test_case::test_case;

use super::{Backend, CLIENT_ID_ARG, Ensure, Forwarder, McpServer, is_disabled, object_schema};
use crate::{ops, remote::Remote};

const NO_SOCKET: &str = "/nonexistent/brr.sock";

#[test]
fn schemas_are_inline_objects() {
    for op in ops::all() {
        for build in [op.spec.input_schema, op.spec.output_schema] {
            let schema = serde_json::to_string(&object_schema(build, true)).unwrap();

            assert!(!schema.contains("$ref"), "{}: {schema}", op.spec.name);
        }
    }
}

#[test]
fn forward_tools_have_no_client_id_property() {
    let remote = Remote::new(std::path::Path::new(NO_SOCKET)).unwrap();
    let ensure: Ensure = Box::new(|| Box::pin(async { Ok(()) }));
    let server = McpServer::new(
        Backend::Forward(Forwarder::new(remote, "test", ensure)),
        None,
    );

    let tool = server.tool(ops::find("profile.list").unwrap()).unwrap();
    let client_id = tool
        .input_schema
        .get("properties")
        .and_then(|properties| properties.get(CLIENT_ID_ARG));

    assert!(client_id.is_none());
}

#[test]
fn disabled_tools_are_matched_by_mcp_name() {
    let op = ops::find("profile.list").unwrap();

    assert!(is_disabled(op, &["profile_list".to_string()]));
    assert!(!is_disabled(op, &["profile_get".to_string()]));
    assert!(!is_disabled(op, &[]));
}

#[test_case("web.fetch", false; "web fetch is text")]
#[test_case("web.fetch_many", false; "web fetch many is text")]
#[test_case("web.search", false; "web search is text")]
#[test_case("profile.list", true; "structured op keeps its schema")]
fn output_schema_only_for_structured_ops(op: &str, has_schema: bool) {
    let remote = Remote::new(std::path::Path::new(NO_SOCKET)).unwrap();
    let ensure: Ensure = Box::new(|| Box::pin(async { Ok(()) }));
    let server = McpServer::new(
        Backend::Forward(Forwarder::new(remote, "test", ensure)),
        None,
    );

    let tool = server.tool(ops::find(op).unwrap()).unwrap();

    assert_eq!(tool.output_schema.is_some(), has_schema);
}
