use super::{
    Backend, CLIENT_ID_ARG, Ensure, Forwarder, McpServer, SKILL_MD, is_disabled, object_schema,
    skill::{DESCRIPTION_KEY, SKILL_NAME},
};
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

// skill() publishes these two fields only, and an unquoted YAML value breaks on ": " or " #".
#[test]
fn skill_frontmatter_is_a_name_and_a_plain_description() {
    let mut parts = SKILL_MD.split("---\n");
    assert_eq!(parts.next(), Some(""));
    let fields: Vec<&str> = parts.next().unwrap().lines().collect();

    let [name, description] = fields[..] else {
        panic!("unexpected frontmatter: {fields:?}");
    };
    let description = description.strip_prefix(DESCRIPTION_KEY).unwrap();

    assert_eq!(name, format!("name: {SKILL_NAME}"));
    assert!(!description.is_empty());
    assert!(!description.contains(": ") && !description.contains(" #"));
}
