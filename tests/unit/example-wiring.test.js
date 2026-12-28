// Wiring quality of every HAL example as applied to a new project.
// Baseline numbers come from commit 39e1bf3 (before the netlist layout planner), measured
// with the same helpers: tests/fixtures/example-wiring-baseline.json → [wires, length, crossings, overlaps].
import {test,describe} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {allHalExamples,applyHalExample,halExample} from '../../src/hal-examples.js';
import {physicalExample} from '../../src/catalog-examples.js';
import {blankProject,validateProject} from '../../src/project.js';
import {circuitDiagnostics} from '../../src/circuit-diagnostics.js';
import {wiringMetrics,netlist,unmountedLeads} from './helpers/wiring-metrics.js';

const BASELINE=JSON.parse(readFileSync(new URL('../fixtures/example-wiring-baseline.json',import.meta.url),'utf8'));
// Crossings that remain because a part's lead order is fixed by its package and is the
// reverse of the header pins the example uses (seven-segment and L298 pinouts), or because
// a large module (motor driver HAT) is mounted with bent leads by the general arranger, or because a package
// drawn at its datasheet size (four-digit display, L298 chips, the 70 mm battery holder and DC motors of the L298N
// and stepper examples) leaves less room around it.
// Pins and code are kept; each entry is the maximum number of crossing wire pairs.
const CROSSING_ALLOWLIST={
 ref_l298n_module_13:7,ref_l298n_bare_15:2,
 ref_sevenseg_common_anode_10:5,ref_sevenseg_4digit_12:11,
 l298n:4,ref_dc_motor_2:4,ref_dc_supply_2:4,
 // The real NUCLEO-64 header positions (UM1724): the Arduino CN5 rows sit 0.4 pitch off the morpho rows and the
 // board is narrower, so a few short I²C/SPI/control runs cross once or twice on the way to the breadboard.
 ref_sht31_grove_4:1,ref_encoder_module_5:1,ref_spi_eeprom_8:2,ref_urm09_i2c_4:1,ref_can_transceiver_6:1,
 ref_slide_dp3t_8:1,slide:1,oled:1,matrix:1,servo:1,motor:1,timer_encoder:1,spi:3,
 // Two-lead parts stand on short legs (LED/capacitor 2 pitches, resistor 3): less room to pass beside them.
 ref_capacitor_ceramic_2:1,ref_capacitor_electrolytic_2:1,ref_sevenseg_common_cathode_10:3,sevenseg:3,pwm:1,
 // Examples built from the real parts (1.4.0): module pins moved under their photo's terminals, the TFT's backlight pin
 // and the matrix's second header are wired too.
 // The camera's SCCB is I2C2 since 1.63.54 (the DCMI has I2C1's pins): its SDA, PC12, is on the other header.
 ref_matrix_10:1,ref_motor_driver_hat:5,camera_tft:11,timer_multi:1,
 // Modules wired directly at their screw terminals and connectors (1.4.2): the wires leave the module's own contacts.
 ref_relay_module_6:1,relay:1,ref_stepper_bipolar_4:5,ref_l298p_bare_20:10,
 // The ESP-01 stands on a 2 × 4 header: the second row is reached past the first.
 ref_esp01_wifi_8:1
};
// Examples whose simplified part became two real parts (driver board + motor, with the motor supply) need more wires.
const WIRE_ALLOWANCE={stepper:8,timer_multi:3,motor:3,
 // The real 8-pin TFT (backlight wired) leaves no planned room for the 18-pin camera: the general arranger mounts it.
 camera_tft:8};
const kinds=Object.keys(allHalExamples());
const results=new Map();
function measure(kind){
 if(!results.has(kind)){
  const intended=netlist(physicalExample(halExample(kind))),project=applyHalExample(blankProject(),kind);
  results.set(kind,{project,intended,metrics:wiringMetrics(project)});
 }
 return results.get(kind);
}

describe('example wiring',()=>{
 for(const kind of kinds)test(kind,()=>{
  const {project,intended,metrics}=measure(kind);
  assert.deepEqual(validateProject(project).wires.length,project.wires.length,'project validates');
  assert.deepEqual(unmountedLeads(project),[],'every device lead sits in a breadboard hole');
  assert.deepEqual(netlist(project),intended,'signals reach the same MCU pins and part terminals');
  assert.deepEqual(circuitDiagnostics(project).filter(i=>i.severity==='error').map(i=>i.message),[],'no circuit errors');
  assert.deepEqual(metrics.overlaps,[],'no two wires run on top of each other');
  assert.ok(metrics.crossings.length<=(CROSSING_ALLOWLIST[kind]??0),`${metrics.crossings.length} crossings: ${JSON.stringify(metrics.crossings)}`);
  const [wires,,crossings]=BASELINE.examples[kind];
  assert.ok(metrics.wires<=wires+(WIRE_ALLOWANCE[kind]??0),`wires ${metrics.wires} > baseline ${wires}`);
  assert.ok(metrics.crossings.length<=Math.max(crossings,CROSSING_ALLOWLIST[kind]??0),`crossings ${metrics.crossings.length} > baseline ${crossings}`);
 });
 test('totals improve on the 39e1bf3 baseline',t=>{
  const total={wires:0,length:0,crossings:0,overlaps:0};
  for(const kind of kinds){const {metrics}=measure(kind);total.wires+=metrics.wires;total.length+=metrics.length;total.crossings+=metrics.crossings.length;total.overlaps+=metrics.overlaps.length;}
  t.diagnostic(`examples ${kinds.length}: wires ${BASELINE.total.wires}→${total.wires}, length ${BASELINE.total.length}→${total.length}, crossings ${BASELINE.total.crossings}→${total.crossings}, overlaps ${BASELINE.total.overlaps}→${total.overlaps}`);
  assert.equal(Object.keys(BASELINE.examples).length,kinds.length,'baseline covers every example');
  assert.ok(total.wires<=BASELINE.total.wires*.7,'at least 30% fewer wires');
  // Modules wired directly from the board header (L298N, HAT, connector modules) need longer wires than leads on the
  // breadboard (1.4.2).
  assert.ok(total.length<=BASELINE.total.length*.64,'at least 36% less wire length');
  assert.ok(total.crossings<=BASELINE.total.crossings*.05,'crossings almost eliminated');
  assert.equal(total.overlaps,0);
 });
});

test('screw terminals and connectors are wired directly, never plugged into the breadboard',async()=>{
 const {wiredKeys,pluggedKeys,attachments}=await import('../../src/components.js'),{findMount}=await import('../../src/placement.js');
 const {exampleBreadboards,exampleBodyBounds}=await import('../../src/example-breadboard.js'),overlapBounds=(a,b)=>a.left<b.right&&a.right>b.left&&a.top<b.bottom&&a.bottom>b.top;
 const {project}=measure('l298n'),driver=project.components.find(c=>c.type==='ref_l298n_module_13');
 // The L298N module stands beside the breadboards; each of its 13 contacts has its own wire.
 assert.deepEqual(attachments(driver),{});assert.equal(pluggedKeys(driver).length,0);
 assert.ok(exampleBreadboards(project).every(b=>!overlapBounds(exampleBodyBounds(driver),b.bounds)),'module off the breadboard');
 for(const k of wiredKeys(driver))assert.equal(project.wires.filter(w=>[w.from,w.to].includes(`part:${driver.id}:${k}`)).length,1,k);
 // A relay module plugs its VCC/IN/GND header in; its NO/COM/NC screw terminal is wired.
 const relay=measure('relay').project.components.find(c=>c.type==='ref_relay_module_6');
 assert.deepEqual(Object.keys(attachments(relay)).sort(),['p1','p2','p3']);assert.deepEqual(wiredKeys(relay),['p4','p5','p6']);
 // Dropped on a breadboard, a module with only wired contacts is not mounted.
 assert.equal(findMount({...driver,attachments:undefined},project.components,15,project.surfaces,project.wires),null);
});
