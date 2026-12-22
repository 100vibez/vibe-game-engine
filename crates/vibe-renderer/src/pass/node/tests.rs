use super::*;

struct TestNode {
    name: &'static str,
}

impl Node for TestNode {
    fn name(&self) -> &str {
        self.name
    }

    fn run(&self, _ctx: &mut NodeContext<'_>, _resources: &PassResources) -> Result<(), NodeError> {
        Ok(())
    }
}

#[test]
fn test_node_id() {
    let id = NodeId(42);
    assert_eq!(id.value(), 42);

    let id_from: NodeId = 10.into();
    assert_eq!(id_from.value(), 10);
}

#[test]
fn test_node_error_display() {
    let err = NodeError::MissingResource("depth".into());
    assert!(err.to_string().contains("depth"));

    let err = NodeError::GpuError("out of memory".into());
    assert!(err.to_string().contains("GPU"));
}

#[test]
fn test_pass_resources() {
    let mut resources = PassResources::new(1920, 1080);
    assert_eq!(resources.width(), 1920);
    assert_eq!(resources.height(), 1080);

    resources.target_size = (1280, 720);
    assert_eq!(resources.width(), 1280);
    assert_eq!(resources.height(), 720);
}

#[test]
fn test_node_trait() {
    let node = TestNode { name: "test" };

    assert_eq!(node.name(), "test");
}
