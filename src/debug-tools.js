// The debugger's view of a program on the built-in interpreter. The variables and the watch expressions are read on the
// Rust side (rust/stm-core/src/interp/inspect.rs, feature 62 stage 7).

/** Variables at `frame` (0 = innermost call, as listed in the call stack). */
export function inspectRuntime(runtime,frame=0){
  return {location:runtime.location,...runtime.variablesAt(frame),frames:runtime.frames.map(f=>({name:f.name,loc:f.loc})).reverse()};
}
/** A watch expression as text; `frame` (0 = innermost) evaluates in a caller's scopes, as the selected call-stack row
 *  shows them. Reads only (names, operators, [], ., ->, casts): an assignment or a call is an error. */
export const watchValue=(runtime,text,frame=0)=>runtime.watch(text,frame);
