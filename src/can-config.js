// bxCAN in the Pinout (CubeMX Connectivity › CAN1, and CAN2 of the STM32F446RE; feature 65): the mode and the bit timing
// of Parameter Settings, the bit rate they give, and the names of the generated code (hcan1 / MX_CAN1_Init on both
// families: CubeMX's F103 code says hcan / MX_CAN_Init, the simulator keeps one name so an example serves either board).
// The code is in Rust (rust/stm-core/src/canconfig.rs): this file is what the JavaScript callers import.
import {rustFn,rustPure,rustTable} from './rust-core.js';

const T=rustTable('can_tables');
export const CAN_IDS=T.ids;
/** The operating modes in CubeMX's order: {NORMAL: 'Normal', LOOPBACK: 'Loopback', …}. */
export const CAN_MODES=T.modes;
/** The numbers of the bit timing: [{key, default, min, max}] for prescaler, bs1, bs2 and sjw. */
export const CAN_TIMING=T.timing;
export const CAN_MAX_BIT_RATE=T.maxBitRate;
const name=id=>typeof id==='string'?id:String(id);
const irqsOf=rustPure('can_irqs'),handleOf=rustPure('can_handle'),initOf=rustPure('can_init_name'),ofFn=rustPure('can_of');
export const isCan=id=>CAN_IDS.includes(name(id));
/** The CAN instance a pin function belongs to (CAN2_RX → CAN2), or null. */
export const canOf=fn=>ofFn(name(fn));
/** The four interrupt lines of an instance: TX, RX0, RX1, SCE (the F103 shares the first two vectors with USB). */
export const canIrqs=(family,id)=>irqsOf(name(family),name(id));
/** The handle and init function of an instance: hcan1 / MX_CAN1_Init. */
export const canHandle=(family,id)=>handleOf(name(family),name(id));
export const canInitName=(family,id)=>initOf(name(family),name(id));
/** `{bitRate, quanta, samplePoint, pclk1}` of an instance's settings at the configuration's PCLK1. */
export const canTiming=(config,id)=>rustFn('can_timing',{family:config.family,clock:config.clock,timerClockHz:config.timerClockHz,peripherals:{[id]:config.peripherals?.[id]??{}}},id);
/** A bit rate as text: "500 kbit/s", "1 Mbit/s". */
export const canRateText=hz=>hz>=1e6?`${Math.round(hz/1e3)/1e3} Mbit/s`:`${Math.round(hz/10)/100} kbit/s`;
