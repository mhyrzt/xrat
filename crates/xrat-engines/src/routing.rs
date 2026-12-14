#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteGroup {
    Direct,
    Block,
    Proxy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteOrder([RouteGroup; 3]);

impl Default for RouteOrder {
    fn default() -> Self {
        Self([RouteGroup::Direct, RouteGroup::Block, RouteGroup::Proxy])
    }
}

impl RouteOrder {
    pub fn parse(value: Option<&str>) -> Result<Self, String> {
        let mut order = Self::default();
        if let Some(value) = value {
            for (index, token) in value.split('-').map(str::trim).enumerate() {
                let group = match token {
                    "direct" => RouteGroup::Direct,
                    "block" => RouteGroup::Block,
                    "proxy" => RouteGroup::Proxy,
                    _ => return Err(format!("invalid route_order group: {token:?}")),
                };
                let position = order.0.iter().position(|entry| *entry == group).unwrap();
                if position < index {
                    return Err(format!("duplicate route_order group: {token}"));
                }
                order.0[index..=position].rotate_right(1);
            }
        }
        Ok(order)
    }

    pub fn groups(self) -> [RouteGroup; 3] {
        self.0
    }
}

#[test]
fn partial_order_preserves_remaining_precedence() {
    use RouteGroup::*;
    assert_eq!(
        RouteOrder::parse(Some("proxy")).unwrap().groups(),
        [Proxy, Direct, Block]
    );
    assert!(RouteOrder::parse(Some("proxy-direct-block-proxy")).is_err());
}
