// A bounded C-like parser. Sketches never enter the JavaScript evaluator.
// The parser is on the Rust side (rust/stm-core/src/cparse.rs, feature 62 stage 6): the tokens, the tree, the messages.
// This file hands it the source and the options, and gives the tree the shape the interpreter reads it in.
//
// compile(source, options) answers a program: { globals, functions, structs, unions, hal }.
//   options.hal        an STM32 HAL / FSP program (main or `entry` instead of setup / loop; larger limits)
//   options.structs    structures the project brings (HAL handle and init types): name → fields
//   options.aliases    type names that stand for another type: name → type
//   options.sourceMap  for each line of `source`, the {file, line} it came from (a message names that place)
//   options.filename   the file a message names when there is no source map (main.c)
//   options.entry      the function a HAL program must have (main)
// An error has the message `file:line: text` and `location` ({file, line}); an error of the tokens (a comment left
// open, an unknown directive, a character that is no C) has `N행: text` and no location.
import {rustFn} from './rust-core.js';

/** For the tests: `seen(source, options)` is called with what every compile is given. */
export const parserProbe={seen:null};

export function compile(source,options={}) {
  parserProbe.seen?.(source,options);
  const answer=rustFn('c_compile',typeof source==='string'?source:null,{hal:!!options.hal,structs:options.structs,aliases:options.aliases,sourceMap:options.sourceMap,filename:options.filename,entry:options.entry});
  if(answer.failed){const error=new Error(answer.failed.message);if(answer.failed.location)error.location=answer.failed.location;throw error;}
  return programOf(answer.program,options.structs||{});
}
/**
 * The program as the interpreter reads it, from what the Rust parser answers: the tables are objects without a
 * prototype (a function named toString is not found by accident), a structure the caller gave is the caller's object,
 * and a structure with two names (its tag and its typedef name) is one list under both.
 */
export function programOf(made,given={}){
 const table=entries=>Object.assign(Object.create(null),entries);
 const structs=table(made.structs);
 for(const name of Object.keys(given))structs[name]=given[name];
 for(const [name,first] of made.same)structs[name]=structs[first];
 return {globals:made.globals,functions:table(made.functions),structs,unions:table(made.unions),hal:made.hal};
}
