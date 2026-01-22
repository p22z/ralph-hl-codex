use serde::{Deserialize, Serialize};

use crate::Cloid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderAction {
    #[serde(rename = "type")]
    pub action_type: OrderActionType,
    pub orders: Vec<Order>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grouping: Option<OrderGrouping>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub builder: Option<BuilderFee>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum OrderActionType {
    #[serde(rename = "order")]
    Order,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Order {
    #[serde(rename = "a")]
    pub asset: u32,
    #[serde(rename = "b")]
    pub is_buy: bool,
    #[serde(rename = "p")]
    pub price: String,
    #[serde(rename = "s")]
    pub size: String,
    #[serde(rename = "r")]
    pub reduce_only: bool,
    #[serde(rename = "t")]
    pub order_type: OrderType,
    #[serde(rename = "c", skip_serializing_if = "Option::is_none")]
    pub cloid: Option<Cloid>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum OrderType {
    Limit(LimitOrderType),
    Trigger(TriggerOrderType),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LimitOrderType {
    pub limit: LimitOrderParams,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LimitOrderParams {
    pub tif: TimeInForce,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TriggerOrderType {
    pub trigger: TriggerOrderParams,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TriggerOrderParams {
    pub is_market: bool,
    pub trigger_px: String,
    pub tpsl: TriggerType,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TimeInForce {
    #[serde(rename = "Alo")]
    Alo,
    #[serde(rename = "Ioc")]
    Ioc,
    #[serde(rename = "Gtc")]
    Gtc,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TriggerType {
    #[serde(rename = "tp")]
    TakeProfit,
    #[serde(rename = "sl")]
    StopLoss,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum OrderGrouping {
    #[serde(rename = "na")]
    None,
    #[serde(rename = "normalTpsl")]
    NormalTpsl,
    #[serde(rename = "positionTpsl")]
    PositionTpsl,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuilderFee {
    #[serde(rename = "b")]
    pub builder: String,
    #[serde(rename = "f")]
    pub fee: u32,
}

#[cfg(test)]
mod tests {
    use super::{
        BuilderFee, LimitOrderParams, LimitOrderType, Order, OrderAction, OrderActionType,
        OrderGrouping, OrderType, TimeInForce, TriggerOrderParams, TriggerOrderType, TriggerType,
    };
    use crate::Cloid;

    #[test]
    fn serialize_limit_order_payload() {
        let order = Order {
            asset: 4,
            is_buy: true,
            price: "1891.4".to_string(),
            size: "0.02".to_string(),
            reduce_only: false,
            order_type: OrderType::Limit(LimitOrderType {
                limit: LimitOrderParams {
                    tif: TimeInForce::Gtc,
                },
            }),
            cloid: Some(Cloid::from("0x1234567890abcdef1234567890abcdef")),
        };

        let action = OrderAction {
            action_type: OrderActionType::Order,
            orders: vec![order],
            grouping: Some(OrderGrouping::None),
            builder: Some(BuilderFee {
                builder: "0x0000000000000000000000000000000000000000".to_string(),
                fee: 10,
            }),
        };

        let payload = serde_json::to_value(&action).expect("serialize");
        let expected = serde_json::json!({
            "type": "order",
            "orders": [
                {
                    "a": 4,
                    "b": true,
                    "p": "1891.4",
                    "s": "0.02",
                    "r": false,
                    "t": { "limit": { "tif": "Gtc" } },
                    "c": "0x1234567890abcdef1234567890abcdef"
                }
            ],
            "grouping": "na",
            "builder": {
                "b": "0x0000000000000000000000000000000000000000",
                "f": 10
            }
        });

        assert_eq!(payload, expected);
    }

    #[test]
    fn serialize_trigger_order_payload() {
        let order = Order {
            asset: 10000,
            is_buy: false,
            price: "25.5".to_string(),
            size: "4".to_string(),
            reduce_only: true,
            order_type: OrderType::Trigger(TriggerOrderType {
                trigger: TriggerOrderParams {
                    is_market: true,
                    trigger_px: "24.0".to_string(),
                    tpsl: TriggerType::StopLoss,
                },
            }),
            cloid: None,
        };

        let payload = serde_json::to_value(&order).expect("serialize");
        let expected = serde_json::json!({
            "a": 10000,
            "b": false,
            "p": "25.5",
            "s": "4",
            "r": true,
            "t": {
                "trigger": {
                    "isMarket": true,
                    "triggerPx": "24.0",
                    "tpsl": "sl"
                }
            }
        });

        assert_eq!(payload, expected);
    }
}
