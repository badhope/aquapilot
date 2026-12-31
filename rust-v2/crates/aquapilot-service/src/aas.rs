//! Asset Administration Shell (AAS) style export for plant assets (B6-I2).
//! Produces deterministic JSON with one shell + one PlantAsset submodel per
//! asset, plus a tolerant parser used to verify round-trips.

use crate::store::AssetRecord;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const AAS_VERSION: &str = "3.0";

fn property(id_short: &str, value: Value) -> Value {
    let value_type = match &value {
        Value::Number(_) => "xs:double",
        Value::Bool(_) => "xs:boolean",
        _ => "xs:string",
    };
    json!({"modelType": "Property", "idShort": id_short, "valueType": value_type, "value": value})
}

pub fn asset_shell(asset: &AssetRecord) -> Value {
    let shell_id = format!("urn:aquapilot:asset:{}", asset.id);
    let submodel_id = format!("urn:aquapilot:submodel:plant-asset:{}", asset.id);
    json!({
        "assetAdministrationShell": {
            "id": shell_id,
            "idShort": asset.id,
            "modelType": "AssetAdministrationShell",
            "assetInformation": {
                "assetKind": "Instance",
                "globalAssetId": format!("urn:aquapilot:global-asset:{}", asset.id),
                "specificAssetIds": [
                    {"name": "plantCode", "value": "aquapilot"},
                    {"name": "pointId", "value": asset.point_id},
                ],
            },
            "submodels": [{"type": "ModelReference", "keys": [{"type": "Submodel", "value": submodel_id}]}],
        },
        "submodel": {
            "id": submodel_id,
            "idShort": "PlantAsset",
            "modelType": "Submodel",
            "submodelElements": [
                property("name", json!(asset.name)),
                property("kind", json!(asset.kind)),
                property("pointId", json!(asset.point_id)),
                property("control", json!(asset.control)),
                property("status", json!(asset.status)),
                property("healthPct", json!(asset.health_pct)),
                property("runtimeHours", json!(asset.runtime_hours)),
                property("critical", json!(asset.critical)),
                property("maintenanceDueHours", json!(asset.maintenance_due_hours)),
                property("faultCode", json!(asset.fault_code)),
            ],
        },
        "meta": {"aasVersion": AAS_VERSION, "source": "aquapilot", "generatedFrom": "AssetRecord"},
    })
}

pub fn export_bundle(assets: &[AssetRecord]) -> Value {
    json!({
        "aasVersion": AAS_VERSION,
        "assetAdministrationShells": assets.iter().map(|a| asset_shell(a)["assetAdministrationShell"].clone()).collect::<Vec<_>>(),
        "submodels": assets.iter().map(|a| asset_shell(a)["submodel"].clone()).collect::<Vec<_>>(),
        "count": assets.len(),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ParsedAssetShell {
    pub id_short: String,
    pub point_id: String,
    pub name: String,
    pub status: String,
    pub kind: String,
}

fn element_property<'a>(value: &'a Value, id_short: &str) -> Option<&'a Value> {
    value
        .get("submodelElements")?
        .as_array()?
        .iter()
        .find(|element| element.get("idShort").and_then(Value::as_str) == Some(id_short))?
        .get("value")
}

/// Parse one `asset_shell` JSON back into a minimal asset view. Rejects malformed
/// shells (missing AAS id / PlantAsset submodel / required properties).
pub fn parse_asset_shell(value: &Value) -> Result<ParsedAssetShell, String> {
    let shell = value
        .get("assetAdministrationShell")
        .ok_or("missing assetAdministrationShell")?;
    let id_short = shell
        .get("idShort")
        .and_then(Value::as_str)
        .ok_or("missing shell idShort")?
        .to_owned();
    if !shell
        .get("submodels")
        .and_then(Value::as_array)
        .is_some_and(|items| !items.is_empty())
    {
        return Err("shell has no submodel reference".to_owned());
    }
    let submodel = value.get("submodel").ok_or("missing submodel")?;
    if submodel.get("idShort").and_then(Value::as_str) != Some("PlantAsset") {
        return Err("submodel idShort must be PlantAsset".to_owned());
    }
    let text = |key: &str| -> Result<String, String> {
        element_property(submodel, key)
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .ok_or_else(|| format!("missing property {key}"))
    };
    Ok(ParsedAssetShell {
        id_short,
        point_id: text("pointId")?,
        name: text("name")?,
        status: text("status")?,
        kind: text("kind")?,
    })
}

/// Parse an exported bundle back into shells. Shell/submodel pairs are matched
/// by reference id, and mismatched counts or dangling references are rejected.
pub fn parse_bundle(value: &Value) -> Result<Vec<ParsedAssetShell>, String> {
    let shells = value
        .get("assetAdministrationShells")
        .and_then(Value::as_array)
        .ok_or("missing assetAdministrationShells")?;
    let submodels = value
        .get("submodels")
        .and_then(Value::as_array)
        .ok_or("missing submodels")?;
    if shells.len() != submodels.len() {
        return Err(format!(
            "shell/submodel count mismatch: {} vs {}",
            shells.len(),
            submodels.len()
        ));
    }
    let mut parsed = Vec::with_capacity(shells.len());
    for shell in shells {
        let reference = shell
            .get("submodels")
            .and_then(Value::as_array)
            .and_then(|items| items.first())
            .and_then(|item| item.get("keys"))
            .and_then(Value::as_array)
            .and_then(|keys| keys.first())
            .and_then(|key| key.get("value"))
            .and_then(Value::as_str)
            .ok_or("shell has no submodel reference id")?;
        let submodel = submodels
            .iter()
            .find(|candidate| candidate.get("id").and_then(Value::as_str) == Some(reference))
            .ok_or_else(|| format!("dangling submodel reference {reference}"))?;
        parsed.push(parse_asset_shell(&json!({
            "assetAdministrationShell": shell,
            "submodel": submodel,
        }))?);
    }
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(id: &str) -> AssetRecord {
        AssetRecord {
            id: id.to_owned(),
            name: "鼓风机".to_owned(),
            kind: "blower".to_owned(),
            point_id: "aeration.kla".to_owned(),
            control: "pid".to_owned(),
            status: "running".to_owned(),
            health_pct: 97.5,
            runtime_hours: 120.0,
            fault_code: None,
            fault_latched: false,
            maintenance_due_hours: 4000.0,
            last_service_runtime_hours: 0.0,
            critical: true,
            backup_for: String::new(),
            failover_active: false,
            design_life_hours: 40_000.0,
            calendar_due_days: 90.0,
            last_service_at: 0,
            pre_esd_status: String::new(),
            pre_esd_failover_active: false,
            created_at: 1,
            updated_at: 2,
        }
    }

    #[test]
    fn export_and_parse_roundtrip() {
        let value = asset_shell(&asset("asset-blower-1"));
        assert_eq!(value["meta"]["aasVersion"], "3.0");
        let parsed = parse_asset_shell(&value).expect("parse");
        assert_eq!(parsed.id_short, "asset-blower-1");
        assert_eq!(parsed.point_id, "aeration.kla");
        assert_eq!(parsed.name, "鼓风机");
        assert_eq!(parsed.status, "running");
        assert_eq!(parsed.kind, "blower");
    }

    #[test]
    fn malformed_shell_is_rejected() {
        assert!(parse_asset_shell(&json!({})).is_err());
        let mut value = asset_shell(&asset("a1"));
        value["submodel"]["idShort"] = json!("Wrong");
        assert!(parse_asset_shell(&value).is_err());
    }

    #[test]
    fn bundle_contains_all_assets() {
        let assets = vec![asset("a1"), asset("a2")];
        let bundle = export_bundle(&assets);
        assert_eq!(bundle["count"], 2);
        assert_eq!(
            bundle["assetAdministrationShells"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(bundle["submodels"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn bundle_roundtrip_matches_shells() {
        let bundle = export_bundle(&[asset("a1"), asset("a2")]);
        let parsed = parse_bundle(&bundle).expect("parse bundle");
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].id_short, "a1");
        assert_eq!(parsed[1].id_short, "a2");
        let mut broken = bundle.clone();
        broken["submodels"].as_array_mut().unwrap().pop();
        assert!(parse_bundle(&broken).is_err());
    }
}
