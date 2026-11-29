//! Noise modes: switch, edit (ANC / Wind Block), create Custom.

use super::*;

impl Controller {
    fn apply_legacy_anc_status(&mut self, packet: &Packet) -> Option<u8> {
        if !packet.is(1, 6) || packet.op != Op::Status { return None; }
        let (current, modes) = BoseMode::legacy_anc_modes(&packet.payload)?;
        self.state.modes = modes;
        self.state.mode_index = Some(current);
        self.state.free_mode_slot = None;
        self.state.supports_modes = true;
        self.log.write(format!("ANC: {} (supported: {})", self.mode_name(current),
            self.state.modes.iter().map(|m| m.name.as_str()).collect::<Vec<_>>().join(", ")));
        Some(current)
    }

    pub(super) fn read_legacy_anc(&mut self) -> Option<u8> {
        match self.get(1, 6, &[]) {
            Ok(packet) => self.apply_legacy_anc_status(&packet),
            Err(BmapError::Device { code: 3 | 4, .. }) => {
                self.state.supports_modes = false;
                self.state.modes.clear();
                self.state.mode_index = None;
                self.state.free_mode_slot = None;
                None
            }
            // Preserve previously verified settings on a transient failure,
            // but do not return cached state as fresh confirmation.
            Err(_) => None,
        }
    }

    pub fn set_mode(&mut self, index: u8) {
        if !self.state.link.is_connected() || !self.state.supports_modes {
            return;
        }
        if self.legacy_anc {
            if !self.state.modes.iter().any(|m| m.index == index) { return; }
            self.begin("mode");
            let result = self.exchange(1, 6, Op::SetGet, &[index], true, false, DEFAULT_TIMEOUT);
            // SETGET already returns the current setting. Only issue a GET if
            // its reply did not provide a valid confirmation.
            let confirmed = result.as_ref().ok()
                .and_then(|packets| reply_to(packets, 1, 6))
                .and_then(|packet| self.apply_legacy_anc_status(packet))
                .or_else(|| self.read_legacy_anc());
            match confirmed {
                Some(current) if current == index => {},
                Some(_) => self.set_error("The headphones didn't change the ANC setting. Try again."),
                None => {
                    // Keep explicit rejection/disconnection errors when no
                    // status is available; a timeout alone proves neither outcome.
                    let error = result.and_then(|packets| ensure_ok(&packets, 1, 6)).err();
                    match error {
                        Some(error @ (BmapError::Device { .. } | BmapError::NotConnected | BmapError::Transport(_))) =>
                            self.set_error(error.to_string()),
                        _ => self.set_error("Couldn't confirm the ANC setting. Try again."),
                    }
                }
            }
            self.end();
            return;
        }
        self.begin("mode");
        let previous = self.state.mode_index;
        self.state.mode_index = Some(index);
        // Second byte asks the headset to play the mode prompt, like the
        // physical Action button.
        let result = self
            .exchange(31, 3, Op::Start, &[index, 1], true, false, Duration::from_secs(3))
            .and_then(|packets| ensure_ok(&packets, 31, 3));
        match result {
            Ok(()) => {
                let name = self.mode_name(index);
                self.log.write(format!("mode -> {name}"));
                self.pause(Duration::from_millis(250));
                self.read_mode_index();
            }
            Err(error) => {
                self.state.mode_index = previous;
                self.set_error(error.to_string());
            }
        }
        self.end();
    }

    /// Rewrite an editable mode's noise cancelling. The headset keeps the
    /// change, so it survives reconnects and the Action button cycle.
    pub fn update_mode(&mut self, index: u8, raw_cnc: u8, wind_block: bool) {
        let Some(mode) = self.state.modes.iter().find(|m| m.index == index).cloned() else { return };
        if !self.state.link.is_connected() || !self.state.supports_modes || self.legacy_anc || !mode.editable {
            return;
        }
        self.begin("mode-edit");
        if let Some(m) = self.state.modes.iter_mut().find(|m| m.index == index) {
            m.raw_cnc = if wind_block { 0 } else { raw_cnc.min(10) };
            m.wind_block = wind_block;
        }
        let payload = mode.config_payload(raw_cnc, wind_block);
        match self
            .exchange(31, 6, Op::SetGet, &payload, true, false, DEFAULT_TIMEOUT)
            .and_then(|packets| ensure_ok(&packets, 31, 6))
        {
            Ok(()) => self.log.write(format!("mode {index} set cnc={raw_cnc} wind={wind_block}")),
            Err(error) => {
                self.log.write(format!("mode {index} write failed: {error}"));
                self.set_error(error.to_string());
            }
        }
        self.load_modes();
        self.end();
    }

    /// Create a mode named "Custom" in the free slot, starting from the
    /// current noise cancelling level, and switch to it.
    pub fn create_custom_mode(&mut self) {
        if !self.state.link.is_connected() || !self.state.supports_modes || self.legacy_anc || self.state.busy.is_some() {
            return;
        }
        let Some(slot) = self.state.free_mode_slot else { return };
        self.begin("mode-edit");
        let current = self.state.current_mode().cloned();
        let mut raw_cnc = current.as_ref().map_or(0, |m| m.raw_cnc);
        if current.as_ref().is_some_and(|m| m.wind_block) {
            // Wind Block modes store 0; use the level it is applying now.
            if let Ok(live) = self.get(1, 5, &[]) {
                if let Some(&level) = live.payload.get(1) {
                    raw_cnc = level;
                }
            }
        }
        let mode = BoseMode::custom(slot, raw_cnc);
        let result = self
            .exchange(31, 6, Op::SetGet, &mode.config_payload(raw_cnc, false), true, false, DEFAULT_TIMEOUT)
            .and_then(|packets| ensure_ok(&packets, 31, 6));
        if let Err(error) = result {
            self.log.write(format!("create Custom mode failed: {error}"));
            self.set_error(error.to_string());
            self.end();
            return;
        }
        self.log.write(format!("created Custom mode in slot {slot} cnc={raw_cnc}"));
        // Show it right away instead of waiting for the next GetAll.
        self.state.free_mode_slot = None;
        self.state.modes.retain(|m| m.index != slot);
        self.state.modes.push(mode);
        self.state.modes.sort_by_key(|m| m.index);
        self.end();
        self.set_mode(slot);
        self.load_modes();
    }

    pub(super) fn mode_name(&self, index: u8) -> String {
        self.state.modes.iter().find(|m| m.index == index).map(|m| m.name.clone()).unwrap_or_else(|| index.to_string())
    }
}
