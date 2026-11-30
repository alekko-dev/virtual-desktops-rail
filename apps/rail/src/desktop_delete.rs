//! Identity-guarded desktop deletion. Shell calls run in the integration worker.
use std::time::{Duration, Instant};

pub const OPEN: u32 = 0x8062;

pub fn fallback<'a>(order: &'a [String], target: &str) -> Option<&'a str> {
    if order.len() < 2 {
        return None;
    }
    let index = order.iter().position(|id| id == target)?;
    order
        .get(if index == 0 { 1 } else { index - 1 })
        .map(String::as_str)
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct Request {
    pub guid: String,
    pub destination: String,
    pub order: Vec<String>,
    pub current: String,
    pub serial: u64,
}

impl Request {
    fn switch_target(&self) -> Option<&str> {
        (self.guid == self.current).then_some(self.destination.as_str())
    }

    fn is_current(&self, order: &[String], current: Option<&str>, serial: u64) -> bool {
        serial == self.serial
            && order == self.order
            && current == Some(self.current.as_str())
            && fallback(order, &self.guid) == Some(self.destination.as_str())
    }

    pub fn execute(&self, serial: u64) -> Result<(), String> {
        let order = || -> Result<Vec<String>, String> {
            winvd::get_desktops()
                .map_err(|e| format!("Desktop enumeration failed: {e:?}"))?
                .iter()
                .map(|d| {
                    d.get_id()
                        .map(|id| format!("{id:?}"))
                        .map_err(|e| format!("Desktop identity failed: {e:?}"))
                })
                .collect()
        };
        let current = || {
            winvd::get_current_desktop()
                .and_then(|d| d.get_id())
                .map(|id| format!("{id:?}"))
        };
        let live = order()?;
        if !self.is_current(&live, current().ok().as_deref(), serial) {
            return Err("Desktops changed. Right-click the dot and confirm again.".into());
        }
        let target = winvd::get_desktop(
            crate::bridge::parse_guid(&self.guid).ok_or("Invalid desktop identity")?,
        );
        let destination = winvd::get_desktop(
            crate::bridge::parse_guid(&self.destination).ok_or("Invalid desktop identity")?,
        );
        winvd::remove_desktop(target, destination)
            .map_err(|e| format!("Could not remove desktop: {e:?}"))?;
        if self.switch_target().is_some() {
            winvd::switch_desktop(destination)
                .map_err(|e| format!("Desktop removed, but switching failed: {e:?}"))?;
        }
        let expected_current = self.switch_target().unwrap_or(&self.current);
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if !order()?.contains(&self.guid) && current().ok().as_deref() == Some(expected_current)
            {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(
                    "Could not confirm desktop removal and current desktop. Check Windows Task View."
                        .into(),
                );
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn destination_tracks_order_and_protects_last_desktop() {
        let order = ["a", "b", "c"].map(String::from);
        assert_eq!(fallback(&order, "c"), Some("b"));
        assert_eq!(fallback(&order, "b"), Some("a"));
        assert_eq!(fallback(&order, "a"), Some("b"));
        assert_eq!(fallback(&order, "missing"), None);
        assert_eq!(fallback(&order[..1], "a"), None);
        assert_eq!(fallback(&[], "a"), None);
    }

    #[test]
    fn confirmation_rejects_changed_inventory_current_or_transition() {
        let request = Request {
            guid: "b".into(),
            destination: "a".into(),
            order: ["a", "b", "c"].map(String::from).into(),
            current: "c".into(),
            serial: 7,
        };
        assert!(request.is_current(&request.order, Some("c"), 7));
        assert!(!request.is_current(&request.order, Some("a"), 7));
        assert!(!request.is_current(&request.order, Some("c"), 8));
        assert!(!request.is_current(&request.order, None, 7));
        assert!(!request.is_current(&["b", "a", "c"].map(String::from), Some("c"), 7));
        assert!(!request.is_current(&["a", "c"].map(String::from), Some("c"), 7));
    }

    #[test]
    fn deleting_inactive_desktop_preserves_current_desktop() {
        let mut request = Request {
            guid: "b".into(),
            destination: "a".into(),
            order: ["a", "b", "c"].map(String::from).into(),
            current: "c".into(),
            serial: 7,
        };
        assert_eq!(request.switch_target(), None);
        assert_eq!(request.switch_target().unwrap_or(&request.current), "c");
        request.current = "b".into();
        assert_eq!(request.switch_target(), Some("a"));
        request.guid = "a".into();
        request.current = "a".into();
        request.destination = "b".into();
        assert_eq!(request.switch_target(), Some("b"));
    }
}
