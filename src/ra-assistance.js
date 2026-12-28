// Feature 21 — Developer Assistance for an FSP project, as e² studio lists it under the project. The list is made in
// Rust (rust/stm-core/src/raassist.rs, feature 62 stage 8).
import {rustExact} from './rust-core.js';

/** [{name, title, items:[{label, code}]}] for a validated RA MCU configuration. */
export const raAssistance=mcu=>rustExact('ra_assistance',mcu);
