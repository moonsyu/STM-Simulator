// The parts of the screen the app's modules share. app.js makes them at start-up and puts them on `ui`: layout (the shell),
// feedback, diagnostic, monitor (serial monitor, plots), pinout, updateBoardPicker, editorSearch, inspector.
import {$} from './common.js';
import {WireDraft} from './wire-draft.js';

export const ui={};
/** The circuit drawing. */
export const svg=$('circuit');
/** The wire being drawn. */
export const wireDraft=new WireDraft();
/** The last UART line of each port, as the log shows it. */
export const uartLines=new Map();
