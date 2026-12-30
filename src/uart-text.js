// UART bytes as the text the log and the serial monitor show. printf goes out on USART2 (feature 44) and its text is
// UTF-8 — a Korean message is three bytes a character — so whole UTF-8 characters are decoded; a control byte or a
// byte that is not part of a valid character stays visible as \xNN, as before (rust/stm-core/src/stmboards.rs).
import {rustFn} from './rust-core.js';
/** One line of UART bytes (no line end) as text. A character whose last bytes have not arrived yet is left out. */
export const uartLineText=bytes=>rustFn('uart_line_text',Array.from(bytes));
/** How long what a port received can get (characters) before its oldest lines go. */
export const SERIAL_LIMIT=rustFn('serial_limit');
/** A port's received text with its oldest lines dropped once it is past the limit. Called for every byte: most calls stop at the length. */
export const keepSerial=text=>text.length>SERIAL_LIMIT?rustFn('serial_keep',text):text;
/** Bytes as a string of character codes, however many there are. */
export function bytesText(bytes){
 let text='';for(let i=0;i<bytes.length;i+=8192)text+=String.fromCharCode(...bytes.slice(i,i+8192));return text;
}
/** The serial monitor's text: the port keeps its bytes as a string of character codes (line ends included). */
export function uartMonitorText(codes){
 const text=String(codes||'');
 // Plain ASCII (the usual case) is shown as it is.
 return /[^\x00-\x7f]/.test(text)?rustFn('uart_monitor_text',text):text;
}
