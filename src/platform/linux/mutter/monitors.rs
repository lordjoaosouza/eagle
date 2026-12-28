use super::session_bus;
use crate::i18n::Msg;
use crate::msg;
use crate::proto::Display;
use std::collections::HashMap;
use std::sync::Mutex;
use zbus::{Connection, OwnedVariant, Proxy, block_on};

const NAME: &str = "org.gnome.Mutter.DisplayConfig";
const PATH: &str = "/org/gnome/Mutter/DisplayConfig";
const PHYSICAL_LAYOUT: u32 = 2;
const SMALLEST_SCALE: f64 = 0.1;
const POWER_ON: i32 = 0;

type Properties = HashMap<String, OwnedVariant>;
type MonitorId = (String, String, String, String);
type ModeState = (String, i32, i32, f64, f64, Vec<f64>, Properties);
type MonitorState = (MonitorId, Vec<ModeState>, Properties);
type LogicalState = (i32, i32, f64, u32, bool, Vec<MonitorId>, Properties);
type State = (u32, Vec<MonitorState>, Vec<LogicalState>, Properties);

#[derive(Debug, PartialEq)]
pub struct Monitor {
    pub display: Display,
    pub pixels: (u32, u32),
}

pub fn displays() -> Result<Vec<Display>, Msg> {
    Ok(monitors()?.into_iter().map(|m| m.display).collect())
}

pub fn monitors() -> Result<Vec<Monitor>, Msg> {
    static BUS: Mutex<Option<Connection>> = Mutex::new(None);
    let known = BUS.lock().unwrap().clone();
    let bus = match known {
        Some(bus) => bus,
        None => BUS.lock().unwrap().insert(session_bus()?).clone(),
    };
    let state = read_state(&bus);
    if state.is_err() {
        *BUS.lock().unwrap() = None;
    }
    Ok(monitors_in(&state?))
}

fn read_state(bus: &Connection) -> Result<State, Msg> {
    let answer = bus.call_method(Some(NAME), PATH, Some(NAME), "GetCurrentState", &());
    let answer = block_on(answer).map_err(|e| match e {
        zbus::Error::InputOutput(_) => msg!(
            "A área de trabalho desse computador não está respondendo",
            "That computer's desktop is not responding"
        ),
        _ => msg!(
            "Esse Linux não está usando o GNOME, que o Eagle precisa para mostrar a tela",
            "That Linux is not running GNOME, which Eagle needs to show the screen"
        ),
    })?;
    Ok(answer.body().deserialize()?)
}

fn is_true(properties: &Properties, name: &str) -> bool {
    let value = properties.get(name);
    value.is_some_and(|v| bool::try_from(v).unwrap_or(false))
}

fn monitors_in((_, monitors, logical, properties): &State) -> Vec<Monitor> {
    let layout = properties.get("layout-mode");
    let is_physical = layout.and_then(|v| u32::try_from(v).ok()) == Some(PHYSICAL_LAYOUT);
    let shown = logical
        .iter()
        .filter_map(|(x, y, scale, transform, primary, ids, _)| {
            let connector = &ids.first()?.0;
            let (_, modes, about) = monitors.iter().find(|(id, ..)| id.0 == *connector)?;
            let mode = modes.iter().find(|m| is_true(&m.6, "is-current"))?;
            let (wide, high) = (mode.1 as u32, mode.2 as u32);
            let is_on_its_side = transform & 1 == 1;
            let pixels = if is_on_its_side {
                (high, wide)
            } else {
                (wide, high)
            };
            let scale = if is_physical {
                1.0
            } else {
                scale.max(SMALLEST_SCALE)
            };
            let name = about
                .get("display-name")
                .and_then(|v| v.downcast_ref::<String>().ok())
                .unwrap_or_else(|| connector.clone());
            Some(Monitor {
                display: Display {
                    id: connector.clone(),
                    name,
                    x: *x,
                    y: *y,
                    w: (f64::from(pixels.0) / scale) as u32,
                    h: (f64::from(pixels.1) / scale) as u32,
                    primary: *primary,
                    virt: false,
                },
                pixels,
            })
        });
    shown.collect()
}

pub fn wake_monitors(bus: &Connection) {
    block_on(async {
        if let Ok(config) = Proxy::new(bus, NAME, PATH, NAME).await
            && let Ok(mode) = config.get_property::<i32>("PowerSaveMode").await
            && mode > POWER_ON
        {
            let _ = config.set_property("PowerSaveMode", POWER_ON).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::Variant;

    fn properties(items: Vec<(&str, Variant)>) -> Properties {
        let owned = |(k, v): (&str, Variant)| (k.to_string(), v.try_into().unwrap());
        items.into_iter().map(owned).collect()
    }

    fn state(layout: u32, transform: u32) -> State {
        let id = || ("DP-1".into(), "v".into(), "p".into(), "s".into());
        let mode = |w, h, is_current: bool| {
            let about = properties(vec![("is-current", is_current.into())]);
            ("m".to_string(), w, h, 60.0, 1.0, vec![], about)
        };
        let modes = vec![mode(1920, 1080, false), mode(3840, 2160, true)];
        let about = properties(vec![("display-name", "Dell 27\"".into())]);
        (
            1,
            vec![(id(), modes, about)],
            vec![
                (10, 20, 2.0, transform, true, vec![id()], properties(vec![])),
                (0, 0, 1.0, 0, false, vec![], properties(vec![])),
            ],
            properties(vec![("layout-mode", layout.into())]),
        )
    }

    #[test]
    fn a_monitor_has_its_size_in_points_and_pixels() {
        let [ref m] = monitors_in(&state(1, 0))[..] else {
            panic!()
        };
        assert_eq!(m.pixels, (3840, 2160));
        assert_eq!((m.display.w, m.display.h), (1920, 1080));
        assert_eq!((m.display.x, m.display.y), (10, 20));
        assert_eq!((&*m.display.id, &*m.display.name), ("DP-1", "Dell 27\""));
        assert!(m.display.primary);
    }

    #[test]
    fn a_turned_monitor_is_upright_and_a_physical_layout_has_no_scale() {
        let turned = &monitors_in(&state(PHYSICAL_LAYOUT, 1))[0];
        assert_eq!(turned.pixels, (2160, 3840));
        assert_eq!((turned.display.w, turned.display.h), (2160, 3840));
    }
}
