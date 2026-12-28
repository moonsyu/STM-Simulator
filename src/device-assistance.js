// Applying the example of a device to a project (its parts, wires, pins, peripherals and code) and taking it out again.
// Worked out in Rust (rust/stm-core/src/docs, feature 62 stage 8): this file names the board being edited.
import {activeBoard} from './pins.js';
import {wiringBoard} from './hal-examples.js';
import {rustExact} from './rust-core.js';

/** → {project, report, binding, file}: a new project, and what was done. `options`: {api, mode: 'hal' | 'baremetal'}, or
 *  {action: 'remove', circuit}. Throws a user-facing message when the example cannot be applied. */
export function applyDeviceExample(original,target,options={}){
 if(options.action==='remove')return removeDeviceExample(original,target,options);
 return rustExact('device_apply',original,target,{api:options.api,mode:options.mode},activeBoard(),wiringBoard());
}
/** Removes the code Docs inserted for one device (and with `circuit` the parts and wires it added). */
export function removeDeviceExample(original,target,{circuit=false}={}){
 return rustExact('device_remove',original,target,circuit,activeBoard(),wiringBoard());
}
