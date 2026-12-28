//! The parts and limits a project is checked against.

use super::*;

static BOARDS: LazyLock<Value> = LazyLock::new(crate::boards::catalog);
/// `getBoard(id)`.
pub(crate) fn board(id: Option<&Value>) -> Option<&'static Value> {
    let id = text(id)?;
    BOARDS
        .as_array()?
        .iter()
        .find(|b| b["id"].as_str() == Some(id))
}
pub(super) fn board_text(board: &Value, key: &str) -> String {
    board[key].as_str().unwrap_or("").to_string()
}
/// The boards a circuit can hold as a part (DEVBOARD_MODELS): the STM32 ones, each with the keys of its pins.
static MODELS: LazyLock<HashMap<String, HashSet<String>>> = LazyLock::new(|| {
    BOARDS
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| b.get("vendor").and_then(Value::as_str) != Some("renesas"))
        .filter_map(|b| b["id"].as_str())
        .map(|id| {
            let keys = crate::devboards::model_pins(id, 0.0, 0.0)
                .iter()
                .filter_map(|p| p["key"].as_str().map(String::from))
                .collect();
            (id.to_string(), keys)
        })
        .collect()
});
/// `Object.hasOwn(DEVBOARD_MODELS, model)`.
pub(super) fn model_of(model: Option<&Value>) -> Option<&'static HashSet<String>> {
    MODELS.get(&show(model))
}
/// Every header pin of the boards, by id: where it is on the board's own drawing.
pub(super) static BOARD_PINS: LazyLock<HashMap<String, (f64, f64)>> = LazyLock::new(|| {
    let tables = crate::pins::tables();
    ["FPB_PINS", "NUCLEO_PINS"]
        .iter()
        .flat_map(|key| tables[*key].as_array().cloned().unwrap_or_default())
        .filter_map(|p| {
            Some((
                p["id"].as_str()?.to_string(),
                (p["x"].as_f64()?, p["y"].as_f64()?),
            ))
        })
        .collect()
});
/// (TWO_PIN_TYPES, MULTI_PIN_TYPES).
pub(super) static KINDS: LazyLock<(HashSet<String>, HashSet<String>)> = LazyLock::new(|| {
    let tables = crate::parts::tables();
    let set = |key: &str| {
        tables[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|k| k.as_str().map(String::from))
            .collect()
    };
    (set("TWO_PIN_TYPES"), set("MULTI_PIN_TYPES"))
});
pub(super) fn terminal_keys(kind: &str) -> Vec<String> {
    crate::parts::terminal_keys(&json!({"type": kind}))
}
/// `isRaFamily(family)`.
pub(super) fn is_ra(family: Option<&Value>) -> bool {
    family.is_some_and(|f| truthy(f) && show(Some(f)) == crate::raconfig::FAMILY_ID)
}
