//! What a Map File says of its lamps and trees beyond where they are: whether a roofed Map's lamps
//! are bulbs or tubes (`look.lamp_style`, with `bulb_lamps` in the Zones that keep a bulb), the
//! Zones whose lamps burn steadily, and dead trees.

use crate::maps::map::LampStyle;

use super::Resolve;

impl Resolve<'_> {
    pub(super) fn lamp_style(&mut self) -> LampStyle {
        match self.map.look.lamp_style.as_deref() {
            None | Some("bulb") => LampStyle::Bulb,
            Some("tube") => LampStyle::Tube,
            Some("pendant") => LampStyle::Pendant,
            Some("sodium") => LampStyle::Sodium,
            Some(other) => {
                self.refuse(format!("there is no lamp style called {other:?}"));
                LampStyle::Bulb
            }
        }
    }
}
