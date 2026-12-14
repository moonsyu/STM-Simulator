// Expand demonstration helpers into ordinary C blocks. Argument temporaries are evaluated once; return flags leave
// nested loops without returning from main.
// The code is in Rust (rust/stm-core/src/cinline.rs; feature 62): this file is what the JavaScript callers import.
import {rustFn} from './rust-core.js';

/** For tests: sees every text that is expanded. */
export const inlineProbe={seen:null};
export function inlineStatements(source,helpers='',prefix='example_'){
 inlineProbe.seen?.(source,helpers,prefix);
 const answer=rustFn('c_inline',String(source),String(helpers),String(prefix));
 if(answer.failed){const error=new Error(answer.failed.message);if(answer.failed.location)error.location=answer.failed.location;throw error;}
 return answer.text;
}
