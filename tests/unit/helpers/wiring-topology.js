// The nets of a circuit as it is wired, without what a switch or a pressed button closes (rust/stm-core/src/circuit.rs).
import {netsOf,circuitView} from '../../../src/engine.js';
import {rustExact} from '../../../src/rust-core.js';

export const wiringTopology=project=>netsOf(rustExact('wiring_topology',circuitView(project)));
